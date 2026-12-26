//! Converts a Word document (.docx) into a Scrift document.
//!
//! What comes across: the title, headings (any language: Word stores the
//! English style names), paragraphs with bold/italic/underline/strike and
//! sub/superscript, links, lists with their bullet or numbering style,
//! tables with merged cells and header rows, pictures (PNG/JPG/SVG) as
//! figures with their captions, footnotes, page breaks, quotes, a table of
//! contents, and Word cross-references to headings, figures and tables.
//! Citations from Zotero, Mendeley, EndNote and Word's own source list
//! become Scrift citations, and the works they cite go into the reference
//! library; the reference list becomes Scrift's own. Other field results
//! (page numbers and the like) are kept as text.
//! Anything that cannot be converted is listed in the report.

mod citations;
pub use citations::word_sources;

use std::collections::HashMap;
use std::io::Read;

use quick_xml::Reader;
use quick_xml::events::Event;
use serde_json::{Value, json};

/// The converted document and what the user should know about it.
pub struct Imported {
    pub doc: Value,
    /// `en` or `da`, from the Word document's language.
    pub language: String,
    /// Things that were left behind or changed, in plain sentences.
    pub notes: Vec<String>,
    /// Word comments, in Scrift's comments.json format.
    pub comments: Vec<Value>,
    /// The works the citations cite, for references.json.
    pub references: Vec<crate::refs::Reference>,
    /// The citation style the Word document used, if Scrift has it.
    pub citation_style: Option<String>,
    /// The heading the Word document gave its reference list, when it is
    /// not the usual "References" (Scrift writes the heading itself).
    pub references_title: Option<String>,
}

// ---- A small XML tree ----

#[derive(Debug, Default, Clone)]
struct El {
    name: String,
    attrs: Vec<(String, String)>,
    kids: Vec<X>,
}

#[derive(Debug, Clone)]
enum X {
    El(El),
    Text(String),
}

impl El {
    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
    fn els(&self) -> impl Iterator<Item = &El> {
        self.kids
            .iter()
            .filter_map(|k| if let X::El(e) = k { Some(e) } else { None })
    }
    fn child(&self, name: &str) -> Option<&El> {
        self.els().find(|e| e.name == name)
    }
    fn find(&self, name: &str) -> Option<&El> {
        for e in self.els() {
            if e.name == name {
                return Some(e);
            }
            if let Some(f) = e.find(name) {
                return Some(f);
            }
        }
        None
    }
    fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a El>) {
        for e in self.els() {
            if e.name == name {
                out.push(e);
            }
            e.find_all(name, out);
        }
    }
    fn text(&self) -> String {
        let mut s = String::new();
        for k in &self.kids {
            match k {
                X::Text(t) => s.push_str(t),
                X::El(e) => s.push_str(&e.text()),
            }
        }
        s
    }
    /// `w:val` of a child, e.g. `<w:pStyle w:val="Heading1"/>`.
    fn val(&self, child: &str) -> Option<&str> {
        self.child(child).and_then(|c| c.attr("w:val"))
    }
    /// `m:val` of a child, as Word's equation elements use.
    fn mval(&self, child: &str) -> Option<&str> {
        self.child(child)
            .and_then(|c| c.attr("m:val").or_else(|| c.attr("w:val")))
    }
    /// An on/off property such as `<w:b/>` or `<w:b w:val="0"/>`.
    fn on(&self, child: &str) -> bool {
        match self.child(child) {
            Some(c) => !matches!(c.attr("w:val"), Some("0" | "false" | "none")),
            None => false,
        }
    }
}

fn parse_xml(data: &[u8]) -> Result<El, String> {
    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<El> = vec![El {
        name: "#root".into(),
        ..Default::default()
    }];
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => stack.push(element(&e)),
            Ok(Event::Empty(e)) => {
                let el = element(&e);
                stack.last_mut().unwrap().kids.push(X::El(el));
            }
            Ok(Event::End(_)) => {
                if stack.len() > 1 {
                    let el = stack.pop().unwrap();
                    stack.last_mut().unwrap().kids.push(X::El(el));
                }
            }
            Ok(Event::Text(t)) => {
                let s = t.xml10_content().into_owned();
                let s = quick_xml::escape::unescape(&s)
                    .map(|c| c.into_owned())
                    .unwrap_or(s);
                if !s.is_empty() {
                    stack.last_mut().unwrap().kids.push(X::Text(s));
                }
            }
            Ok(Event::GeneralRef(r)) => {
                let name = r.to_string();
                let ch = match name.as_str() {
                    "amp" => Some("&".to_string()),
                    "lt" => Some("<".into()),
                    "gt" => Some(">".into()),
                    "quot" => Some("\"".into()),
                    "apos" => Some("'".into()),
                    n if n.starts_with("#x") => u32::from_str_radix(&n[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                        .map(String::from),
                    n if n.starts_with('#') => n[1..]
                        .parse()
                        .ok()
                        .and_then(char::from_u32)
                        .map(String::from),
                    _ => None,
                };
                if let Some(c) = ch {
                    stack.last_mut().unwrap().kids.push(X::Text(c));
                }
            }
            Ok(Event::CData(t)) => stack.last_mut().unwrap().kids.push(X::Text(t.to_string())),
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("The Word file is damaged: {e}")),
            _ => {}
        }
        buf.clear();
    }
    while stack.len() > 1 {
        let el = stack.pop().unwrap();
        stack.last_mut().unwrap().kids.push(X::El(el));
    }
    Ok(stack.pop().unwrap())
}

fn element(e: &quick_xml::events::BytesStart) -> El {
    let name = e.name().as_ref().to_string();
    let attrs = e
        .attributes()
        .flatten()
        .map(|a| {
            let k = a.key.as_ref().to_string();
            let v = a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|c| c.into_owned())
                .unwrap_or_else(|_| a.value.to_string());
            (k, v)
        })
        .collect();
    El {
        name,
        attrs,
        kids: vec![],
    }
}

// ---- The package ----

struct Package {
    files: HashMap<String, Vec<u8>>,
}

impl Package {
    fn open(data: &[u8]) -> Result<Package, String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
            .map_err(|_| "This is not a Word document (.docx).".to_string())?;
        let mut files = HashMap::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let mut f = zip.by_index(i).map_err(|e| e.to_string())?;
            if f.is_dir() {
                continue;
            }
            // Guard against zip bombs: no Word document is this large. The
            // sizes a zip states can be false, so what is read counts.
            const LIMIT: u64 = 1_500_000_000;
            let mut buf = Vec::with_capacity(f.size().min(64 << 20) as usize);
            (&mut f)
                .take(LIMIT - total + 1)
                .read_to_end(&mut buf)
                .map_err(|e| e.to_string())?;
            total += buf.len() as u64;
            if total > LIMIT {
                return Err("The Word file is too large to import.".into());
            }
            let name = f.name().map(|n| n.to_string()).map_err(|e| e.to_string())?;
            files.insert(name, buf);
        }
        if !files.contains_key("word/document.xml") {
            return Err("This is not a Word document (.docx).".into());
        }
        Ok(Package { files })
    }

    fn xml(&self, name: &str) -> Option<El> {
        self.files.get(name).and_then(|d| parse_xml(d).ok())
    }

    /// Relationship id -> target, for a part such as `word/document.xml`.
    fn rels(&self, part: &str) -> HashMap<String, (String, bool)> {
        let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
        let mut out = HashMap::new();
        if let Some(r) = self.xml(&format!("{dir}/_rels/{file}.rels")) {
            let mut list = vec![];
            r.find_all("Relationship", &mut list);
            for rel in list {
                let (Some(id), Some(target)) = (rel.attr("Id"), rel.attr("Target")) else {
                    continue;
                };
                let external = rel.attr("TargetMode") == Some("External");
                let path = if external {
                    target.to_string()
                } else if let Some(abs) = target.strip_prefix('/') {
                    abs.to_string()
                } else {
                    normalize(&format!("{dir}/{target}"))
                };
                out.insert(id.to_string(), (path, external));
            }
        }
        out
    }
}

fn normalize(path: &str) -> String {
    let mut parts: Vec<&str> = vec![];
    for p in path.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

// ---- Styles and numbering ----

#[derive(Default, Clone)]
struct Style {
    name: String,
    based_on: Option<String>,
    outline: Option<u8>,
    num: Option<(String, u8)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Normal,
    Title,
    Heading(u8),
    Caption,
    Quote,
    Toc,
    Skip,
}

struct Styles {
    by_id: HashMap<String, Style>,
}

impl Styles {
    fn load(pkg: &Package) -> Styles {
        let mut by_id = HashMap::new();
        if let Some(x) = pkg.xml("word/styles.xml") {
            let mut list = vec![];
            x.find_all("w:style", &mut list);
            for s in list {
                let Some(id) = s.attr("w:styleId") else {
                    continue;
                };
                let ppr = s.child("w:pPr");
                let num = ppr.and_then(|p| p.child("w:numPr")).and_then(|n| {
                    Some((
                        n.val("w:numId")?.to_string(),
                        n.val("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0),
                    ))
                });
                by_id.insert(
                    id.to_string(),
                    Style {
                        name: s.val("w:name").unwrap_or(id).to_lowercase(),
                        based_on: s.val("w:basedOn").map(str::to_string),
                        outline: ppr
                            .and_then(|p| p.val("w:outlineLvl"))
                            .and_then(|v| v.parse().ok()),
                        num,
                    },
                );
            }
        }
        Styles { by_id }
    }

    /// Follows `basedOn` up to the built-in style that decides the kind.
    fn kind(&self, id: Option<&str>) -> Kind {
        let mut current = id.map(str::to_string);
        for _ in 0..12 {
            let Some(cid) = current else { break };
            let Some(s) = self.by_id.get(&cid) else { break };
            let name = s.name.as_str();
            if let Some(n) = name
                .strip_prefix("heading ")
                .or_else(|| name.strip_prefix("overskrift "))
                && let Ok(level) = n.trim().parse::<u8>()
            {
                return Kind::Heading(level.clamp(1, 6));
            }
            match name {
                "title" | "titel" => return Kind::Title,
                "caption" | "billedtekst" => return Kind::Caption,
                "quote" | "intense quote" | "citat" | "block text" => return Kind::Quote,
                "toc heading" => return Kind::Skip, // kept as a heading unless a contents list follows
                n if n.starts_with("toc ")
                    || n.starts_with("indholdsfortegnelse")
                    || n == "table of figures" =>
                {
                    return Kind::Toc;
                }
                _ => {}
            }
            if let Some(o) = s.outline
                && o < 6
            {
                return Kind::Heading(o + 1);
            }
            current = s.based_on.clone();
        }
        Kind::Normal
    }

    /// "List Bullet 2" / "List Number 3": Word's built-in deeper list styles.
    fn list_level(&self, id: Option<&str>) -> Option<u8> {
        let name = &self.by_id.get(id?)?.name;
        let rest = name
            .strip_prefix("list bullet")
            .or_else(|| name.strip_prefix("list number"))?;
        Some(rest.trim().parse::<u8>().unwrap_or(1).saturating_sub(1))
    }

    fn numbering(&self, id: Option<&str>) -> Option<(String, u8)> {
        let mut current = id.map(str::to_string);
        for _ in 0..12 {
            let s = self.by_id.get(current.as_ref()?)?;
            if s.num.is_some() {
                return s.num.clone();
            }
            current = s.based_on.clone();
        }
        None
    }
}

/// List style for a numId and level: ("bullet", marker) or ("ordered", numbering).
struct Numbering {
    levels: HashMap<String, HashMap<u8, (String, String)>>, // numId -> ilvl -> (numFmt, lvlText)
    /// The first number of a list, where it is not 1.
    starts: HashMap<(String, u8), u64>,
}

impl Numbering {
    fn load(pkg: &Package) -> Numbering {
        let mut levels = HashMap::new();
        let mut starts = HashMap::new();
        let Some(x) = pkg.xml("word/numbering.xml") else {
            return Numbering { levels, starts };
        };
        let ilvl = |e: &El| -> u8 { e.attr("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0) };
        let first = |v: Option<&str>| v.and_then(|v| v.parse::<u64>().ok());
        let mut abstracts = HashMap::new();
        let mut abstract_starts: HashMap<String, Vec<(u8, u64)>> = HashMap::new();
        let mut list = vec![];
        x.find_all("w:abstractNum", &mut list);
        for a in list {
            let mut lv = HashMap::new();
            let mut from = vec![];
            for l in a.els().filter(|e| e.name == "w:lvl") {
                from.extend(first(l.val("w:start")).map(|n| (ilvl(l), n)));
                lv.insert(
                    ilvl(l),
                    (
                        l.val("w:numFmt").unwrap_or("decimal").to_string(),
                        l.val("w:lvlText").unwrap_or("").to_string(),
                    ),
                );
            }
            if let Some(id) = a.attr("w:abstractNumId") {
                abstracts.insert(id.to_string(), lv);
                abstract_starts.insert(id.to_string(), from);
            }
        }
        let mut nums = vec![];
        x.find_all("w:num", &mut nums);
        for n in nums {
            if let (Some(id), Some(abs)) = (n.attr("w:numId"), n.val("w:abstractNumId"))
                && let Some(lv) = abstracts.get(abs)
            {
                levels.insert(id.to_string(), lv.clone());
                let own = n
                    .els()
                    .filter(|e| e.name == "w:lvlOverride")
                    .filter_map(|o| Some((ilvl(o), first(o.val("w:startOverride"))?)));
                for (level, start) in abstract_starts[abs].iter().copied().chain(own) {
                    starts.insert((id.to_string(), level), start);
                }
            }
        }
        Numbering { levels, starts }
    }

    fn start(&self, num_id: &str, ilvl: u8) -> u64 {
        let own = self.starts.get(&(num_id.to_string(), ilvl)).copied();
        own.unwrap_or(1)
    }

    /// `(is_bullet, style attribute value or "")`.
    fn style(&self, num_id: &str, ilvl: u8) -> Option<(bool, String)> {
        let (fmt, text) = self.levels.get(num_id)?.get(&ilvl)?;
        if fmt == "none" {
            return None;
        }
        if fmt == "bullet" {
            let m = match text.trim() {
                "–" | "-" | "—" => "dash",
                "o" | "◦" | "○" => "circle",
                "▪" | "■" | "\u{f0a7}" | "\u{f06e}" => "square",
                "‣" | "➢" | "\u{f0d8}" | "\u{f0e0}" | ">" => "arrow",
                _ => "",
            };
            return Some((true, m.into()));
        }
        let paren = text.ends_with(')');
        let n = match (fmt.as_str(), paren) {
            ("decimal", true) => "1)",
            ("lowerLetter", true) => "a)",
            ("lowerLetter", false) => "a.",
            ("lowerRoman", _) => "i.",
            ("upperLetter", _) => "A.",
            ("upperRoman", _) => "I.",
            _ => "",
        };
        Some((false, n.into()))
    }
}

// ---- Conversion ----

/// One converted top-level piece before lists and captions are joined up.
enum Piece {
    /// `list`: Word list id, its level (for the style), nesting depth.
    /// `indent`: the paragraph's own first-line indent in Word.
    Para {
        kind: Kind,
        inline: Vec<Value>,
        list: Option<(String, u8, u8)>,
        bookmarks: Vec<String>,
        align: Option<String>,
        indent: bool,
    },
    Figure {
        src: String,
        width: String,
    },
    Table {
        node: Value,
        has_grid: bool,
    },
    PageBreak,
    Toc(u8),
    /// The reference list (Zotero, EndNote, Mendeley or Word's own).
    Bibliography,
    /// An equation on its own line.
    Math {
        math: String,
        valid: bool,
    },
    /// A finished block, such as a text box.
    Block(Value),
    /// Where the supplement or the appendices start, in a Word copy Scrift
    /// made. `title`: the next paragraph is its title.
    Part {
        kind: &'static str,
        title: bool,
    },
}

struct Ctx<'a> {
    pkg: &'a Package,
    styles: Styles,
    numbering: Numbering,
    rels: HashMap<String, (String, bool)>,
    footnotes: HashMap<String, String>,
    endnotes: HashMap<String, String>,
    store: &'a mut StoreImage<'a>,
    check_math: &'a mut CheckMath<'a>,
    bad_equations: usize,
    word_comments: HashMap<String, Value>,
    open_comments: Vec<String>,
    used_comments: Vec<String>,
    text_width_emu: f64,
    // Complex fields, innermost last.
    fields: Vec<Field>,
    in_toc: bool,
    toc_done: bool,
    /// Inside the result of a reference-list field.
    in_bibl: bool,
    bibl_done: bool,
    lib: citations::Library,
    /// Citations that became Scrift citations.
    citations: usize,
    // Report counts
    equations: usize,
    text_boxes: usize,
    bad_images: Vec<String>,
    tracked: usize,
    /// Inside a tracked insertion or deletion: its mark for the text.
    change: Option<Value>,
    cited_fields: usize,
    images: usize,
    /// The file is a Word copy Scrift made. Only then is Word's language of
    /// the text taken over: in other files it is often wrong, as Word sets
    /// it from the keyboard.
    ours: bool,
    /// Bookmarks met in this paragraph that mark a supplement or appendices.
    part: Option<Piece>,
}

/// A complex field being read.
#[derive(Default)]
struct Field {
    instr: String,
    /// Past the separator: what follows is the field's shown result.
    result: bool,
    /// Data kept with the field (EndNote keeps its citation here).
    data: String,
    /// A citation: its shown text is replaced by a Scrift citation.
    cite: bool,
    bibl: bool,
}

/// A Scrift citation node.
fn citation_node(c: &citations::Cite) -> Value {
    json!({"type": "citation", "attrs": {
        "keys": c.keys,
        "supplement": c.supplement,
        "form": c.form.unwrap_or("normal"),
    }})
}

/// The language Word has for a paragraph, if all its text is in one.
fn language_of(p: &El) -> Option<&'static str> {
    let mut runs = vec![];
    p.find_all("w:r", &mut runs);
    let mut found = None;
    for r in runs {
        if r.child("w:t").is_none_or(|t| t.text().trim().is_empty()) {
            continue;
        }
        let lang = match r.child("w:rPr").and_then(|x| x.val("w:lang"))? {
            l if l.to_lowercase().starts_with("da") => "da",
            l if l.to_lowercase().starts_with("en") => "en",
            _ => return None,
        };
        if found.is_some_and(|f| f != lang) {
            return None;
        }
        found = Some(lang);
    }
    found
}

/// Moves the language noted on the text to the paragraph, heading or
/// caption it is in, where it differs from the document's.
fn settle_language(node: &mut Value, document: &str) {
    let mut lang = None;
    if let Some(content) = node.get_mut("content").and_then(Value::as_array_mut) {
        for c in content {
            if let Some(l) = c.as_object_mut().and_then(|o| o.remove("_lang")) {
                lang = l.as_str().map(str::to_string);
            }
            settle_language(c, document);
        }
    }
    if let Some(l) = lang.filter(|l| l != document) {
        if !node["attrs"].is_object() {
            node["attrs"] = json!({});
        }
        node["attrs"]["lang"] = json!(l);
    }
}

/// The tag of a content control (`<w:sdtPr><w:tag w:val="…"/>`).
fn sdt_tag(e: &El) -> Option<&str> {
    e.child("w:sdtPr")
        .and_then(|p| p.child("w:tag"))
        .and_then(|t| t.attr("w:val"))
}

/// The bookmark around "Table 2" for the one around its number only, in a
/// Word copy Scrift made.
fn whole_target(bookmark: &str) -> &str {
    bookmark
        .strip_suffix("_n")
        .filter(|b| b.starts_with("_td_"))
        .unwrap_or(bookmark)
}

fn label_for(bookmark: &str) -> String {
    let clean: String = bookmark
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("w-{}", clean.trim_matches('-'))
}

impl<'a> Ctx<'a> {
    fn body(&mut self, body: &El, out: &mut Vec<Piece>) {
        for e in body.els() {
            self.block_el(e, out);
        }
    }

    fn block_el(&mut self, e: &El, out: &mut Vec<Piece>) {
        match e.name.as_str() {
            "w:p" => self.paragraph(e, out),
            "w:tbl" => {
                if self.in_toc {
                    return;
                }
                let t = self.table(e);
                out.push(t);
            }
            "w:sdt" => {
                let gallery = e
                    .child("w:sdtPr")
                    .and_then(|p| p.find("w:docPartGallery"))
                    .and_then(|g| g.attr("w:val"))
                    .unwrap_or("");
                if gallery.contains("Table of Contents") {
                    if !self.toc_done {
                        out.push(Piece::Toc(3));
                        self.toc_done = true;
                    }
                    return;
                }
                if let Some(tag) = sdt_tag(e)
                    && matches!(
                        self.lib.content_control(tag),
                        citations::Found::Bibliography
                    )
                {
                    self.bibliography(out);
                    return;
                }
                if let Some(c) = e.child("w:sdtContent") {
                    for k in c.els() {
                        self.block_el(k, out);
                    }
                }
            }
            "w:customXml" | "w:smartTag" | "w:ins" => {
                if e.name == "w:ins" {
                    self.tracked += 1;
                }
                for k in e.els() {
                    self.block_el(k, out);
                }
            }
            "w:del" => self.tracked += 1,
            "mc:AlternateContent" => {
                if let Some(c) = e.child("mc:Choice").or_else(|| e.child("mc:Fallback")) {
                    for k in c.els() {
                        self.block_el(k, out);
                    }
                }
            }
            _ => {}
        }
    }

    fn paragraph(&mut self, p: &El, out: &mut Vec<Piece>) {
        let ppr = p.child("w:pPr");
        let style = ppr.and_then(|x| x.val("w:pStyle"));
        let mut kind = self.styles.kind(style);
        if let Some(o) = ppr
            .and_then(|x| x.val("w:outlineLvl"))
            .and_then(|v| v.parse::<u8>().ok())
            && o < 6
            && kind == Kind::Normal
        {
            kind = Kind::Heading(o + 1);
        }
        let list = ppr
            .and_then(|x| x.child("w:numPr"))
            .and_then(|n| {
                Some((
                    n.val("w:numId")?.to_string(),
                    n.val("w:ilvl").and_then(|v| v.parse().ok()).unwrap_or(0),
                ))
            })
            .or_else(|| self.styles.numbering(style))
            .filter(|(id, _)| id != "0");
        let nest = list
            .as_ref()
            .map(|(_, l)| (*l).max(self.styles.list_level(style).unwrap_or(0)))
            .unwrap_or(0);
        if ppr.is_some_and(|x| x.on("w:pageBreakBefore")) {
            out.push(Piece::PageBreak);
        }
        let align = ppr.and_then(|x| x.val("w:jc")).map(str::to_string);
        let indent = ppr
            .and_then(|x| x.child("w:ind"))
            .and_then(|i| i.attr("w:firstLine").or_else(|| i.attr("w:firstLineChars")))
            .and_then(|v| v.parse::<i64>().ok())
            .is_some_and(|v| v > 0);

        let mut inline = vec![];
        let mut bookmarks = vec![];
        let mut pending: Vec<Piece> = vec![];
        let was_in_toc = self.in_toc;
        let was_in_bibl = self.in_bibl;
        self.runs(
            p,
            &mut inline,
            &mut bookmarks,
            &mut pending,
            Marks::default(),
            None,
        );
        if let Some(part) = self.part.take() {
            // The page break before the mark is the mark's own.
            out.push(part);
        }
        if self.ours
            && let Some(lang) = language_of(p)
        {
            for n in inline.iter_mut().filter(|n| n.is_object()) {
                n["_lang"] = json!(lang);
            }
        }
        let toc_here = pending.iter().any(|x| matches!(x, Piece::Toc(_)));
        let bibl_here = pending.iter().any(|x| matches!(x, Piece::Bibliography));
        if (was_in_bibl || self.in_bibl || bibl_here) && !matches!(kind, Kind::Heading(_)) {
            // The lines of a reference list are written by Scrift.
            out.extend(
                pending
                    .into_iter()
                    .filter(|x| matches!(x, Piece::Bibliography | Piece::PageBreak)),
            );
            return;
        }

        if kind == Kind::Toc
            || ((was_in_toc || self.in_toc || toc_here) && !matches!(kind, Kind::Heading(_)))
        {
            // Lines of a table of contents are rebuilt by Scrift.
            out.extend(
                pending
                    .into_iter()
                    .filter(|x| matches!(x, Piece::Toc(_) | Piece::PageBreak)),
            );
            return;
        }
        // Word users number display equations with a typed "(1)" beside them.
        let numbered = pending.iter().any(|x| matches!(x, Piece::Math { .. })) && {
            let t = plain(&inline);
            let t = t.trim();
            t.starts_with('(')
                && t.ends_with(')')
                && t[1..t.len() - 1]
                    .chars()
                    .all(|c| c.is_ascii_digit() || c == '.')
        };
        if numbered {
            inline.clear();
            for p in pending.iter_mut() {
                if let Piece::Math { math, valid } = p {
                    *p = Piece::Para {
                        kind: Kind::Normal,
                        inline: vec![
                            json!({"type": "_numberedMath", "attrs": {"math": math.clone(), "valid": *valid}}),
                        ],
                        list: None,
                        bookmarks: bookmarks.clone(),
                        align: None,
                        indent: false,
                    };
                }
            }
        }
        let mut before = vec![];
        let mut after = vec![];
        for piece in pending {
            match piece {
                Piece::Toc(_) | Piece::Bibliography => before.push(piece),
                other => after.push(other),
            }
        }
        out.extend(before);
        {
            let list = if matches!(kind, Kind::Heading(_)) {
                None
            } else {
                list.map(|(id, l)| (id, l, nest))
            };
            out.push(Piece::Para {
                kind,
                inline,
                list,
                bookmarks,
                align,
                indent,
            });
        }
        out.extend(after);
        // A section break that starts a new page.
        if let Some(sect) = ppr.and_then(|x| x.child("w:sectPr"))
            && !matches!(sect.val("w:type"), Some("continuous"))
        {
            out.push(Piece::PageBreak);
        }
    }

    /// Walks the runs of a paragraph (or hyperlink etc.), adding text nodes.
    /// Marks every piece of text gets here: open comments, and the tracked
    /// change it is part of.
    fn extra_marks(&self) -> Vec<Value> {
        let mut marks: Vec<Value> = self
            .open_comments
            .iter()
            .map(|c| json!({"type": "comment", "attrs": {"id": c}}))
            .collect();
        marks.extend(self.change.clone());
        marks
    }

    fn runs(
        &mut self,
        parent: &El,
        inline: &mut Vec<Value>,
        bookmarks: &mut Vec<String>,
        pending: &mut Vec<Piece>,
        marks: Marks,
        link: Option<&str>,
    ) {
        for e in parent.els() {
            match e.name.as_str() {
                "w:r" => self.run(e, inline, pending, marks, link),
                "w:hyperlink" => {
                    let href = e
                        .attr("r:id")
                        .and_then(|id| self.rels.get(id))
                        .filter(|(_, ext)| *ext)
                        .map(|(t, _)| t.clone());
                    let href = href.or_else(|| e.attr("w:anchor").map(|a| format!("#{a}")));
                    self.runs(
                        e,
                        inline,
                        bookmarks,
                        pending,
                        marks,
                        href.as_deref().filter(|h| !h.starts_with('#')),
                    );
                }
                "w:fldSimple" => {
                    let instr = e.attr("w:instr").unwrap_or("").trim().to_string();
                    self.field_result(&instr, e, inline, bookmarks, pending, marks, link);
                }
                "w:bookmarkStart" => {
                    if let Some(n) = e.attr("w:name")
                        && !n.starts_with("_GoBack")
                        && n != crate::docx::COPY_MARK
                    {
                        let kind = match n.trim_end_matches("_title") {
                            crate::docx::SUPPLEMENT_MARK => Some("supplement"),
                            crate::docx::APPENDIX_MARK => Some("appendix"),
                            _ => None,
                        };
                        if let Some(kind) = kind {
                            let title = n.ends_with("_title");
                            self.part = Some(Piece::Part { kind, title });
                            continue;
                        }
                        if whole_target(n) == n {
                            bookmarks.push(n.to_string());
                        }
                    }
                }
                "w:ins" | "w:del" | "w:moveTo" | "w:moveFrom" => {
                    // A tracked change comes in as a suggestion, with who and when.
                    self.tracked += 1;
                    let kind = if matches!(e.name.as_str(), "w:ins" | "w:moveTo") {
                        "insertion"
                    } else {
                        "deletion"
                    };
                    let mut attrs = serde_json::Map::new();
                    if let Some(a) = e.attr("w:author").filter(|a| !a.trim().is_empty()) {
                        attrs.insert(
                            "author".into(),
                            json!(a.chars().take(100).collect::<String>()),
                        );
                    }
                    if let Some(d) = e.attr("w:date").filter(|d| d.len() <= 40) {
                        attrs.insert("date".into(), json!(d));
                    }
                    let before = self.change.replace(json!({"type": kind, "attrs": attrs}));
                    self.runs(e, inline, bookmarks, pending, marks, link);
                    self.change = before;
                }
                "w:sdt" if sdt_tag(e).is_some_and(|t| t.starts_with("MENDELEY_")) => {
                    match self.lib.content_control(sdt_tag(e).unwrap_or("")) {
                        citations::Found::Citation(c) => {
                            self.citations += 1;
                            inline.push(citation_node(&c));
                        }
                        citations::Found::Bibliography => {
                            if !self.bibl_done {
                                pending.push(Piece::Bibliography);
                                self.bibl_done = true;
                            }
                        }
                        found => {
                            if matches!(found, citations::Found::Unreadable) {
                                self.cited_fields += 1;
                            }
                            let inner = e.child("w:sdtContent").unwrap_or(e);
                            self.runs(inner, inline, bookmarks, pending, marks, link);
                        }
                    }
                }
                "w:smartTag" | "w:customXml" | "w:sdt" | "w:sdtContent" | "w:dir" | "w:bdo" => {
                    let inner = if e.name == "w:sdt" {
                        e.child("w:sdtContent").unwrap_or(e)
                    } else {
                        e
                    };
                    self.runs(inner, inline, bookmarks, pending, marks, link);
                }
                "w:commentRangeStart" => {
                    if let Some(id) = e.attr("w:id") {
                        let id = format!("w-{id}");
                        if self.word_comments.contains_key(&id) && !self.open_comments.contains(&id)
                        {
                            self.open_comments.push(id.clone());
                            self.used_comments.push(id);
                        }
                    }
                }
                "w:commentRangeEnd" => {
                    if let Some(id) = e.attr("w:id") {
                        let id = format!("w-{id}");
                        self.open_comments.retain(|c| *c != id);
                    }
                }
                "m:oMath" => {
                    self.equations += 1;
                    let math = omml(e);
                    let valid = (self.check_math)(&math, false);
                    if !valid {
                        self.bad_equations += 1;
                    }
                    inline.push(
                        json!({"type": "mathInline", "attrs": {"math": math, "valid": valid}}),
                    );
                }
                "m:oMathPara" => {
                    for m in e.els().filter(|x| x.name == "m:oMath") {
                        self.equations += 1;
                        let math = omml(m);
                        let valid = (self.check_math)(&math, true);
                        if !valid {
                            self.bad_equations += 1;
                        }
                        pending.push(Piece::Math { math, valid });
                    }
                }
                "mc:AlternateContent" => {
                    if let Some(c) = e.child("mc:Choice").or_else(|| e.child("mc:Fallback")) {
                        self.runs(c, inline, bookmarks, pending, marks, link);
                    }
                }
                _ => {}
            }
        }
    }

    /// A simple field: keep its result, or turn a cross-reference into one.
    #[allow(clippy::too_many_arguments)]
    fn field_result(
        &mut self,
        instr: &str,
        e: &El,
        inline: &mut Vec<Value>,
        bookmarks: &mut Vec<String>,
        pending: &mut Vec<Piece>,
        marks: Marks,
        link: Option<&str>,
    ) {
        let word = instr.split_whitespace().next().unwrap_or("").to_uppercase();
        match word.as_str() {
            "REF" => {
                if let Some(target) = instr.split_whitespace().nth(1) {
                    let mut tmp = vec![];
                    self.runs(e, &mut tmp, bookmarks, pending, marks, link);
                    inline.push(json!({"type": "crossRef", "attrs": {"target": label_for(whole_target(target)), "fallback": plain(&tmp)}}));
                    return;
                }
            }
            "TOC" => {
                if !self.toc_done {
                    pending.push(Piece::Toc(toc_depth(instr)));
                    self.toc_done = true;
                }
                return;
            }
            _ => {}
        }
        match self.lib.field(instr) {
            citations::Found::Citation(c) => {
                self.citations += 1;
                inline.push(citation_node(&c));
                return;
            }
            citations::Found::Bibliography => {
                if !self.bibl_done {
                    pending.push(Piece::Bibliography);
                    self.bibl_done = true;
                }
                return;
            }
            citations::Found::Unreadable => self.cited_fields += 1,
            citations::Found::Other if word == "ADDIN" => self.cited_fields += 1,
            citations::Found::Other => {}
        }
        self.runs(e, inline, bookmarks, pending, marks, link);
    }

    fn run(
        &mut self,
        r: &El,
        inline: &mut Vec<Value>,
        pending: &mut Vec<Piece>,
        marks: Marks,
        link: Option<&str>,
    ) {
        let mut m = marks;
        if let Some(rpr) = r.child("w:rPr") {
            m.bold |= rpr.on("w:b");
            m.italic |= rpr.on("w:i");
            m.underline |= rpr
                .child("w:u")
                .is_some_and(|u| !matches!(u.attr("w:val"), Some("none")));
            m.strike |= rpr.on("w:strike") || rpr.on("w:dstrike");
            match rpr.val("w:vertAlign") {
                Some("superscript") => m.sup = true,
                Some("subscript") => m.sub = true,
                _ => {}
            }
            if rpr
                .val("w:rStyle")
                .is_some_and(|s| s.eq_ignore_ascii_case("Hyperlink"))
            {
                m.underline = false;
            } else if let Some(c) = rpr
                .val("w:color")
                .filter(|c| *c != "auto" && *c != "000000")
                .and_then(|c| u32::from_str_radix(c, 16).ok())
            {
                m.color = Some(c);
            }
            if let Some(h) = rpr.val("w:highlight").and_then(highlight_rgb) {
                m.highlight = Some(h);
            } else if let Some(h) = rpr
                .child("w:shd")
                .and_then(|x| x.attr("w:fill"))
                .filter(|f| *f != "auto" && *f != "FFFFFF")
                .and_then(|f| u32::from_str_radix(f, 16).ok())
            {
                m.highlight = Some(h);
            }
        }
        for e in r.els() {
            // Inside a complex field: skip the instruction; take the result.
            let in_instr = self.fields.last().is_some_and(|f| !f.result);
            match e.name.as_str() {
                "w:fldChar" => match e.attr("w:fldCharType") {
                    Some("begin") => self.fields.push(Field {
                        data: e.child("w:fldData").map(|d| d.text()).unwrap_or_default(),
                        ..Default::default()
                    }),
                    Some("separate") => {
                        if let Some(f) = self.fields.last_mut() {
                            f.result = true;
                            let instr = f.instr.trim().to_string();
                            let word = instr.split_whitespace().next().unwrap_or("").to_uppercase();
                            if word == "TOC" {
                                if !self.toc_done {
                                    pending.push(Piece::Toc(toc_depth(&instr)));
                                    self.toc_done = true;
                                }
                                self.in_toc = true;
                            }
                            match self.lib.field(&instr) {
                                citations::Found::Citation(c) => {
                                    // The text Word shows is replaced at the field's end.
                                    f.cite = true;
                                    self.citations += 1;
                                    let mut node = citation_node(&c);
                                    node["_open"] = json!(true);
                                    inline.push(node);
                                }
                                citations::Found::Bibliography => {
                                    f.bibl = true;
                                    self.in_bibl = true;
                                    if !self.bibl_done {
                                        pending.push(Piece::Bibliography);
                                        self.bibl_done = true;
                                    }
                                }
                                citations::Found::Unreadable => self.cited_fields += 1,
                                citations::Found::Other if word == "ADDIN" => {
                                    self.cited_fields += 1
                                }
                                citations::Found::Other => {}
                            }
                            if word == "REF"
                                && let Some(t) = instr.split_whitespace().nth(1)
                            {
                                // The result text that follows becomes the fallback.
                                inline.push(
                                    json!({"type": "_refstart", "attrs": {"target": label_for(whole_target(t))}}),
                                );
                            }
                        }
                    }
                    Some("end") => {
                        if let Some(f) = self.fields.pop() {
                            let upper = f.instr.trim().to_uppercase();
                            if upper.starts_with("TOC") {
                                self.in_toc = false;
                            }
                            if f.bibl {
                                self.in_bibl = false;
                            }
                            // EndNote keeps a long citation in a field inside the
                            // instruction of its own: hand it to the outer field.
                            if upper.starts_with("ADDIN EN.CITE.DATA")
                                && let Some(outer) = self.fields.last_mut()
                                && let Some(bytes) = citations::base64(&f.data)
                            {
                                outer.instr.push(' ');
                                outer.instr.push_str(&String::from_utf8_lossy(&bytes));
                            }
                            if f.cite
                                && let Some(at) = inline.iter().rposition(|x| x["_open"] == true)
                            {
                                inline.truncate(at + 1);
                                if let Some(o) = inline[at].as_object_mut() {
                                    o.remove("_open");
                                }
                            }
                            if upper.starts_with("REF ")
                                && let Some(at) =
                                    inline.iter().rposition(|x| x["type"] == "_refstart")
                            {
                                let shown: Vec<Value> = inline.drain(at + 1..).collect();
                                let target = inline[at]["attrs"]["target"].clone();
                                inline[at] = json!({"type": "crossRef", "attrs": {"target": target, "fallback": plain(&shown)}});
                            }
                        }
                    }
                    _ => {}
                },
                "w:instrText" => {
                    if let Some(f) = self.fields.last_mut() {
                        f.instr.push_str(&e.text());
                    }
                }
                _ if in_instr => {}
                "w:t" | "w:delText" => push_text(inline, &e.text(), m, link, &self.extra_marks()),
                "w:tab" | "w:ptab" => push_text(inline, " ", m, link, &self.extra_marks()),
                "w:noBreakHyphen" => push_text(inline, "-", m, link, &self.extra_marks()),
                "w:sym" => {
                    if let Some(c) = e
                        .attr("w:char")
                        .and_then(|c| u32::from_str_radix(c, 16).ok())
                        .and_then(char::from_u32)
                    {
                        let c = if (0xF000..0xF100).contains(&(c as u32)) {
                            '•'
                        } else {
                            c
                        };
                        push_text(inline, &c.to_string(), m, link, &self.extra_marks());
                    }
                }
                "w:br" | "w:cr" => {
                    if e.attr("w:type") == Some("page") {
                        pending.push(Piece::PageBreak);
                    } else if e.attr("w:type") != Some("column") {
                        inline.push(json!({"type": "hardBreak"}));
                    }
                }
                "w:footnoteReference" | "w:endnoteReference" => {
                    let id = e.attr("w:id").unwrap_or("");
                    let text = if e.name == "w:footnoteReference" {
                        self.footnotes.get(id)
                    } else {
                        self.endnotes.get(id)
                    };
                    if let Some(t) = text {
                        inline.push(json!({"type": "footnote", "attrs": {"text": t}}));
                    }
                }
                "w:drawing" => self.drawing(e, pending),
                "w:pict" | "w:object" => {
                    let mut data = vec![];
                    e.find_all("v:imagedata", &mut data);
                    if let Some(id) = data.first().and_then(|d| d.attr("r:id")) {
                        let id = id.to_string();
                        self.picture(&id, None, pending);
                    } else if e.find("v:textbox").is_some() {
                        self.text_box(e, pending);
                    }
                }
                "mc:AlternateContent" => {
                    if let Some(c) = e.child("mc:Choice").or_else(|| e.child("mc:Fallback")) {
                        let wrapper = El {
                            name: "w:r".into(),
                            attrs: vec![],
                            kids: c.kids.clone(),
                        };
                        self.run(&wrapper, inline, pending, marks, link);
                    }
                }
                _ => {}
            }
        }
    }

    /// The reference list, once: Scrift writes its own.
    fn bibliography(&mut self, out: &mut Vec<Piece>) {
        if !self.bibl_done {
            out.push(Piece::Bibliography);
            self.bibl_done = true;
        }
    }

    fn drawing(&mut self, d: &El, pending: &mut Vec<Piece>) {
        if d.find("wps:txbx").is_some() || d.find("w:txbxContent").is_some() {
            self.text_box(d, pending);
            return;
        }
        let Some(blip) = d.find("a:blip") else {
            // Charts and SmartArt have no picture to bring along.
            if d.find("c:chart").is_some() || d.find("dgm:relIds").is_some() {
                self.bad_images
                    .push("a Word chart or SmartArt diagram".into());
            }
            return;
        };
        let Some(id) = blip.attr("r:embed").map(str::to_string) else {
            return;
        };
        let width = d
            .find("wp:extent")
            .and_then(|x| x.attr("cx"))
            .and_then(|v| v.parse::<f64>().ok());
        self.picture(&id, width, pending);
    }

    /// A Word text box becomes a Scrift text box with its paragraphs and
    /// lists, its fill and its line colour.
    fn text_box(&mut self, d: &El, pending: &mut Vec<Piece>) {
        let Some(content) = d.find("w:txbxContent") else {
            return;
        };
        let mut pieces = vec![];
        for e in content.els() {
            self.block_el(e, &mut pieces);
        }
        let mut blocks = vec![];
        for p in pieces {
            match p {
                Piece::Para { inline, .. } if !inline.is_empty() => {
                    blocks.push(json!({"type": "paragraph", "content": inline}))
                }
                Piece::Table { node, .. } => blocks.push(json!({
                    "type": "tableFigure", "attrs": {"style": "grid", "placement": "here"},
                    "content": [node, {"type": "tableCaption"}]
                })),
                _ => {}
            }
        }
        if blocks.is_empty() {
            return;
        }
        let color = |path: &[&str]| -> Option<String> {
            let mut el = d.find("wps:spPr")?;
            for name in path {
                el = el.child(name)?;
            }
            el.child("a:srgbClr")
                .and_then(|c| c.attr("val"))
                .filter(|v| v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()))
                .map(|v| format!("#{}", v.to_lowercase()))
        };
        let mut attrs = json!({"layout": "full"});
        if let Some(f) = color(&["a:solidFill"]) {
            attrs["fill"] = json!(f);
        }
        if let Some(c) = color(&["a:ln", "a:solidFill"]) {
            attrs["border"] = json!(c);
        }
        if d.find("wps:spPr")
            .and_then(|p| p.child("a:ln"))
            .is_some_and(|ln| ln.child("a:noFill").is_some())
        {
            attrs["borderWidth"] = json!(0);
        }
        self.text_boxes += 1;
        pending.push(Piece::Block(
            json!({"type": "textBox", "attrs": attrs, "content": blocks}),
        ));
    }

    fn picture(&mut self, rel: &str, width_emu: Option<f64>, pending: &mut Vec<Piece>) {
        let Some((path, external)) = self.rels.get(rel).cloned() else {
            return;
        };
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        if external {
            self.bad_images
                .push(format!("{name} (a linked picture, not stored in the file)"));
            return;
        }
        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "svg" | "gif") {
            self.bad_images.push(format!(
                "{name} (.{ext} pictures cannot be used; save it as PNG or PDF and insert it again)"
            ));
            return;
        }
        let Some(data) = self.pkg.files.get(&path) else {
            return;
        };
        self.images += 1;
        let file_name = format!("word-{}", name);
        match (self.store)(&file_name, data) {
            Ok(stored) => {
                let fraction = width_emu.map(|w| w / self.text_width_emu).unwrap_or(1.0);
                let width = if fraction > 0.85 {
                    "100%"
                } else if fraction > 0.62 {
                    "75%"
                } else if fraction > 0.4 {
                    "50%"
                } else {
                    "33%"
                };
                pending.push(Piece::Figure {
                    src: format!("assets/{stored}"),
                    width: width.into(),
                });
            }
            Err(e) => self.bad_images.push(format!("{name} ({e})")),
        }
    }

    fn table(&mut self, t: &El) -> Piece {
        let styled_grid = t
            .child("w:tblPr")
            .and_then(|p| p.val("w:tblStyle"))
            .is_some_and(|s| s.to_lowercase().contains("grid"));
        let grid_borders = styled_grid
            || t.child("w:tblPr")
                .and_then(|p| p.child("w:tblBorders"))
                .and_then(|b| b.child("w:insideV"))
                .is_some_and(|v| !matches!(v.attr("w:val"), Some("nil" | "none")));
        let look_first_row = t
            .child("w:tblPr")
            .and_then(|p| p.child("w:tblLook"))
            .map(|l| {
                l.attr("w:firstRow") == Some("1")
                    || l.attr("w:val")
                        .and_then(|v| u32::from_str_radix(v, 16).ok())
                        .is_some_and(|v| v & 0x20 != 0)
            })
            .unwrap_or(false);
        // Each row as cells: (grid column, colspan, vmerge state, content, align)
        struct Cell {
            col: usize,
            colspan: usize,
            merge: Option<bool>, // Some(true) = restart, Some(false) = continue
            content: Vec<Value>,
            align: Option<String>,
            rowspan: usize,
        }
        let mut rows: Vec<(bool, Vec<Cell>)> = vec![];
        for (ri, tr) in t.els().filter(|e| e.name == "w:tr").enumerate() {
            let header = tr
                .child("w:trPr")
                .is_some_and(|p| p.child("w:tblHeader").is_some())
                || (ri == 0 && look_first_row);
            let mut col = tr
                .child("w:trPr")
                .and_then(|p| p.val("w:gridBefore"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            let mut cells = vec![];
            for tc in tr.els().filter(|e| e.name == "w:tc") {
                let tcpr = tc.child("w:tcPr");
                let colspan = tcpr
                    .and_then(|p| p.val("w:gridSpan"))
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(1usize)
                    .max(1);
                let merge = tcpr
                    .and_then(|p| p.child("w:vMerge"))
                    .map(|m| m.attr("w:val") == Some("restart"));
                let mut content = vec![];
                let mut align = None;
                for p in tc.els().filter(|e| e.name == "w:p") {
                    let mut inline = vec![];
                    let mut bm = vec![];
                    let mut pending = vec![];
                    self.runs(
                        p,
                        &mut inline,
                        &mut bm,
                        &mut pending,
                        Marks::default(),
                        None,
                    );
                    if align.is_none() {
                        align = p
                            .child("w:pPr")
                            .and_then(|x| x.val("w:jc"))
                            .map(|j| match j {
                                "center" => "center".to_string(),
                                "right" | "end" => "right".to_string(),
                                _ => "left".to_string(),
                            });
                    }
                    content.push(json!({"type": "paragraph", "content": inline}));
                }
                if content.is_empty() {
                    content.push(json!({"type": "paragraph"}));
                }
                cells.push(Cell {
                    col,
                    colspan,
                    merge,
                    content,
                    align,
                    rowspan: 1,
                });
                col += colspan;
            }
            rows.push((header, cells));
        }
        // Vertical merges become row spans on the first cell.
        for r in 0..rows.len() {
            for c in 0..rows[r].1.len() {
                if rows[r].1[c].merge == Some(true) {
                    let col = rows[r].1[c].col;
                    let mut span = 1;
                    for below in rows.iter().skip(r + 1) {
                        if below
                            .1
                            .iter()
                            .any(|x| x.col == col && x.merge == Some(false))
                        {
                            span += 1;
                        } else {
                            break;
                        }
                    }
                    rows[r].1[c].rowspan = span;
                }
            }
        }
        let mut json_rows = vec![];
        for (header, cells) in rows {
            let kind = if header { "tableHeader" } else { "tableCell" };
            let cells: Vec<Value> = cells
                .into_iter()
                .filter(|c| c.merge != Some(false))
                .map(|c| {
                    let mut attrs = json!({"colspan": c.colspan, "rowspan": c.rowspan});
                    if let Some(a) = c.align.filter(|a| a != "left") {
                        attrs["align"] = json!(a);
                    }
                    json!({"type": kind, "attrs": attrs, "content": c.content})
                })
                .collect();
            if !cells.is_empty() {
                json_rows.push(json!({"type": "tableRow", "content": cells}));
            }
        }
        Piece::Table {
            node: json!({"type": "table", "content": json_rows}),
            has_grid: grid_borders,
        }
    }
}

/// Word's comments, by "w-<id>", as Scrift comments.
fn load_comments(pkg: &Package) -> HashMap<String, Value> {
    let mut out = HashMap::new();
    let Some(x) = pkg.xml("word/comments.xml") else {
        return out;
    };
    let mut list = vec![];
    x.find_all("w:comment", &mut list);
    for c in list {
        let Some(id) = c.attr("w:id") else { continue };
        let paras: Vec<String> = c
            .els()
            .filter(|p| p.name == "w:p")
            .map(|p| {
                let mut ts = vec![];
                p.find_all("w:t", &mut ts);
                ts.iter().map(|t| t.text()).collect::<String>()
            })
            .filter(|t| !t.trim().is_empty())
            .collect();
        out.insert(
            format!("w-{id}"),
            json!({
                "id": format!("w-{id}"),
                "author": c.attr("w:author").unwrap_or("Word"),
                "created": c.attr("w:date").unwrap_or(""),
                "text": paras.join("\n"),
                "resolved": false,
                "replies": []
            }),
        );
    }
    out
}

fn toc_depth(instr: &str) -> u8 {
    // \o "1-3"
    instr
        .split("\\o")
        .nth(1)
        .and_then(|r| r.trim().trim_start_matches('"').split('-').nth(1))
        .and_then(|d| {
            d.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
                .parse()
                .ok()
        })
        .unwrap_or(3u8)
        .clamp(1, 4)
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Marks {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    sub: bool,
    sup: bool,
    /// Text colour and highlight as 0xRRGGBB.
    color: Option<u32>,
    highlight: Option<u32>,
}

/// Word's named highlight colours.
fn highlight_rgb(name: &str) -> Option<u32> {
    Some(match name {
        "yellow" => 0xFFF59D,
        "green" => 0xC8E6C9,
        "cyan" => 0xB2EBF2,
        "magenta" => 0xF8BBD0,
        "blue" => 0xBBDEFB,
        "red" => 0xFFCDD2,
        "lightGray" => 0xE0E0E0,
        "darkGray" => 0xBDBDBD,
        "darkYellow" => 0xFFE082,
        "darkGreen" => 0xA5D6A7,
        "darkCyan" => 0x80DEEA,
        "darkMagenta" => 0xE1BEE7,
        "darkBlue" => 0x90CAF9,
        "darkRed" => 0xEF9A9A,
        _ => return None,
    })
}

/// Adds text, merging it with the previous text node when the formatting
/// is the same (Word splits text into many runs).
fn push_text(inline: &mut Vec<Value>, text: &str, m: Marks, link: Option<&str>, extra: &[Value]) {
    if text.is_empty() {
        return;
    }
    let mut marks = vec![];
    if m.bold {
        marks.push(json!({"type": "bold"}));
    }
    if m.italic {
        marks.push(json!({"type": "italic"}));
    }
    if m.underline {
        marks.push(json!({"type": "underline"}));
    }
    if m.strike {
        marks.push(json!({"type": "strike"}));
    }
    if m.sub {
        marks.push(json!({"type": "subscript"}));
    } else if m.sup {
        marks.push(json!({"type": "superscript"}));
    }
    if let Some(h) = link {
        marks.push(json!({"type": "link", "attrs": {"href": h}}));
    }
    if let Some(c) = m.color {
        marks.push(json!({"type": "textStyle", "attrs": {"color": format!("#{c:06x}")}}));
    }
    if let Some(h) = m.highlight {
        marks.push(json!({"type": "highlight", "attrs": {"color": format!("#{h:06x}")}}));
    }
    marks.extend(extra.iter().cloned());
    if let Some(last) = inline.last_mut()
        && last["type"] == "text"
        && last.get("marks").cloned().unwrap_or(json!([])) == json!(marks)
    {
        let joined = format!("{}{}", last["text"].as_str().unwrap_or(""), text);
        last["text"] = json!(joined);
        return;
    }
    let mut node = json!({"type": "text", "text": text});
    if !marks.is_empty() {
        node["marks"] = json!(marks);
    }
    inline.push(node);
}

fn plain(inline: &[Value]) -> String {
    inline.iter().filter_map(|n| n["text"].as_str()).collect()
}

/// Removes a leading "Figure 3." / "Tabel 2:" from a caption: Scrift
/// numbers captions itself.
fn strip_caption_label(inline: &mut Vec<Value>) {
    let text = plain(inline);
    let words = ["figure", "fig.", "figur", "table", "tabel", "tab."];
    let lower = text.to_lowercase();
    let Some(w) = words.iter().find(|w| lower.starts_with(*w)) else {
        return;
    };
    let rest = &text[w.len()..];
    let trimmed = rest.trim_start();
    // "Table S1", "Figure B2": in a supplement or an appendix.
    let letter = trimmed.chars().next().filter(char::is_ascii_uppercase);
    let trimmed = letter
        .and_then(|_| {
            trimmed[1..]
                .starts_with(|c: char| c.is_ascii_digit())
                .then(|| &trimmed[1..])
        })
        .unwrap_or(trimmed);
    let digits: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    if digits.chars().next().is_none_or(|c| !c.is_ascii_digit()) {
        return;
    }
    let after = &trimmed[digits.len()..];
    let after = after.trim_start_matches([':', '.', '–', '-', ' ', '\u{a0}']);
    let cut = text.len() - after.len();
    remove_prefix(inline, cut);
}

fn remove_prefix(inline: &mut Vec<Value>, mut n: usize) {
    while n > 0 && !inline.is_empty() {
        let Some(t) = inline[0]["text"].as_str().map(str::to_string) else {
            inline.remove(0);
            continue;
        };
        if t.len() <= n {
            n -= t.len();
            inline.remove(0);
        } else {
            let mut cut = n;
            while !t.is_char_boundary(cut) {
                cut += 1;
            }
            inline[0]["text"] = json!(t[cut..].to_string());
            n = 0;
        }
    }
}

/// Removes typed heading numbers ("2.1 Methods"): Scrift numbers
/// headings itself.
fn strip_heading_number(inline: &mut Vec<Value>, always: bool) {
    let text = plain(inline);
    let num: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if num.is_empty() || !num.chars().next().unwrap().is_ascii_digit() {
        return;
    }
    let rest = &text[num.len()..];
    let tab = rest.starts_with('\t') || rest.starts_with(' ') && always;
    if tab {
        let cut = num.len() + rest.len() - rest.trim_start().len();
        remove_prefix(inline, cut);
    }
}

/// Removes "Appendix A.", "S1.2" or "B.1" before a heading in a supplement
/// or appendices of a Word copy Scrift made.
fn strip_part_number(inline: &mut Vec<Value>) {
    let text = plain(inline);
    let mut rest = text.as_str();
    let word = ["Appendix ", "Bilag "]
        .iter()
        .find_map(|w| rest.strip_prefix(w));
    if let Some(r) = word {
        rest = r;
    }
    let number = rest.split(['\t', ' ']).next().unwrap_or("");
    let letters = number.chars().take_while(char::is_ascii_uppercase).count();
    let ok = (1..=3).contains(&letters)
        && number[letters..]
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.')
        && (word.is_some() || number.len() > letters);
    if ok {
        let after = &rest[number.len()..];
        remove_prefix(inline, text.len() - after.trim_start().len());
    }
}

/// Reads a Word document. `store` saves a picture into the new document's
/// assets and returns its file name there.
/// `check_math` tells whether Typst can typeset an equation (math, display).
/// Keeps a picture from the Word file; returns its name in the document.
pub type StoreImage<'a> = dyn FnMut(&str, &[u8]) -> Result<String, String> + 'a;
/// Whether Typst can read an equation (source, display).
pub type CheckMath<'a> = dyn FnMut(&str, bool) -> bool + 'a;

pub fn import<'a>(
    data: &[u8],
    store: &'a mut StoreImage<'a>,
    check_math: &'a mut CheckMath<'a>,
) -> Result<Imported, String> {
    let pkg = Package::open(data)?;
    let document = pkg
        .xml("word/document.xml")
        .ok_or("The Word document could not be read.")?;
    let body = document
        .find("w:body")
        .ok_or("The Word document has no text.")?;

    let note_texts = |part: &str, tag: &str| -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Some(x) = pkg.xml(part) {
            let mut list = vec![];
            x.find_all(tag, &mut list);
            for n in list {
                if n.attr("w:type").is_some_and(|t| t != "normal") {
                    continue;
                }
                let mut ts = vec![];
                n.find_all("w:t", &mut ts);
                let text: String = ts.iter().map(|t| t.text()).collect::<Vec<_>>().join("");
                if let Some(id) = n.attr("w:id") {
                    map.insert(id.to_string(), text.trim().to_string());
                }
            }
        }
        map
    };

    // Page width minus margins, to judge picture widths.
    let sect = body.child("w:sectPr");
    let page_w = sect
        .and_then(|s| s.child("w:pgSz"))
        .and_then(|p| p.attr("w:w"))
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(11906.0);
    let margins = sect
        .and_then(|s| s.child("w:pgMar"))
        .map(|m| {
            m.attr("w:left")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1417.0)
                + m.attr("w:right")
                    .and_then(|v| v.parse::<f64>().ok())
                    .unwrap_or(1417.0)
        })
        .unwrap_or(2834.0);

    let language = pkg
        .xml("word/styles.xml")
        .and_then(|s| {
            s.find("w:docDefaults")
                .and_then(|d| d.find("w:lang"))
                .and_then(|l| l.attr("w:val"))
                .map(str::to_string)
        })
        .map(|l| {
            if l.to_lowercase().starts_with("da") {
                "da".to_string()
            } else {
                "en".to_string()
            }
        })
        .unwrap_or_else(|| "en".into());

    // Word's own sources, and the style Zotero or Word was set to.
    let mut names: Vec<&String> = pkg
        .files
        .keys()
        .filter(|n| n.starts_with("customXml/item") && !n.contains("Props") && n.ends_with(".xml"))
        .collect();
    names.sort();
    let mut sources = vec![];
    let mut word_style = None;
    for n in names {
        let data = &pkg.files[n];
        if String::from_utf8_lossy(data).contains("bibliography") {
            let (found, style) = word_sources(data);
            sources.extend(found);
            word_style = word_style.or(style);
        }
    }
    let mut lib = citations::Library::new(sources);
    lib.style = word_style;
    if let Some(custom) = pkg.files.get("docProps/custom.xml") {
        let text = String::from_utf8_lossy(custom);
        if text.contains("ZOTERO_PREF") {
            lib.zotero_prefs(&text);
        }
    }

    let mut ctx = Ctx {
        pkg: &pkg,
        styles: Styles::load(&pkg),
        numbering: Numbering::load(&pkg),
        rels: pkg.rels("word/document.xml"),
        footnotes: note_texts("word/footnotes.xml", "w:footnote"),
        endnotes: note_texts("word/endnotes.xml", "w:endnote"),
        store,
        check_math,
        bad_equations: 0,
        word_comments: load_comments(&pkg),
        open_comments: vec![],
        used_comments: vec![],
        text_width_emu: ((page_w - margins).max(2000.0)) * 635.0,
        fields: vec![],
        in_toc: false,
        toc_done: false,
        in_bibl: false,
        bibl_done: false,
        lib,
        citations: 0,
        equations: 0,
        text_boxes: 0,
        bad_images: vec![],
        tracked: 0,
        change: None,
        cited_fields: 0,
        images: 0,
        ours: pkg
            .files
            .get("word/document.xml")
            .is_some_and(|d| crate::docx::made_by_scrift(d)),
        part: None,
    };
    let mut pieces = vec![];
    ctx.body(body, &mut pieces);

    // Typed heading numbers are removed when every heading has one.
    let headings: Vec<String> = pieces
        .iter()
        .filter_map(|p| match p {
            Piece::Para {
                kind: Kind::Heading(_),
                inline,
                ..
            } => Some(plain(inline)),
            _ => None,
        })
        .collect();
    let all_numbered = !headings.is_empty()
        && headings
            .iter()
            .all(|h| h.chars().next().is_some_and(|c| c.is_ascii_digit()));

    let mut doc = assemble(pieces, &ctx.numbering, all_numbered);
    settle_language(&mut doc, &language);

    // Scrift gives the reference list its heading, so Word's goes; an
    // unusual one is kept as the list's title.
    let mut references_title = None;
    if let Some(blocks) = doc["content"].as_array_mut()
        && let Some(i) = blocks.iter().position(|b| b["type"] == "bibliography")
        && i > 0
        && blocks[i - 1]["type"] == "heading"
    {
        let title = plain(&inline_of(&blocks[i - 1]));
        let title = title.trim().to_string();
        blocks.remove(i - 1);
        let usual = [
            "references",
            "reference list",
            "referencer",
            "bibliography",
            "litteratur",
            "litteraturliste",
            "literature",
            "works cited",
            "kilder",
        ];
        if !title.is_empty() && !usual.contains(&title.to_lowercase().as_str()) {
            references_title = Some(title);
        }
    }

    let mut notes = vec![];
    if ctx.bad_equations > 0 {
        notes.push(format!(
            "{} of {} equations could not be converted exactly and are marked in red; click one to fix it.",
            ctx.bad_equations, ctx.equations
        ));
    } else if ctx.equations > 0 {
        notes.push(format!(
            "{} equation{} came across; check them, as Word's equation format is converted.",
            ctx.equations,
            if ctx.equations == 1 { "" } else { "s" }
        ));
    }
    if ctx.text_boxes > 0 {
        notes.push(format!(
            "{} text box{} came across as Scrift text boxes, in the text where they were anchored.",
            ctx.text_boxes,
            if ctx.text_boxes == 1 { "" } else { "es" }
        ));
    }
    for b in &ctx.bad_images {
        notes.push(format!("A picture was left out: {b}."));
    }
    let references = std::mem::take(&mut ctx.lib.refs);
    if ctx.citations > 0 || !references.is_empty() {
        let works = references.len();
        notes.push(format!(
            "{} citation{} came across as Scrift citations, and {} work{} went into the reference library (References → Manage references).",
            ctx.citations,
            if ctx.citations == 1 { "" } else { "s" },
            works,
            if works == 1 { "" } else { "s" }
        ));
    }
    if ctx.cited_fields > 0 {
        notes.push(format!(
            "{} citation or reference-list field{} (from Zotero, EndNote or Mendeley) could not be read and came in as plain text. Insert them again with References → Insert citation to have them update.",
            ctx.cited_fields,
            if ctx.cited_fields == 1 { "" } else { "s" }
        ));
    }
    let comments: Vec<Value> = ctx
        .used_comments
        .iter()
        .filter_map(|id| ctx.word_comments.get(id).cloned())
        .collect();
    if !comments.is_empty() {
        notes.push(if comments.len() == 1 {
            "1 comment came across (Review → Show comments).".to_string()
        } else {
            format!(
                "{} comments came across (Review → Show comments).",
                comments.len()
            )
        });
    }
    if ctx.tracked > 0 {
        notes.push(
            "Tracked changes came across as suggestions: Review → Track changes to accept or reject them."
                .into(),
        );
    }
    if ctx.images > 0 {
        notes.push(if ctx.images == 1 {
            "1 picture became a figure. Its size is rounded to full, ¾, half or a third of the page width.".to_string()
        } else {
            format!("{} pictures became figures. Their sizes are rounded to full, ¾, half or a third of the page width.", ctx.images)
        });
    }
    notes.push("Fonts, colours and spacing come from the Scrift design (Layout tab), not from the Word file.".into());

    Ok(Imported {
        doc,
        language,
        notes,
        comments,
        references,
        citation_style: ctx.lib.style.clone(),
        references_title,
    })
}

/// Joins paragraphs into lists, quotes, figures with captions and tables
/// with captions, and gives cross-reference targets their labels.
fn assemble(pieces: Vec<Piece>, numbering: &Numbering, strip_numbers: bool) -> Value {
    let mut blocks: Vec<Value> = vec![];
    let mut title_done = false;
    let mut labels: Vec<String> = vec![];
    let mut i = 0;
    let n = pieces.len();
    let pieces: Vec<Option<Piece>> = pieces.into_iter().map(Some).collect();
    let mut pieces = pieces;
    // Past the start of a supplement or appendices.
    let mut in_part = false;

    // Is piece `j` a caption paragraph? Returns its text with the label stripped.
    fn caption_at(pieces: &mut [Option<Piece>], j: usize) -> Option<(Vec<Value>, Vec<String>)> {
        if let Some(Some(Piece::Para {
            kind,
            inline,
            bookmarks,
            ..
        })) = pieces.get(j)
        {
            let text = plain(inline).to_lowercase();
            let looks = ["figure ", "fig. ", "figur ", "table ", "tabel "]
                .iter()
                .any(|w| text.starts_with(w))
                && text.len() < 600;
            if *kind == Kind::Caption || looks {
                let mut inline = inline.clone();
                let bm = bookmarks.clone();
                strip_caption_label(&mut inline);
                pieces[j] = None;
                return Some((inline, bm));
            }
        }
        None
    }

    while i < n {
        let Some(piece) = pieces[i].take() else {
            i += 1;
            continue;
        };
        match piece {
            Piece::PageBreak => {
                if blocks.last().is_some_and(|b| b["type"] != "pageBreak") {
                    blocks.push(json!({"type": "pageBreak"}));
                }
            }
            Piece::Toc(depth) => {
                blocks.push(json!({"type": "tableOfContents", "attrs": {"depth": depth}}))
            }
            Piece::Bibliography => blocks.push(json!({"type": "bibliography"})),
            Piece::Part { kind, title } => {
                let new_page = blocks.pop_if(|b| b["type"] == "pageBreak").is_some();
                let mut text = String::new();
                if title && let Some(Some(Piece::Para { inline, .. })) = pieces.get(i + 1) {
                    text = plain(inline).trim().to_string();
                    pieces[i + 1] = None;
                }
                in_part = true;
                blocks.push(json!({"type": "partStart", "attrs": {"kind": kind, "title": text, "newPage": new_page}}));
            }
            Piece::Block(node) => blocks.push(node),
            Piece::Math { math, valid } => {
                blocks.push(json!({"type": "mathBlock", "attrs": {"math": math, "valid": valid, "numbered": false, "label": format!("eq-w{}", blocks.len())}}));
            }
            Piece::Figure { src, width } => {
                let caption = caption_at(&mut pieces, i + 1);
                let (content, bm) = caption.unwrap_or_default();
                let label = bm
                    .first()
                    .map(|b| label_for(b))
                    .unwrap_or_else(|| format!("fig-w{}", blocks.len()));
                labels.push(label.clone());
                let mut fig = json!({"type": "figure", "attrs": {"src": src, "width": width, "placement": "here", "label": label}});
                if !content.is_empty() {
                    fig["content"] = json!(content);
                }
                blocks.push(fig);
                // Extra bookmarks on the caption (several references).
                for b in bm.iter().skip(1) {
                    blocks.last_mut().unwrap()["attrs"]["aliases"] = json!([label_for(b)]);
                }
            }
            Piece::Table { node, has_grid } => {
                // A caption just above wins (journals' style), else just below.
                let mut caption = None;
                let mut position = "above";
                if let Some(prev) = blocks.pop_if(|p| p.get("_caption").is_some()) {
                    caption = Some((
                        prev["content"].as_array().cloned().unwrap_or_default(),
                        prev["_bookmarks"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|x| x.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                    ));
                }
                if caption.is_none()
                    && let Some(c) = caption_at(&mut pieces, i + 1)
                {
                    caption = Some(c);
                    position = "below";
                }
                let (content, bm): (Vec<Value>, Vec<String>) = caption.unwrap_or_default();
                let label = bm
                    .first()
                    .map(|b| label_for(b))
                    .unwrap_or_else(|| format!("tab-w{}", blocks.len()));
                labels.push(label.clone());
                let mut parts = vec![node];
                parts.push(json!({"type": "tableCaption", "content": content}));
                blocks.push(json!({"type": "tableFigure", "attrs": {
                    "style": if has_grid { "grid" } else { "booktabs" },
                    "captionPosition": position, "placement": "here", "fontSize": "normal", "width": "natural", "label": label
                }, "content": parts}));
            }
            Piece::Para {
                inline, bookmarks, ..
            } if inline.first().is_some_and(|x| x["type"] == "_numberedMath") => {
                let a = &inline[0]["attrs"];
                let label = bookmarks
                    .first()
                    .map(|b| label_for(b))
                    .unwrap_or_else(|| format!("eq-w{}", blocks.len()));
                labels.push(label.clone());
                blocks.push(json!({"type": "mathBlock", "attrs": {"math": a["math"], "valid": a["valid"], "numbered": true, "label": label}}));
            }
            Piece::Para {
                kind,
                mut inline,
                list,
                bookmarks,
                align,
                indent,
            } => {
                let empty = plain(&inline).trim().is_empty()
                    && !inline
                        .iter()
                        .any(|x| x["type"] == "footnote" || x["type"] == "crossRef");
                // A "TOC Heading" paragraph (Contents, References): dropped
                // before a contents list, which brings its own title.
                if kind == Kind::Skip {
                    let toc_next = matches!(pieces.get(i + 1), Some(Some(Piece::Toc(_))));
                    if !toc_next && !empty {
                        let label = format!("sec-w{}", blocks.len());
                        labels.push(label.clone());
                        blocks.push(json!({"type": "heading", "attrs": {"level": 1, "label": label}, "content": inline}));
                    }
                    i += 1;
                    continue;
                }
                match kind {
                    Kind::Title if !title_done && !empty => {
                        title_done = true;
                        blocks.push(json!({"type": "title", "content": inline}));
                    }
                    Kind::Heading(level) if !empty => {
                        if in_part {
                            strip_part_number(&mut inline);
                        } else {
                            strip_heading_number(&mut inline, strip_numbers);
                        }
                        let label = bookmarks
                            .first()
                            .map(|b| label_for(b))
                            .unwrap_or_else(|| format!("sec-w{}", blocks.len()));
                        labels.push(label.clone());
                        blocks.push(json!({"type": "heading", "attrs": {"level": level.min(4), "label": label}, "content": inline}));
                    }
                    Kind::Quote if !empty => {
                        let p = json!({"type": "paragraph", "content": inline});
                        match blocks.last_mut() {
                            Some(b) if b["type"] == "blockquote" => {
                                b["content"].as_array_mut().unwrap().push(p)
                            }
                            _ => blocks.push(json!({"type": "blockquote", "content": [p]})),
                        }
                    }
                    _ if empty => {}
                    _ => {
                        if let Some((id, level, nest)) = &list
                            && let Some((bullet, style)) = numbering.style(id, *level)
                        {
                            let start = numbering.start(id, *level);
                            add_list_item(&mut blocks, id, *nest, bullet, &style, start, inline);
                            i += 1;
                            continue;
                        }
                        // A caption with no figure or table next to it, kept
                        // for a table that may follow.
                        let mut p = json!({"type": "paragraph", "content": inline});
                        // Alignment set on the paragraph itself in Word.
                        let text_align = match align.as_deref() {
                            Some("center") => Some("center"),
                            Some("right" | "end") => Some("right"),
                            _ => None,
                        };
                        if let (Some(a), Kind::Normal) = (text_align, kind) {
                            p["attrs"]["textAlign"] = json!(a);
                        }
                        // Indented by hand in Word (Tab in Scrift).
                        if indent && kind == Kind::Normal {
                            p["attrs"]["indent"] = json!(true);
                        }
                        if kind == Kind::Caption {
                            let mut inl = p["content"].as_array().cloned().unwrap_or_default();
                            let is_table = plain(&inl).to_lowercase().starts_with("tab");
                            if is_table
                                && matches!(pieces.get(i + 1), Some(Some(Piece::Table { .. })))
                            {
                                strip_caption_label(&mut inl);
                                p = json!({"type": "paragraph", "content": inl, "_caption": true, "_bookmarks": bookmarks});
                            }
                        } else if matches!(pieces.get(i + 1), Some(Some(Piece::Table { .. }))) {
                            let t = plain(&inline_of(&p)).to_lowercase();
                            if t.starts_with("table ") || t.starts_with("tabel ") {
                                let mut inl = inline_of(&p);
                                strip_caption_label(&mut inl);
                                p = json!({"type": "paragraph", "content": inl, "_caption": true, "_bookmarks": bookmarks});
                            }
                        }
                        if matches!(align.as_deref(), Some("center")) && kind == Kind::Normal {
                            p["attrs"] = json!({"textAlign": "center"});
                        }
                        blocks.push(p);
                    }
                }
            }
        }
        i += 1;
    }
    // Clean up helper fields and empty contents.
    for b in &mut blocks {
        if let Some(o) = b.as_object_mut() {
            o.remove("_caption");
            o.remove("_bookmarks");
            o.remove("_list");
        }
        strip_list_meta(b);
        strip_open(b);
    }
    // Cross-references to bookmarks that did not become targets fall back
    // to the text Word showed.
    let mut alias: HashMap<String, String> = HashMap::new();
    for b in &blocks {
        if let Some(a) = b
            .get("attrs")
            .and_then(|a| a.get("aliases"))
            .and_then(Value::as_array)
        {
            for x in a {
                if let (Some(x), Some(l)) = (x.as_str(), b["attrs"]["label"].as_str()) {
                    alias.insert(x.to_string(), l.to_string());
                }
            }
        }
    }
    for b in &mut blocks {
        if let Some(o) = b.get_mut("attrs").and_then(Value::as_object_mut) {
            o.remove("aliases");
        }
        fix_refs(b, &labels, &alias);
    }
    if blocks.is_empty() {
        blocks.push(json!({"type": "paragraph"}));
    }
    json!({"type": "doc", "content": blocks})
}

/// Removes the mark of a citation whose field did not end where it began.
fn strip_open(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.remove("_open");
    }
    if let Some(c) = v.get_mut("content").and_then(Value::as_array_mut) {
        c.iter_mut().for_each(strip_open);
    }
}

fn inline_of(p: &Value) -> Vec<Value> {
    p["content"].as_array().cloned().unwrap_or_default()
}

/// Adds a list item, nesting by level and starting a new list when the
/// style or the Word list changes.
fn add_list_item(
    blocks: &mut Vec<Value>,
    num_id: &str,
    level: u8,
    bullet: bool,
    style: &str,
    start: u64,
    inline: Vec<Value>,
) {
    let kind = if bullet { "bulletList" } else { "orderedList" };
    let attr = if bullet { "marker" } else { "numbering" };
    let item = json!({"type": "listItem", "content": [{"type": "paragraph", "content": inline}]});
    let new_list = || {
        let mut l = json!({"type": kind, "attrs": {}, "content": [], "_list": num_id});
        if !style.is_empty() {
            l["attrs"][attr] = json!(style);
        }
        l
    };
    // The list to add to: the last block, if it is a list of this Word list
    // (or any list, for an item one level deeper, as Word's "List Bullet 2"
    // uses a list of its own).
    let continues = blocks.last().is_some_and(|b| {
        b["_list"].as_str() == Some(num_id) || (level > 0 && b.get("_list").is_some())
    });
    if !continues {
        if level == 0 {
            let mut l = new_list();
            // The same Word list after other text goes on counting.
            let before = blocks
                .iter()
                .rev()
                .find(|b| b["_list"].as_str() == Some(num_id) && b["type"] == kind);
            let first = match before {
                Some(b) => {
                    b["attrs"]["start"].as_u64().unwrap_or(1)
                        + b["content"].as_array().map_or(0, Vec::len) as u64
                }
                None => start,
            };
            if !bullet && first != 1 {
                l["attrs"]["start"] = json!(first);
            }
            l["content"].as_array_mut().unwrap().push(item);
            blocks.push(l);
            return;
        }
        // A list that starts at a deeper level: start it at the top.
        let mut l = new_list();
        l["content"].as_array_mut().unwrap().push(item);
        blocks.push(l);
        return;
    }
    descend(blocks.last_mut().unwrap(), level, &new_list, item);
}

/// Goes `levels` lists deep along the last items, making sub-lists as
/// needed, and adds the item there.
fn descend(list: &mut Value, levels: u8, new_list: &dyn Fn() -> Value, item: Value) {
    let items = list["content"].as_array_mut().unwrap();
    if levels == 0 || items.is_empty() {
        items.push(item);
        return;
    }
    let parts = items.last_mut().unwrap()["content"].as_array_mut().unwrap();
    let has_sub = parts
        .last()
        .is_some_and(|p| p["type"] == "bulletList" || p["type"] == "orderedList");
    if !has_sub {
        parts.push(new_list());
    }
    descend(parts.last_mut().unwrap(), levels - 1, new_list, item);
}

fn strip_list_meta(v: &mut Value) {
    if let Some(o) = v.as_object_mut() {
        o.remove("_list");
        if o.get("attrs")
            .is_some_and(|a| a.as_object().is_some_and(|m| m.is_empty()))
        {
            o.remove("attrs");
        }
        if let Some(Value::Array(c)) = o.get_mut("content") {
            for x in c {
                strip_list_meta(x);
            }
        }
    }
}

fn fix_refs(v: &mut Value, labels: &[String], alias: &HashMap<String, String>) {
    if let Some(arr) = v.get_mut("content").and_then(Value::as_array_mut) {
        // Scrift writes "Section 2.1" and “Name” itself: drop the words
        // Word kept around its cross-reference.
        for i in 0..arr.len() {
            if arr[i]["type"] != "crossRef" {
                continue;
            }
            if i > 0
                && let Some(t) = arr[i - 1]["text"].as_str()
            {
                let mut t = t.to_string();
                // "Table " and then the number alone.
                let target = arr[i]["attrs"]["target"].as_str().unwrap_or("");
                let number_only = arr[i]["attrs"]["fallback"]
                    .as_str()
                    .is_some_and(|f| f.chars().any(|c| c.is_ascii_digit()) && !f.contains(' '))
                    && (labels.iter().any(|l| l == target) || alias.contains_key(target));
                let words = ["Figure ", "Table ", "Box ", "Figur ", "Tabel ", "Boks "];
                let words = words.iter().filter(|_| number_only).copied();
                for w in ["Section ", "section ", "Afsnit ", "afsnit ", "“", "\""]
                    .into_iter()
                    .chain(words)
                {
                    if let Some(stripped) = t.strip_suffix(w) {
                        t = stripped.to_string();
                        break;
                    }
                }
                arr[i - 1]["text"] = json!(t);
            }
            if let Some(t) = arr.get(i + 1).and_then(|n| n["text"].as_str())
                && let Some(rest) = t.strip_prefix('”').or_else(|| t.strip_prefix('"'))
            {
                let rest = rest.to_string();
                arr[i + 1]["text"] = json!(rest);
            }
        }
        for x in arr.iter_mut() {
            if x["type"] == "_refstart" {
                *x = json!({"type": "text", "text": ""});
            } else if x["type"] == "crossRef" {
                let target = x["attrs"]["target"].as_str().unwrap_or("").to_string();
                let target = alias.get(&target).cloned().unwrap_or(target);
                if labels.contains(&target) {
                    *x = json!({"type": "crossRef", "attrs": {"target": target}});
                } else {
                    let text = x["attrs"]["fallback"].as_str().unwrap_or("").to_string();
                    *x = if text.is_empty() {
                        json!({"type": "text", "text": "??"})
                    } else {
                        json!({"type": "text", "text": text})
                    };
                }
            } else {
                fix_refs(x, labels, alias);
            }
        }
        // Drop empty text nodes and merge nothing else.
        arr.retain(|x| x["type"] != "text" || x["text"].as_str().is_some_and(|t| !t.is_empty()));
    }
}

// ---- Word equations (OMML) to Typst math ----

/// Function names Typst sets upright by itself.
const MATH_FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "coth", "log", "ln", "lg", "exp", "lim", "liminf", "limsup", "max", "min", "sup", "inf", "det",
    "dim", "ker", "deg", "gcd", "mod", "arg", "Pr", "tr",
];

/// Converts one `m:oMath` (or part of one) to Typst math notation.
fn omml(e: &El) -> String {
    let parts: Vec<String> = e
        .els()
        .map(omml_el)
        .filter(|s| !s.trim().is_empty())
        .collect();
    parts.join(" ")
}

fn arg(e: &El, name: &str) -> String {
    e.child(name).map(omml).unwrap_or_default()
}

/// Wraps in parentheses that Typst removes (sub/superscripts, fractions).
fn group(s: &str) -> String {
    if s.chars().count() == 1 || s.chars().all(|c| c.is_ascii_digit()) {
        s.to_string()
    } else {
        format!("({s})")
    }
}

/// A base for attachments: a single item as is, else kept together.
fn base(s: &str) -> String {
    if !s.contains(' ') || s.starts_with("lr(") && s.ends_with(')') && !s[3..].contains("lr(") {
        s.to_string()
    } else {
        format!("attach({s})")
    }
}

fn delim(c: &str) -> String {
    match c {
        "{" => "\\{".into(),
        "}" => "\\}".into(),
        "" => String::new(),
        other => other.into(),
    }
}

fn omml_el(e: &El) -> String {
    match e.name.as_str() {
        "m:r" => {
            let plain = e
                .child("m:rPr")
                .is_some_and(|p| p.child("m:nor").is_some() || p.mval("m:sty") == Some("p"));
            let normal_text = e.child("m:rPr").is_some_and(|p| p.child("m:nor").is_some());
            let mut ts = vec![];
            e.find_all("m:t", &mut ts);
            let text: String = ts.iter().map(|t| t.text()).collect();
            if normal_text && text.trim().chars().count() > 1 {
                return format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""));
            }
            math_text(&text, plain)
        }
        "m:f" => {
            let num = arg(e, "m:num");
            let den = arg(e, "m:den");
            if e.child("m:fPr").and_then(|p| p.mval("m:type")) == Some("noBar") {
                format!("binom({num}, {den})")
            } else {
                format!("{}/{}", group(&num), group(&den))
            }
        }
        "m:sSup" => format!("{}^{}", base(&arg(e, "m:e")), group(&arg(e, "m:sup"))),
        "m:sSub" => format!("{}_{}", base(&arg(e, "m:e")), group(&arg(e, "m:sub"))),
        "m:sSubSup" => format!(
            "{}_{}^{}",
            base(&arg(e, "m:e")),
            group(&arg(e, "m:sub")),
            group(&arg(e, "m:sup"))
        ),
        "m:sPre" => format!(
            "attach({}, tl: {}, bl: {})",
            arg(e, "m:e"),
            group(&arg(e, "m:sup")),
            group(&arg(e, "m:sub"))
        ),
        "m:rad" => {
            let deg = arg(e, "m:deg");
            if deg.trim().is_empty() {
                format!("sqrt({})", arg(e, "m:e"))
            } else {
                format!("root({deg}, {})", arg(e, "m:e"))
            }
        }
        "m:nary" => {
            let chr = e
                .child("m:naryPr")
                .and_then(|p| p.mval("m:chr"))
                .unwrap_or("∫");
            let op = match chr {
                "∑" => "sum",
                "∏" => "product",
                "∐" => "product.co",
                "∬" => "integral.double",
                "∭" => "integral.triple",
                "∮" => "integral.cont",
                "⋃" => "union.big",
                "⋂" => "inter.big",
                _ => "integral",
            };
            let (sub, sup) = (arg(e, "m:sub"), arg(e, "m:sup"));
            let mut s = op.to_string();
            if !sub.trim().is_empty() {
                s.push_str(&format!("_{}", group(&sub)));
            }
            if !sup.trim().is_empty() {
                s.push_str(&format!("^{}", group(&sup)));
            }
            format!("{s} {}", arg(e, "m:e"))
        }
        "m:d" => {
            let p = e.child("m:dPr");
            let beg = p.and_then(|p| p.mval("m:begChr")).unwrap_or("(");
            let end = p.and_then(|p| p.mval("m:endChr")).unwrap_or(")");
            let sep = p.and_then(|p| p.mval("m:sepChr")).unwrap_or("|");
            let inner: Vec<String> = e.els().filter(|x| x.name == "m:e").map(omml).collect();
            let sep = if sep == "|" {
                " | ".to_string()
            } else {
                format!(" {} ", delim(sep))
            };
            format!("lr({}{}{})", delim(beg), inner.join(&sep), delim(end))
        }
        "m:func" => format!("{} {}", arg(e, "m:fName"), arg(e, "m:e")),
        "m:limLow" => format!("limits({})_{}", arg(e, "m:e"), group(&arg(e, "m:lim"))),
        "m:limUpp" => format!("limits({})^{}", arg(e, "m:e"), group(&arg(e, "m:lim"))),
        "m:acc" => {
            let chr = e
                .child("m:accPr")
                .and_then(|p| p.mval("m:chr"))
                .unwrap_or("\u{302}");
            let f = match chr {
                "\u{303}" | "~" => "tilde",
                "\u{304}" | "\u{305}" | "¯" => "macron",
                "\u{307}" => "dot",
                "\u{308}" => "dot.double",
                "\u{20d7}" | "→" => "arrow",
                "\u{301}" => "acute",
                "\u{300}" => "grave",
                "\u{30c}" => "caron",
                "\u{306}" => "breve",
                _ => "hat",
            };
            format!("{f}({})", arg(e, "m:e"))
        }
        "m:bar" => {
            let bottom = e.child("m:barPr").and_then(|p| p.mval("m:pos")) == Some("bot");
            format!(
                "{}({})",
                if bottom { "underline" } else { "overline" },
                arg(e, "m:e")
            )
        }
        "m:groupChr" => {
            let chr = e
                .child("m:groupChrPr")
                .and_then(|p| p.mval("m:chr"))
                .unwrap_or("⏟");
            format!(
                "{}({})",
                if chr == "⏞" {
                    "overbrace"
                } else {
                    "underbrace"
                },
                arg(e, "m:e")
            )
        }
        "m:eqArr" => e
            .els()
            .filter(|x| x.name == "m:e")
            .map(omml)
            .collect::<Vec<_>>()
            .join(" \\ "),
        "m:m" => {
            let rows: Vec<String> = e
                .els()
                .filter(|x| x.name == "m:mr")
                .map(|r| {
                    r.els()
                        .filter(|x| x.name == "m:e")
                        .map(omml)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            format!("mat({})", rows.join("; "))
        }
        "m:box" | "m:borderBox" | "m:phant" => arg(e, "m:e"),
        n if n.ends_with("Pr") => String::new(),
        "w:r" | "m:ctrlPr" => String::new(),
        _ => omml(e),
    }
}

/// Typst math for literal text from Word: letters apart (Typst reads
/// "ab" as one name), function names kept, special characters escaped.
fn math_text(text: &str, plain: bool) -> String {
    let mut out: Vec<String> = vec![];
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if MATH_FUNCTIONS.contains(&word.as_str()) {
                out.push(word);
            } else if plain && word.chars().count() > 1 {
                out.push(format!("upright(\"{word}\")"));
            } else {
                out.extend(word.chars().map(|c| c.to_string()));
            }
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit()
                    || (chars[i] == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())))
            {
                i += 1;
            }
            out.push(chars[start..i].iter().collect());
            continue;
        }
        i += 1;
        match c {
            ' ' | '\u{a0}' => {}
            '/' | '_' | '^' | '#' | '$' | '"' | '\\' | '&' | '@' | '*' | '~' | '{' | '}' | '`' => {
                out.push(format!("\\{c}"))
            }
            '−' => out.push("-".into()),
            c => out.push(c.to_string()),
        }
    }
    out.join(" ")
}

#[cfg(test)]
mod math_tests {
    use super::*;

    fn el(xml: &str) -> El {
        let root = parse_xml(format!("<m:oMath>{xml}</m:oMath>").as_bytes()).unwrap();
        root.child("m:oMath").unwrap().clone()
    }

    #[test]
    fn word_equations_become_typst_math() {
        let r = |t: &str| format!("<m:r><m:t>{t}</m:t></m:r>");
        assert_eq!(omml(&el(&r("ab=c"))), "a b = c");
        assert_eq!(
            omml(&el(&format!(
                "<m:f><m:num>{}</m:num><m:den>{}</m:den></m:f>",
                r("a+b"),
                r("2")
            ))),
            "(a + b)/2"
        );
        assert_eq!(
            omml(&el(&format!(
                "<m:sSup><m:e>{}</m:e><m:sup>{}</m:sup></m:sSup>",
                r("x"),
                r("2")
            ))),
            "x^2"
        );
        assert_eq!(
            omml(&el(&format!(
                "<m:nary><m:naryPr><m:chr m:val=\"∑\"/></m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{}</m:e></m:nary>",
                r("i=1"),
                r("n"),
                r("x")
            ))),
            "sum_(i = 1)^n x"
        );
        assert_eq!(
            omml(&el(&format!(
                "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{}</m:e></m:rad>",
                r("x")
            ))),
            "sqrt(x)"
        );
        assert_eq!(
            omml(&el(&format!("<m:d><m:e>{}</m:e></m:d>", r("x")))),
            "lr((x))"
        );
        assert_eq!(math_text("sin", true), "sin");
        assert_eq!(math_text("a/b_c", false), "a \\/ b \\_ c");
        assert_eq!(math_text("RR", true), "upright(\"RR\")");
    }
}
