//! The numbers of headings, figures, tables, equations and text boxes, also
//! after a "Supplement starts here" or "Appendices start here" mark:
//!
//! - in a supplement everything starts again with an S: Figure S1, Table
//!   S1, Section S1.1;
//! - in the appendices each Heading 1 is an appendix with a letter
//!   (Appendix A, B) and what is in it is numbered with it: Figure A1,
//!   Table B2, Section A.1.
//!
//! The PDF's numbers are Typst's own counters, told to count the same way
//! (`convert`). The Word copy uses these. The editor does the same in
//! `app/src/references.ts`; keep the three in step.

use std::collections::HashMap;

use serde_json::Value;

use crate::language;
use crate::layout::{Layout, letters};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Main,
    Supplement,
    Appendix,
}

impl Part {
    /// The part a `partStart` block begins.
    pub fn of(block: &Value) -> Option<Part> {
        if block["type"] != "partStart" {
            return None;
        }
        Some(match block["attrs"]["kind"].as_str() {
            Some("appendix") => Part::Appendix,
            _ => Part::Supplement,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Figure,
    Table,
    Equation,
    Box,
}

/// "Figure", "Tabel" and so on.
pub fn word(kind: Kind, lang: &str) -> &'static str {
    match (kind, lang == "da") {
        (Kind::Heading, false) => "Section",
        (Kind::Heading, true) => "Afsnit",
        (Kind::Figure, false) => "Figure",
        (Kind::Figure, true) => "Figur",
        (Kind::Table, false) => "Table",
        (Kind::Table, true) => "Tabel",
        (Kind::Equation, false) => "Equation",
        (Kind::Equation, true) => "Ligning",
        (Kind::Box, false) => "Box",
        (Kind::Box, true) => "Boks",
    }
}

pub fn appendix_word(lang: &str) -> &'static str {
    if lang == "da" { "Bilag" } else { "Appendix" }
}

/// The running numbers at some point in the document.
#[derive(Clone, Debug, Default)]
pub struct Numbers {
    pub part: Part,
    headings: [usize; 6],
    /// Figures, tables, equations, boxes.
    counts: [usize; 4],
}

impl Numbers {
    /// A supplement or the appendices start here: everything from 1 again.
    pub fn start(&mut self, part: Part) {
        *self = Numbers {
            part,
            ..Default::default()
        };
    }

    /// The next heading's number as it is printed ("2.1", "S1.", "Appendix
    /// A."), or empty when it has none.
    pub fn heading(&mut self, layout: &Layout, level: usize, lang: &str) -> String {
        let level = level.clamp(1, 6);
        self.headings[level - 1] += 1;
        self.headings[level..].fill(0);
        if self.part == Part::Appendix && level == 1 {
            self.counts = [0; 4];
            return format!("{} {}.", appendix_word(lang), self.letter());
        }
        if self.part == Part::Main {
            return layout.heading_number(&self.headings, level);
        }
        if layout.numbering == "none" || level > layout.numbered_depth as usize {
            return String::new();
        }
        let first = match self.part {
            Part::Appendix => self.letter(),
            _ => format!("S{}", self.headings[0].max(1)),
        };
        let mut s = first;
        for n in &self.headings[1..level] {
            s.push_str(&format!(".{}", n.max(&1)));
        }
        if layout.numbering.ends_with('.') {
            s.push('.');
        }
        s
    }

    fn letter(&self) -> String {
        letters(self.headings[0].max(1))
    }

    /// What comes before the number of a figure or table: "", "S" or the
    /// appendix's letter.
    pub fn prefix(&self) -> String {
        match self.part {
            Part::Main => String::new(),
            Part::Supplement => "S".into(),
            Part::Appendix => self.letter(),
        }
    }

    /// The next figure, table, equation or box: how many of its kind there
    /// are so far in this part (1: the first).
    pub fn next(&mut self, kind: Kind) -> usize {
        let i = match kind {
            Kind::Figure => 0,
            Kind::Table => 1,
            Kind::Equation => 2,
            _ => 3,
        };
        self.counts[i] += 1;
        self.counts[i]
    }
}

/// Something with a label that a cross-reference can point to.
#[derive(Clone, Debug)]
pub struct Target {
    pub kind: Kind,
    /// "2", "S1", "(3)", "1.2", "A" (an appendix); empty: a heading without
    /// a number.
    pub number: String,
    pub part: Part,
    /// A heading's level.
    pub level: usize,
    /// A heading's text.
    pub text: String,
    /// The language it is in.
    pub lang: String,
}

impl Target {
    /// How text in `lang` refers to it, before the number: "Figure".
    pub fn word(&self, lang: &str) -> &'static str {
        if self.kind == Kind::Heading && self.part == Part::Appendix {
            appendix_word(lang)
        } else {
            word(self.kind, lang)
        }
    }

    /// "Figure S1", "Appendix A", or a heading without a number by its text.
    pub fn name(&self, lang: &str) -> String {
        if self.number.is_empty() {
            format!("“{}”", self.text)
        } else {
            format!("{} {}", self.word(lang), self.number)
        }
    }
}

/// Everything in the document with a label, by label. `bibliography`: the
/// reference list is printed, so its title may take a heading number.
pub fn targets(
    doc: &Value,
    layout: &Layout,
    lang: &str,
    bibliography: bool,
) -> HashMap<String, Target> {
    let mut walk = Walk {
        layout,
        bibliography,
        numbers: Numbers::default(),
        out: HashMap::new(),
    };
    for block in children(doc) {
        if let Some(part) = Part::of(block) {
            walk.numbers.start(part);
        } else {
            walk.visit(block, lang);
        }
    }
    walk.out
}

struct Walk<'a> {
    layout: &'a Layout,
    bibliography: bool,
    numbers: Numbers,
    out: HashMap<String, Target>,
}

impl Walk<'_> {
    fn visit(&mut self, node: &Value, lang: &str) {
        let lang = language::of_block(node).unwrap_or(lang);
        let attrs = &node["attrs"];
        let kind = match node["type"].as_str().unwrap_or("") {
            "heading" => {
                let level = attrs["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
                let printed = self.numbers.heading(self.layout, level, lang);
                let number = printed
                    .trim_end_matches('.')
                    .rsplit(' ')
                    .next()
                    .unwrap_or("")
                    .to_string();
                self.add(node, Kind::Heading, number, level, lang);
                return;
            }
            "bibliography" => {
                if self.bibliography
                    && self.layout.references.numbered
                    && self.numbers.part == Part::Main
                {
                    self.numbers.heading(self.layout, 1, lang);
                }
                return;
            }
            "mathBlock"
                if attrs["numbered"].as_bool() != Some(false)
                    && attrs["valid"].as_bool() != Some(false)
                    && !attrs["math"].as_str().unwrap_or("").trim().is_empty() =>
            {
                Kind::Equation
            }
            "figure" => Kind::Figure,
            "textBox" if !attrs["caption"].as_str().unwrap_or("").trim().is_empty() => Kind::Box,
            "tableFigure" if has_caption(node) => Kind::Table,
            _ => {
                for c in children(node) {
                    self.visit(c, lang);
                }
                return;
            }
        };
        let n = self.numbers.next(kind);
        let number = format!("{}{n}", self.numbers.prefix());
        let number = if kind == Kind::Equation {
            format!("({number})")
        } else {
            number
        };
        self.add(node, kind, number, 0, lang);
        if kind == Kind::Box {
            for c in children(node) {
                self.visit(c, lang);
            }
        }
    }

    fn add(&mut self, node: &Value, kind: Kind, number: String, level: usize, lang: &str) {
        let Some(label) = node["attrs"]["label"].as_str().filter(|l| !l.is_empty()) else {
            return;
        };
        self.out.entry(label.to_string()).or_insert_with(|| Target {
            kind,
            number,
            part: self.numbers.part,
            level,
            text: if kind == Kind::Heading {
                text(node).trim().to_string()
            } else {
                String::new()
            },
            lang: lang.to_string(),
        });
    }
}

fn has_caption(node: &Value) -> bool {
    children(node)
        .iter()
        .any(|c| c["type"] == "tableCaption" && !text(c).trim().is_empty())
}

fn children(node: &Value) -> &[Value] {
    node["content"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn text(node: &Value) -> String {
    match node["text"].as_str() {
        Some(t) => t.to_string(),
        None => children(node).iter().map(text).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn heading(level: u8, label: &str) -> Value {
        json!({"type": "heading", "attrs": {"level": level, "label": label},
            "content": [{"type": "text", "text": label}]})
    }
    fn figure(label: &str) -> Value {
        json!({"type": "figure", "attrs": {"src": "assets/a.png", "label": label}})
    }
    fn names(blocks: Vec<Value>, layout: &Layout, lang: &str) -> impl Fn(&str) -> String + use<> {
        let t = targets(&json!({"content": blocks}), layout, "en", true);
        let lang = lang.to_string();
        move |l: &str| t[l].name(&lang)
    }

    #[test]
    fn a_supplement_starts_again_with_s() {
        let n = names(
            vec![
                heading(1, "h1"),
                figure("f1"),
                figure("f2"),
                json!({"type": "partStart", "attrs": {"kind": "supplement"}}),
                figure("s1"),
                heading(1, "sh"),
                heading(2, "sh2"),
                figure("s2"),
                json!({"type": "mathBlock", "attrs": {"math": "x", "label": "e"}}),
            ],
            &Layout::default(),
            "en",
        );
        assert_eq!(n("f2"), "Figure 2");
        assert_eq!(n("s1"), "Figure S1");
        assert_eq!(n("s2"), "Figure S2");
        assert_eq!(n("sh"), "Section S1");
        assert_eq!(n("sh2"), "Section S1.1");
        assert_eq!(n("e"), "Equation (S1)");
    }

    #[test]
    fn appendices_have_letters() {
        let blocks = vec![
            heading(1, "h1"),
            json!({"type": "partStart", "attrs": {"kind": "appendix"}}),
            heading(1, "a"),
            figure("a1"),
            heading(2, "a.1"),
            heading(1, "b"),
            figure("b1"),
            figure("b2"),
        ];
        let n = names(blocks.clone(), &Layout::default(), "en");
        assert_eq!(n("a"), "Appendix A");
        assert_eq!(n("a.1"), "Appendix A.1");
        assert_eq!(n("a1"), "Figure A1");
        assert_eq!(n("b1"), "Figure B1");
        assert_eq!(n("b2"), "Figure B2");
        // Appendices keep their letter when headings have no numbers.
        let bare = Layout {
            numbering: "none".into(),
            ..Layout::default()
        };
        let n = names(blocks, &bare, "da");
        assert_eq!(n("h1"), "“h1”");
        assert_eq!(n("b"), "Bilag B");
        assert_eq!(n("a.1"), "“a.1”");
    }
}
