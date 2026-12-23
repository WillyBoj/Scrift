//! Converts a LaTeX document (a `.tex` file with its folder, or a zipped
//! project) into a Scrift document.
//!
//! What comes across: title, authors and affiliations as a front page, the
//! abstract, headings, text with its formatting, lists, quotes, links,
//! footnotes, theorems, figures (also with several panels), tables with
//! merged cells and rules, equations, citations with their `.bib` files,
//! cross-references, and the look of the template as far as Scrift's own
//! layout settings go (`look.rs`). The author's own `\newcommand`s are
//! unfolded.
//!
//! LaTeX is only read, never run. What cannot be converted (drawings and
//! algorithms made in code) stays at its place in a box that is not
//! printed (`latexCode`), and the report says so.

mod blocks;
mod cites;
mod figures;
mod flow;
mod look;
mod meta;
mod project;
mod report;
mod tables;
mod text;
mod words;

pub use project::Project;

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::docx_import::{CheckMath, StoreImage};
use crate::layout::Layout;
use crate::refs::{self, Reference};
use report::Report;
use text::{Cur, Macros};
use words::without_kind;

/// The converted document and what the user should know about it.
pub struct Imported {
    pub doc: Value,
    /// `en` or `da`.
    pub language: String,
    /// What was left behind or changed, in plain sentences.
    pub notes: Vec<String>,
    /// The works in the project's `.bib` files, for references.json.
    pub references: Vec<Reference>,
    pub citation_style: Option<String>,
    /// The template's look.
    pub layout: Layout,
}

/// Formatting of a stretch of text.
#[derive(Default, Clone, PartialEq)]
struct Marks {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    sub: bool,
    sup: bool,
    code: bool,
    color: Option<u32>,
    highlight: Option<u32>,
    /// Text size in pt; only kept on a title page.
    size: Option<f64>,
    link: Option<String>,
}

impl Marks {
    fn bold() -> Marks {
        Marks {
            bold: true,
            ..Default::default()
        }
    }

    fn json(&self) -> Vec<Value> {
        // The editor's code formatting goes with no other.
        if self.code {
            return vec![json!({"type": "code"})];
        }
        let mut m: Vec<Value> = [
            (self.bold, "bold"),
            (self.italic, "italic"),
            (self.underline, "underline"),
            (self.strike, "strike"),
            (self.sub, "subscript"),
            (self.sup, "superscript"),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| json!({"type": name}))
        .collect();
        if let Some(h) = &self.link {
            m.push(json!({"type": "link", "attrs": {"href": h}}));
        }
        if self.color.is_some() || self.size.is_some() {
            let mut a = json!({});
            if let Some(c) = self.color {
                a["color"] = json!(format!("#{c:06x}"));
            }
            if let Some(s) = self.size {
                a["size"] = json!(s);
            }
            m.push(json!({"type": "textStyle", "attrs": a}));
        }
        if let Some(h) = self.highlight {
            m.push(json!({"type": "highlight", "attrs": {"color": format!("#{h:06x}")}}));
        }
        m
    }
}

/// Finished blocks, and the paragraph being written.
#[derive(Default)]
struct Out {
    blocks: Vec<Value>,
    inline: Vec<Value>,
    align: Option<&'static str>,
}

impl Out {
    fn text(&mut self, text: &str, marks: &Marks) {
        if text.is_empty() {
            return;
        }
        let marks = marks.json();
        if let Some(last) = self.inline.last_mut()
            && last["type"] == "text"
            && last["marks"].as_array().map(Vec::as_slice).unwrap_or(&[]) == marks
            && let Value::String(s) = &mut last["text"]
        {
            s.push_str(text);
            return;
        }
        let mut node = json!({"type": "text", "text": text});
        if !marks.is_empty() {
            node["marks"] = json!(marks);
        }
        self.inline.push(node);
    }

    /// One space, unless there is one already.
    fn space(&mut self, marks: &Marks) {
        let needed = match self.inline.last() {
            None => false,
            Some(l) if l["type"] == "text" => !l["text"].as_str().is_some_and(|t| t.ends_with(' ')),
            Some(l) => l["type"] != "hardBreak",
        };
        if needed {
            self.text(" ", marks);
        }
    }

    fn end_paragraph(&mut self) {
        let mut inline = std::mem::take(&mut self.inline);
        trim(&mut inline);
        if inline.is_empty() {
            return;
        }
        let mut p = json!({"type": "paragraph", "content": inline});
        if let Some(a) = self.align {
            p["attrs"] = json!({"textAlign": a});
        }
        self.blocks.push(p);
    }

    fn block(&mut self, b: Value) {
        self.end_paragraph();
        self.blocks.push(b);
    }

    fn finish(mut self) -> Vec<Value> {
        self.end_paragraph();
        self.blocks
    }
}

/// Takes spaces and line breaks off both ends.
fn trim(inline: &mut Vec<Value>) {
    // The end first, then the beginning. True when that end is clean.
    fn clean(node: Option<&mut Value>, start: bool) -> bool {
        let Some(node) = node else { return true };
        if node["type"] == "hardBreak" {
            return false;
        }
        let Some(t) = node["text"].as_str() else {
            return true;
        };
        let t = if start { t.trim_start() } else { t.trim_end() }.to_string();
        let keep = !t.is_empty();
        node["text"] = json!(t);
        keep
    }
    while !clean(inline.last_mut(), false) {
        inline.pop();
    }
    while !clean(inline.first_mut(), true) {
        inline.remove(0);
    }
}

/// What a `\label` points to.
#[derive(Clone, Debug)]
enum Target {
    /// A heading, figure, table or equation, by its label in Scrift.
    Node(String),
    /// A panel of a figure: its label and letter.
    Panel(String, String),
    /// Something Scrift does not number (a theorem, a list item): its number.
    Text(String),
}

struct Theorem {
    title: String,
    /// Whose counter it uses.
    counter: String,
    numbered: bool,
    /// Numbered within sections or chapters.
    within: bool,
}

/// What the title is made of.
#[derive(Default)]
struct Meta {
    title: String,
    subtitle: String,
    authors: Vec<String>,
    places: Vec<String>,
    date: String,
    keywords: String,
    notes: Vec<String>,
    supervisor: String,
}

struct Importer<'a, 'b> {
    project: &'a Project,
    store: &'a mut StoreImage<'b>,
    check_math: &'a mut CheckMath<'b>,
    macros: Macros,
    theorems: HashMap<String, Theorem>,
    counters: HashMap<String, usize>,
    /// The number of the current top-level heading, for theorem numbers.
    section: usize,
    chapters: bool,
    columns: u8,
    font_size: f64,
    colors: HashMap<String, u32>,
    labels: HashMap<String, Target>,
    used_labels: HashSet<String>,
    /// The heading a `\label` in the text belongs to.
    heading: Option<String>,
    graphics_paths: Vec<String>,
    /// `\newcolumntype`: letter -> how it is set.
    column_types: HashMap<char, String>,
    meta: Meta,
    /// `\maketitle` was used.
    made_title: bool,
    /// The document writes its title page by hand.
    own_title_page: bool,
    in_title_page: bool,
    acronyms: HashMap<String, (String, String)>,
    used_acronyms: HashSet<String>,
    references: Vec<Reference>,
    /// Key in the LaTeX -> key in Scrift.
    keys: HashMap<String, String>,
    toc_depth: Option<u8>,
    report: Report,
    /// Guards against commands that keep unfolding.
    budget: usize,
    depth: usize,
    in_cell: bool,
}

/// Deepest nesting of groups and environments that is followed.
const MAX_NESTING: usize = 60;

/// Converts the project's main document. `fonts` are the families this
/// computer has, to pick the closest to the template's.
pub fn import(
    project: &Project,
    store: &mut StoreImage,
    check_math: &mut CheckMath,
    fonts: &[String],
) -> Result<Imported, String> {
    let whole = resolve_conditionals(&project.text()?);
    let (preamble, body, fragment) = split_document(&whole);
    if body.trim().is_empty() {
        return Err("There is no text in this LaTeX file.".into());
    }
    let found = look::read(preamble, body, project, fonts);
    let mut im = Importer {
        project,
        store,
        check_math,
        macros: Macros::default(),
        theorems: HashMap::new(),
        counters: HashMap::new(),
        section: 0,
        chapters: found.chapters,
        columns: found.layout.columns,
        font_size: found.layout.font_size,
        colors: found.colors.clone(),
        labels: HashMap::new(),
        used_labels: HashSet::new(),
        heading: None,
        graphics_paths: vec![],
        column_types: HashMap::new(),
        meta: Meta::default(),
        made_title: false,
        own_title_page: false,
        in_title_page: false,
        acronyms: HashMap::new(),
        used_acronyms: HashSet::new(),
        references: vec![],
        keys: HashMap::new(),
        toc_depth: None,
        report: Report::default(),
        budget: 200_000,
        depth: 0,
        in_cell: false,
    };
    for style in own_styles(preamble, project) {
        im.preamble(&style, true);
    }
    im.preamble(preamble, false);
    im.load_references(&whole);

    let mut out = Out::default();
    im.flow(&mut Cur::new(body), &mut out, &Marks::default());
    let mut blocks = out.finish();
    im.finish_blocks(&mut blocks);

    let mut layout = found.layout.clone();
    if im.report.headings > 0 && im.report.starred == im.report.headings {
        // Every heading is starred: the template does not number them.
        layout.numbering = "none".into();
    }
    im.front(&mut blocks, &mut layout, found.title_page);
    if blocks.is_empty() {
        blocks.push(json!({"type": "paragraph"}));
    }
    let notes = im.notes(&found, &layout, fragment);
    Ok(Imported {
        doc: json!({"type": "doc", "content": blocks}),
        language: found.language.clone().unwrap_or_else(|| "en".into()),
        notes,
        citation_style: cites::citation_style(&whole, &found.class),
        references: im.references,
        layout,
    })
}

/// Preamble, body, and whether the file is only a part of a document.
fn split_document(text: &str) -> (&str, &str, bool) {
    const BEGIN: &str = "\\begin{document}";
    match text.find(BEGIN) {
        Some(i) => {
            let body = &text[i + BEGIN.len()..];
            let end = body.find("\\end{document}").unwrap_or(body.len());
            (&text[..i], &body[..end], false)
        }
        None => ("", text, true),
    }
}

/// Settles `\iffalse … \fi`, `\iftrue`, and the document's own switches
/// (`\newif\ifdraft`), so only the text that is printed is read.
fn resolve_conditionals(text: &str) -> String {
    if !text.contains("\\fi") {
        return text.to_string();
    }
    let word = |s: &str| -> String {
        s.chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect::<String>()
    };
    let mut switches: HashMap<String, bool> = HashMap::new();
    switches.insert("iffalse".into(), false);
    switches.insert("iftrue".into(), true);
    for (i, _) in text.match_indices("\\newif") {
        let rest = text[i + 6..].trim_start_matches([' ', '{', '\n']);
        if let Some(r) = rest.strip_prefix("\\if") {
            let name = word(r);
            if !name.is_empty() {
                let on = text.contains(&format!("\\{name}true"));
                switches.insert(format!("if{name}"), on);
            }
        }
    }
    let mut out = String::with_capacity(text.len());
    // Open conditionals: whether the text is kept now, and whether Scrift
    // knows the outcome.
    let mut open: Vec<(bool, bool)> = vec![];
    let mut rest = text;
    while let Some(i) = rest.find('\\') {
        let live = open.iter().all(|o| o.0);
        if live {
            out.push_str(&rest[..i]);
        }
        rest = &rest[i..];
        let name = word(&rest[1..]);
        let after = &rest[1 + name.len()..];
        let defining = out.trim_end().ends_with("\\newif") || out.ends_with("\\newif{");
        let is_if = name.starts_with("if")
            && !matches!(
                name.as_str(),
                "iff" | "ifthenelse" | "ifstrempty" | "ifstrequal"
            )
            && !defining;
        if is_if {
            let known = switches.get(&name).copied();
            open.push((known.unwrap_or(true), known.is_some()));
            if known.is_some() {
                rest = after;
                continue;
            }
        } else if name == "else"
            && let Some(o) = open.last_mut()
            && o.1
        {
            o.0 = !o.0;
            rest = after;
            continue;
        } else if name == "fi"
            && let Some(o) = open.pop()
            && o.1
        {
            rest = after;
            continue;
        }
        let n = if name.is_empty() {
            1 + rest[1..].chars().next().map(char::len_utf8).unwrap_or(0)
        } else {
            1 + name.len()
        };
        if live {
            out.push_str(&rest[..n]);
        }
        rest = &rest[n..];
    }
    if open.iter().all(|o| o.0) {
        out.push_str(rest);
    }
    out
}

/// The project's own class and packages, for the commands they define.
fn own_styles(preamble: &str, project: &Project) -> Vec<String> {
    let mut out = vec![];
    for (cmd, ext) in [("\\documentclass", "cls"), ("\\usepackage", "sty")] {
        for (i, m) in preamble.match_indices(cmd) {
            let near: String = preamble[i + m.len()..].chars().take(2000).collect();
            let mut cur = Cur::new(&near);
            cur.opt();
            for name in cur.group().unwrap_or_default().split(',') {
                if !name.trim().is_empty()
                    && out.len() < 30
                    && let Some(t) = project.read_text(name, ext)
                {
                    out.push(look::plain_source(&t));
                }
            }
        }
    }
    out
}

/// The text of a block or inline node.
fn plain_of(v: &Value) -> String {
    match v["text"].as_str() {
        Some(t) => t.to_string(),
        None => v["content"]
            .as_array()
            .into_iter()
            .flatten()
            .map(plain_of)
            .collect(),
    }
}

impl Importer<'_, '_> {
    /// A label in Scrift, made from words: letters and digits only.
    fn new_label(&mut self, kind: &str, from: &str) -> String {
        let name: Vec<String> = from
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect();
        let name: String = name.join("-").chars().take(30).collect();
        let name = name.trim_matches('-');
        let base = format!("{kind}-{}", if name.is_empty() { "x" } else { name });
        let mut label = base.clone();
        let mut n = 2;
        while !self.used_labels.insert(label.clone()) {
            label = format!("{base}-{n}");
            n += 1;
        }
        label
    }

    /// A label for a figure, table or equation with these LaTeX labels.
    fn label_for(&mut self, kind: &str, labels: &[String]) -> String {
        let from = labels.first().cloned().unwrap_or_default();
        let from = from.split_once(':').map(|(_, r)| r).unwrap_or(&from);
        let id = self.new_label(kind, from);
        for l in labels {
            self.labels.insert(l.clone(), Target::Node(id.clone()));
        }
        id
    }

    /// Cross-references get their targets, and helper nodes become real.
    fn finish_blocks(&mut self, blocks: &mut Vec<Value>) {
        // The template's own heading over the reference list goes: Scrift
        // writes one.
        if let Some(i) = blocks.iter().position(|b| b["type"] == "bibliography")
            && i > 0
            && blocks[i - 1]["type"] == "heading"
            && matches!(
                plain_of(&blocks[i - 1]).to_lowercase().as_str(),
                "references" | "bibliography" | "referencer" | "litteratur" | "litteraturliste"
            )
        {
            blocks.remove(i - 1);
        }
        // An appendix starts once.
        let mut parts = 0;
        blocks.retain(|b| {
            let part = b["type"] == "partStart";
            parts += usize::from(part);
            !part || parts == 1
        });
        for b in blocks.iter_mut() {
            if b["type"] == "_keywords" {
                *b = json!({"type": "paragraph", "content": [
                    {"type": "text", "text": "Keywords: ", "marks": [{"type": "bold"}]},
                    {"type": "text", "text": b["text"]}]});
            }
            self.fix_refs(b);
        }
        while blocks.last().is_some_and(|b| b["type"] == "pageBreak") {
            blocks.pop();
        }
    }

    fn fix_refs(&mut self, v: &mut Value) {
        let Some(arr) = v.get_mut("content").and_then(Value::as_array_mut) else {
            return;
        };
        // Parts stand between the document's own blocks only.
        arr.retain(|x| x["type"] != "partStart");
        for i in 0..arr.len() {
            let pending = arr[i]
                .as_object_mut()
                .is_some_and(|o| o.remove("_tex").is_some());
            if arr[i]["type"] != "crossRef" || !pending {
                self.fix_refs(&mut arr[i]);
                continue;
            }
            let label = arr[i]["attrs"]["target"].as_str().unwrap_or("").to_string();
            let target = match self.labels.get(&label) {
                Some(Target::Node(t)) => {
                    arr[i]["attrs"] = json!({"target": t});
                    t.clone()
                }
                Some(Target::Panel(t, p)) => {
                    arr[i]["attrs"] = json!({"target": t, "panel": p});
                    t.clone()
                }
                Some(Target::Text(t)) => {
                    let t = if t.is_empty() { "?" } else { t };
                    arr[i] = json!({"type": "text", "text": t});
                    continue;
                }
                None => {
                    arr[i]["attrs"] = json!({"target": refs::clean_key(&label)});
                    self.report.missing_labels.insert(label);
                    continue;
                }
            };
            // Scrift writes "Figure 2" and "Equation (1)" itself, so the
            // words and brackets around the number go.
            let after = arr.get(i + 1).and_then(|n| n["text"].as_str());
            let before = (i > 0).then(|| arr[i - 1]["text"].as_str()).flatten();
            let bracket = target.starts_with("eq-")
                && before.is_some_and(|t| t.ends_with('('))
                && after.is_some_and(|t| t.starts_with(')'));
            let before = before
                .map(|t| without_kind(if bracket { &t[..t.len() - 1] } else { t }).to_string());
            let after = after.filter(|_| bracket).map(|t| t[1..].to_string());
            if let Some(t) = before {
                arr[i - 1]["text"] = json!(t);
            }
            if let Some(t) = after {
                arr[i + 1]["text"] = json!(t);
            }
        }
        // Text can be empty now; the editor does not allow that.
        arr.retain(|x| x["type"] != "text" || x["text"].as_str().is_some_and(|t| !t.is_empty()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switches_choose_the_text() {
        let t = "\\newif\\ifdraft \\draftfalse a \\ifdraft DRAFT\\else final\\fi \\iffalse gone\\fi b $x \\iff y$ \\ifnum 1=1 kept\\fi";
        let r = resolve_conditionals(t);
        assert!(!r.contains("DRAFT") && !r.contains("gone"), "{r}");
        assert!(r.contains("final") && r.contains("\\iff y$") && r.contains("kept"));
        let r = resolve_conditionals("\\newif\\ifx \\xtrue \\ifx A\\else B\\fi");
        assert!(r.contains('A') && !r.contains('B'), "{r}");
    }

    #[test]
    fn trimming_ends() {
        let t = |s: &str| json!({"type": "text", "text": s});
        let br = json!({"type": "hardBreak"});
        let mut v = vec![t(" "), br.clone(), t(" a "), br, t("  ")];
        trim(&mut v);
        assert_eq!(v, [t("a")]);
    }
}
