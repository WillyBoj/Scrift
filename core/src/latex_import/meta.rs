//! The preamble's definitions, and the title with its authors, places and
//! date in the ways the common templates write them.

use serde_json::{Value, json};

use super::text::Cur;
use super::words::{SUPERSCRIPTS, split_top, superscript};
use super::{Importer, Theorem, look};
use crate::layout::Layout;

/// Commands whose meaning is Scrift's to give, whatever a template defines
/// them as.
const RESERVED: &[&str] = &[
    "title",
    "author",
    "date",
    "maketitle",
    "part",
    "chapter",
    "section",
    "subsection",
    "subsubsection",
    "paragraph",
    "subparagraph",
    "label",
    "ref",
    "autoref",
    "cref",
    "Cref",
    "eqref",
    "cite",
    "citep",
    "citet",
    "caption",
    "item",
    "footnote",
    "includegraphics",
    "begin",
    "end",
    "abstract",
    "keywords",
    "bibliography",
    "tableofcontents",
    "url",
    "href",
    "emph",
    "textbf",
    "textit",
    "affiliation",
    "address",
    "institute",
    "email",
    "thanks",
    "appendix",
    "frac",
    "left",
    "right",
];

/// The value of an option.
fn get(opts: &[(String, String)], names: &[&str]) -> Option<String> {
    opts.iter()
        .find(|(k, _)| names.contains(&k.as_str()))
        .map(|(_, v)| v.clone())
}

pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

impl Importer<'_, '_> {
    /// Reads definitions and the title's parts. `style`: a package file, of
    /// which only the definitions count.
    pub(super) fn preamble(&mut self, text: &str, style: bool) {
        let mut cur = Cur::new(text);
        while let Some(c) = cur.peek() {
            if c != '\\' {
                cur.bump();
                continue;
            }
            let name = cur.command();
            if !self.define(&name, &mut cur) && !style {
                self.metadata(&name, &mut cur);
            }
        }
    }

    /// Definitions: commands, theorems, acronyms, colours, picture folders.
    pub(super) fn define(&mut self, name: &str, cur: &mut Cur) -> bool {
        if self.macros.define(name, cur) {
            for r in RESERVED {
                self.macros.commands.remove(*r);
            }
            return true;
        }
        match name {
            "newtheorem" | "newtheorem*" | "spnewtheorem" | "spnewtheorem*" => {
                let env = cur.arg();
                let shared = cur.opt();
                let title = cur.arg();
                let within = cur.opt().is_some();
                if name.starts_with("sp") {
                    // Springer's takes two fonts as well.
                    cur.group();
                    cur.group();
                }
                let title = self.plain(&title);
                self.theorems.insert(
                    env.clone(),
                    Theorem {
                        title,
                        counter: shared.unwrap_or(env),
                        numbered: !name.ends_with('*'),
                        within,
                    },
                );
            }
            "declaretheorem" => {
                let opts = look::options(&cur.opt().unwrap_or_default());
                let env = cur.arg();
                self.theorems.insert(
                    env.clone(),
                    Theorem {
                        title: get(&opts, &["name", "title"]).unwrap_or_else(|| capital(&env)),
                        counter: get(&opts, &["sibling", "numberlike", "sharenumber"])
                            .unwrap_or(env),
                        numbered: get(&opts, &["numbered"]).as_deref() != Some("no"),
                        within: get(&opts, &["parent", "within", "numberwithin"]).is_some(),
                    },
                );
            }
            "newacronym" | "acro" | "acrodef" => {
                let options = cur.opt();
                let key = cur.arg();
                let short = if name == "newacronym" {
                    cur.arg()
                } else {
                    cur.opt().or(options).unwrap_or_else(|| key.clone())
                };
                let long = cur.arg();
                let pair = (self.plain(&short), self.plain(&long));
                self.acronyms.insert(key, pair);
            }
            "DeclareAcronym" | "newglossaryentry" => {
                let key = cur.arg();
                let opts = look::options(&cur.arg());
                let short = get(&opts, &["short", "name"]).unwrap_or_else(|| key.clone());
                let long = get(&opts, &["long"]).unwrap_or_default();
                let pair = (self.plain(&short), self.plain(&long));
                self.acronyms.insert(key, pair);
            }
            "newcolumntype" => {
                let letter = cur.arg();
                cur.opt();
                cur.opt();
                let how = cur.arg();
                if let Some(c) = letter.trim().chars().next() {
                    self.column_types.insert(c, how);
                }
            }
            "graphicspath" => {
                let mut paths = Cur::new(&cur.arg());
                while let Some(p) = paths.group() {
                    self.graphics_paths.push(p.trim().to_string());
                }
            }
            "definecolor" => {
                cur.opt();
                let (n, m, v) = (cur.arg(), cur.arg(), cur.arg());
                if let Some(c) = look::define_color(&m, &v) {
                    self.colors.insert(n.trim().to_string(), c);
                }
            }
            "setcounter" => {
                let what = cur.arg();
                if let Ok(n) = cur.arg().trim().parse::<i32>()
                    && what.trim() == "tocdepth"
                {
                    let n = n + i32::from(self.chapters);
                    self.toc_depth = Some(n.clamp(1, 4) as u8);
                }
            }
            _ => return false,
        }
        true
    }

    /// The title's parts: `\title`, `\author`, `\affiliation`, `\date`, ….
    pub(super) fn metadata(&mut self, name: &str, cur: &mut Cur) -> bool {
        match name {
            "title" | "Title" | "icmltitle" => {
                cur.opt();
                let t = cur.arg();
                // A line in another size is a subtitle or a note.
                let mut lines = split_top(&t, &["\\\\"]);
                lines.retain(|l| {
                    let l = l.trim_start_matches(['{', ' ', '\n']);
                    let note = ["\\footnotesize", "\\thanks", "\\scriptsize"];
                    if note.iter().any(|n| l.starts_with(n)) {
                        let l = self.without_notes(l);
                        self.title_note(&l);
                        return false;
                    }
                    let sub = ["\\small", "\\normalsize", "\\large", "\\Large"];
                    if sub.iter().any(|n| l.starts_with(n)) && t.contains("\\\\") {
                        self.meta.subtitle = self.plain(l.trim_end_matches('}'));
                        return false;
                    }
                    true
                });
                self.meta.title = self.without_notes(&lines.join(" "));
            }
            "subtitle" => {
                let t = cur.arg();
                self.meta.subtitle = self.plain(&t);
            }
            "author" | "author*" | "Author" | "icmlauthor" => {
                let mark = cur.opt();
                let t = cur.arg();
                self.authors(&t, mark.as_deref());
                if name == "icmlauthor" {
                    cur.group();
                }
            }
            "affil" | "affil*" | "affiliation" | "affiliation*" | "address" | "institute"
            | "institution" | "icmladdress" | "altaffiliation" | "university" | "department"
            | "faculty" => {
                let mark = cur.opt();
                let t = commas(&cur.arg());
                self.places(&t, mark.as_deref(), name == "institute");
            }
            "date" | "Date" => {
                let t = cur.arg();
                self.meta.date = self.plain(&t);
            }
            "keywords" | "keyword" | "Keywords" | "kwd" => {
                let t = cur.arg();
                self.keywords(&t);
            }
            "supervisor" | "advisor" | "supervisors" => {
                let t = cur.arg();
                self.meta.supervisor = self.plain(&t);
            }
            "email"
            | "ead"
            | "corres"
            | "corresp"
            | "correspondingauthor"
            | "cortext"
            | "fntext"
            | "tnotetext"
            | "firstnote"
            | "secondnote"
            | "equalcont" => {
                cur.opt();
                let t = cur.arg();
                self.title_note(&t);
            }
            "orcid" | "orcidID" | "ORCID" | "orcidlink" => {
                cur.opt();
                cur.arg();
            }
            _ => return false,
        }
        true
    }

    fn title_note(&mut self, raw: &str) {
        let t = self.plain(raw);
        if !t.is_empty() && !self.meta.notes.contains(&t) {
            self.meta.notes.push(t);
        }
    }

    /// Plain text without the notes in it, which go under the title.
    fn without_notes(&mut self, raw: &str) -> String {
        let mut out = String::new();
        let mut cur = Cur::new(raw);
        while let Some(c) = cur.peek() {
            if c != '\\' {
                out.push(c);
                cur.bump();
                continue;
            }
            let n = cur.command();
            match n.as_str() {
                "thanks" | "footnote" | "email" | "authornote" => {
                    let t = cur.arg();
                    self.title_note(&t);
                }
                "corref" | "fnref" | "tnoteref" | "orcidlink" | "orcidicon" | "orcidID"
                | "orcid" | "corrauth" | "vspace" | "vspace*" | "hspace" => {
                    cur.group();
                }
                "inst" | "IEEEauthorrefmark" | "authorrefmark" | "affmark" => {
                    let m = cur.opt().unwrap_or_else(|| cur.arg());
                    out.push_str(&format!("\\textsuperscript{{{m}}}"));
                }
                n => {
                    out.push('\\');
                    out.push_str(n);
                    if n.ends_with(|c: char| c.is_ascii_alphabetic()) {
                        out.push(' ');
                    }
                }
            }
        }
        self.plain(&out)
    }

    pub(super) fn keywords(&mut self, raw: &str) {
        // Elsevier writes `a \sep b`, Springer `a \and b`.
        let t = split_top(raw, &["\\sep", "\\and"])
            .iter()
            .map(|t| self.plain(t))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let t = t.trim_end_matches('.');
        if !t.is_empty() {
            self.meta.keywords = t.to_string();
        }
    }

    fn place(&mut self, place: String) {
        if place.chars().any(char::is_alphabetic) && !self.meta.places.contains(&place) {
            self.meta.places.push(place);
        }
    }

    fn places(&mut self, raw: &str, mark: Option<&str>, springer: bool) {
        let parts = split_top(raw, &["\\and"]);
        for (i, part) in parts.iter().enumerate() {
            let lines: Vec<String> = split_top(part, &["\\\\"])
                .iter()
                .map(|l| self.without_notes(l))
                .filter(|l| !l.is_empty())
                .collect();
            let place = lines.join(", ");
            let place = match mark.filter(|m| m.len() < 8 && !m.contains('=')) {
                Some(m) => format!("{}{place}", superscript(m)),
                // Springer numbers its places by itself.
                None if springer && parts.len() > 1 => {
                    format!("{}{place}", superscript(&(i + 1).to_string()))
                }
                None => place,
            };
            self.place(place);
        }
    }

    /// Reads an `\author`: names, and the lines under them as places.
    fn authors(&mut self, raw: &str, mark: Option<&str>) {
        if raw.contains("\\IEEEauthorblock") {
            let mut cur = Cur::new(raw);
            while let Some(c) = cur.peek() {
                if c != '\\' {
                    cur.bump();
                    continue;
                }
                match cur.command().as_str() {
                    "IEEEauthorblockN" => {
                        let t = self.without_notes(&cur.arg());
                        self.names(&t);
                    }
                    "IEEEauthorblockA" => {
                        let t = cur.arg();
                        self.places(&t, None, false);
                    }
                    "thanks" => {
                        let t = cur.arg();
                        self.title_note(&t);
                    }
                    _ => {}
                }
            }
            return;
        }
        for person in split_top(raw, &["\\and", "\\And", "\\AND"]) {
            for (i, line) in split_top(&person, &["\\\\"]).iter().enumerate() {
                let mut t = self.without_notes(line);
                if i > 0 {
                    self.place(t);
                    continue;
                }
                if let Some(m) = mark.filter(|m| m.len() < 12 && !m.contains('=')) {
                    t.push_str(&superscript(m));
                }
                self.names(&t);
            }
        }
    }

    /// "A. One, B. Two and C. Three" on one line.
    fn names(&mut self, line: &str) {
        let line = line
            .replace(", and ", ", ")
            .replace(" and ", ", ")
            .replace(" & ", ", ")
            .replace(" og ", ", ");
        for n in line.split(", ") {
            let n = n.trim().trim_matches(',').trim();
            if n.is_empty() {
                continue;
            }
            // A mark on its own ("¹,²") or a title goes with the name before.
            let raised = |c: char| SUPERSCRIPTS.contains(c);
            let only_mark = n
                .chars()
                .filter(|c| c.is_alphabetic() && !raised(*c))
                .count()
                < 2;
            let title = matches!(
                n.trim_end_matches('.'),
                "Jr" | "Sr"
                    | "PhD"
                    | "MD"
                    | "MSc"
                    | "Member"
                    | "IEEE"
                    | "Student Member"
                    | "Senior Member"
                    | "Fellow"
            );
            match self.meta.authors.last_mut() {
                Some(last) if only_mark || title => {
                    last.push_str(if title { ", " } else { "," });
                    last.push_str(n);
                }
                _ => self.meta.authors.push(n.to_string()),
            }
        }
    }

    /// Title, authors, places and date as Scrift's front page.
    pub(super) fn front(&mut self, blocks: &mut Vec<Value>, layout: &mut Layout, title_page: bool) {
        let m = std::mem::take(&mut self.meta);
        let raised = |c: char| !c.is_alphabetic() || SUPERSCRIPTS.contains(c);
        layout.info.title = m.title.clone();
        layout.info.authors = m
            .authors
            .iter()
            .map(|a| a.trim_end_matches(raised).to_string())
            .filter(|a| !a.is_empty())
            .collect();
        layout.info.keywords = m
            .keywords
            .split([',', ';'])
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())
            .collect();
        if m.title.is_empty() || (self.own_title_page && !self.made_title) {
            return;
        }
        let page = title_page || self.chapters;
        let fields = json!({
            "title": m.title,
            "subtitle": m.subtitle,
            "authors": m.authors.join(if page { "\n" } else { ", " }),
            "institution": m.places.join("\n"),
            "supervisor": m.supervisor,
            "date": m.date,
            "note": m.notes.join("\n"),
        });
        // The front page has a page of its own already.
        if page && blocks.first().is_some_and(|b| b["type"] == "pageBreak") {
            blocks.remove(0);
        }
        let template = if page { "plain" } else { "article" };
        blocks.insert(
            0,
            json!({"type": "frontPage", "attrs": {
                "template": template, "fields": fields.to_string()}}),
        );
    }
}

/// Commas between the parts of an address: `\institution{A}\city{B}`, or
/// elsarticle's `organization={A}, city={B}`.
fn commas(s: &str) -> String {
    if s.contains("organization=") {
        return look::options(s)
            .into_iter()
            .map(|(_, v)| v)
            .filter(|v| !v.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    const PARTS: &[&str] = &[
        "\\city",
        "\\country",
        "\\state",
        "\\postcode",
        "\\department",
        "\\institution",
        "\\streetaddress",
        "\\orgaddress",
        "\\orgname",
    ];
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('}') {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let next = rest.trim_start();
        if PARTS.iter().any(|w| next.starts_with(w)) {
            out.push_str(", ");
            rest = next;
        }
    }
    out.push_str(rest);
    out
}
