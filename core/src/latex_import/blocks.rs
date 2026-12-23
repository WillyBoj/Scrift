//! Environments: lists, quotes, theorems, the abstract, program code, and
//! what only TeX can make, which is kept as LaTeX.

use serde_json::{Value, json};

use super::project::VERBATIM;
use super::text::Cur;
use super::words::*;
use super::{Importer, Marks, Out, Target, Theorem};

const EQUATIONS: &[&str] = &[
    "equation",
    "align",
    "gather",
    "multline",
    "eqnarray",
    "flalign",
    "alignat",
    "xalignat",
    "displaymath",
    "math",
    "dmath",
    "dgroup",
    "IEEEeqnarray",
];

/// Drawings and the like that only TeX can make: environment, what it is.
pub fn code_kind(env: &str) -> Option<&'static str> {
    Some(match env.trim_end_matches('*') {
        "tikzpicture" | "tikzcd" | "pgfpicture" | "circuitikz" | "forest" | "axis" | "picture"
        | "pspicture" | "asy" | "feynman" | "dependency" | "ganttchart" => "drawing",
        "algorithm" | "algorithmic" | "algorithm2e" | "procedure" | "function" | "pseudocode" => {
            "algorithm"
        }
        "prooftree" => "proof tree",
        _ => return None,
    })
}

impl Importer<'_, '_> {
    pub(super) fn environment(&mut self, env: &str, cur: &mut Cur, out: &mut Out, marks: &Marks) {
        let bare = env.trim_end_matches('*');
        // The author's own environments, unless they only restyle one that
        // Scrift has.
        let own = !EQUATIONS.contains(&bare)
            && !matches!(
                bare,
                "figure" | "table" | "abstract" | "itemize" | "enumerate" | "document"
            );
        if own
            && self.budget > 0
            && let Some((begin, end)) = self.macros.environments.get(env).cloned()
        {
            self.budget -= 1;
            let start = begin.expand(cur);
            let raw = cur.environment(env, &self.macros);
            cur.push(&format!("{start}{raw}{end}"));
            return;
        }
        if VERBATIM.contains(&env) {
            let raw = cur.until(&format!("\\end{{{env}}}"));
            return self.verbatim(env, &raw, out);
        }
        if env == "comment" {
            cur.until("\\end{comment}");
            return;
        }
        let raw = cur.environment(env, &self.macros);
        let mut inner = Cur::new(&raw);
        if EQUATIONS.contains(&bare) {
            if matches!(bare, "alignat" | "xalignat" | "IEEEeqnarray") {
                inner.opt();
                inner.group();
            }
            return self.equation(&rest(&mut inner), env, out);
        }
        if let Some(kind) = code_kind(env) {
            return self.code_environment(kind, env, &raw, out);
        }
        match bare {
            "itemize" | "enumerate" | "description" | "compactitem" | "compactenum"
            | "compactdesc" | "inparaenum" | "inparaitem" | "asparaenum" | "asparaitem"
            | "tasks" | "highlights" | "labeling" | "acronym" => {
                self.list(bare, &raw, out, marks);
            }
            "quote" | "quotation" | "verse" | "displayquote" => {
                let mut o = Out::default();
                inner.opt();
                self.flow(&mut inner, &mut o, marks);
                let blocks = o.finish();
                if !blocks.is_empty() {
                    out.block(json!({"type": "blockquote", "content": blocks}));
                }
            }
            "center" => self.aligned(&raw, Some("center"), out, marks),
            "flushright" => self.aligned(&raw, Some("right"), out, marks),
            "flushleft" => self.aligned(&raw, None, out, marks),
            "abstract" | "onecolabstract" => {
                inner.opt();
                self.abstract_text(&rest(&mut inner), out);
            }
            "keywords" | "IEEEkeywords" | "keyword" | "Keywords" => {
                self.keywords(&raw);
                let t = self.meta.keywords.clone();
                if !t.is_empty() {
                    out.block(json!({"type": "_keywords", "text": t}));
                }
            }
            "titlepage" => {
                self.own_title_page = true;
                let before = std::mem::replace(&mut self.in_title_page, true);
                self.aligned(&raw, Some("center"), out, marks);
                self.in_title_page = before;
                out.blocks.push(json!({"type": "pageBreak"}));
            }
            "figure" | "wrapfigure" | "SCfigure" | "sidewaysfigure" | "marginfigure"
            | "teaserfigure" => {
                let place = inner.opt().unwrap_or_default();
                if bare == "wrapfigure" {
                    inner.group();
                    inner.opt();
                    inner.group();
                }
                let wide = env.ends_with('*') || bare == "teaserfigure";
                self.figure(&rest(&mut inner), &place, wide, out);
            }
            "table" | "wraptable" | "sidewaystable" | "margintable" | "longtable" | "tabular"
            | "tabularx" | "tabulary" | "tabu" | "tblr" | "longtabu" | "xltabular"
            | "supertabular" | "xtabular" | "NiceTabular" | "threeparttable" => {
                self.table(env, &raw, out);
            }
            "thebibliography" => {
                out.end_paragraph();
                if !out.blocks.iter().any(|b| b["type"] == "bibliography") {
                    out.blocks.push(json!({"type": "bibliography"}));
                }
            }
            "frame" => {
                while inner.delimited('<', '>').is_some() || inner.opt().is_some() {}
                if let Some(t) = inner.group().filter(|t| !t.trim().is_empty()) {
                    self.new_heading("frametitle", &t, out);
                }
                self.flow(&mut inner, out, marks);
                out.end_paragraph();
            }
            "proof" => self.proof(&mut inner, out, marks),
            "CCSXML" => {}
            // Boxes and settings around ordinary text.
            "minipage" | "adjustbox" | "multicols" | "adjustwidth" | "spacing" | "landscape"
            | "changemargin" | "mdframed" | "tcolorbox" | "framed" | "shaded" | "columns"
            | "column" | "otherlanguage" | "block" | "exampleblock" | "alertblock" | "strip"
            | "small" | "footnotesize" | "scriptsize" | "normalsize" | "large" | "singlespace"
            | "onehalfspace" | "doublespace" | "singlespacing" | "frontmatter" | "subequations"
            | "document" | "appendices" | "appendix" | "subappendices" | "refsection"
            | "sloppypar" | "samepage" | "linenumbers" | "raggedright" | "centering" | "CJK"
            | "widetext" | "acknowledgments" | "acknowledgements" | "acknowledgement"
            | "acknowledgment" | "ack" | "acks" | "fullwidth" | "dedication" | "preface" => {
                while inner.opt().is_some() {}
                match bare {
                    "minipage" | "multicols" | "adjustbox" | "spacing" | "column"
                    | "otherlanguage" => {
                        inner.group();
                        while inner.opt().is_some() {}
                    }
                    "adjustwidth" | "changemargin" | "CJK" => {
                        inner.group();
                        inner.group();
                    }
                    "block" | "exampleblock" | "alertblock" => {
                        let t = inner.group().unwrap_or_default();
                        out.end_paragraph();
                        out.inline = self.inline_with(&t, &Marks::bold());
                    }
                    "appendices" | "appendix" => {
                        self.command("appendix", &mut Cur::new(""), out, &mut Marks::default())
                    }
                    // Appendices to one chapter; the chapters go on after them.
                    "subappendices" => self.report.appendix = true,
                    _ if bare.starts_with("ack") => {
                        self.new_heading("section*", "Acknowledgments", out)
                    }
                    _ => {}
                }
                out.end_paragraph();
                let align = out.align;
                self.flow(&mut inner, out, marks);
                out.end_paragraph();
                out.align = align;
            }
            _ => {
                if self.theorem(env, &mut inner, out, marks) {
                    return;
                }
                // Not known: its text is kept, as ordinary text.
                self.report.environments.insert(env.to_string());
                while inner.opt().is_some() {}
                out.end_paragraph();
                self.flow(&mut inner, out, marks);
                out.end_paragraph();
            }
        }
    }

    /// Theorem, Lemma, Definition, …: numbered text.
    fn theorem(&mut self, env: &str, inner: &mut Cur, out: &mut Out, marks: &Marks) -> bool {
        if !self.theorems.contains_key(env) {
            // The names most classes come with.
            let title = match env.trim_end_matches('*').to_lowercase().as_str() {
                "theorem" | "thm" => "Theorem",
                "lemma" | "lem" => "Lemma",
                "definition" | "defn" => "Definition",
                "corollary" | "cor" => "Corollary",
                "proposition" | "prop" => "Proposition",
                "remark" | "rem" => "Remark",
                "example" => "Example",
                "conjecture" => "Conjecture",
                "assumption" => "Assumption",
                "claim" => "Claim",
                "exercise" => "Exercise",
                "problem" => "Problem",
                _ => return false,
            };
            self.theorems.insert(
                env.to_string(),
                Theorem {
                    title: title.into(),
                    counter: env.into(),
                    numbered: !env.ends_with('*'),
                    within: false,
                },
            );
        }
        let t = &self.theorems[env];
        // A shared counter may itself be numbered within sections.
        let within = t.within || self.theorems.get(&t.counter).is_some_and(|c| c.within);
        let title = t.title.clone();
        let number = if t.numbered {
            let n = self.counters.entry(t.counter.clone()).or_default();
            *n += 1;
            if within {
                format!("{}.{n}", self.section)
            } else {
                n.to_string()
            }
        } else {
            String::new()
        };
        let name = inner.opt().map(|n| self.plain(&n));
        let raw = rest(inner);
        // Only its own label: an equation inside keeps its.
        let head_end = raw.find("\\begin").unwrap_or(raw.len());
        let (head, labels) = take_labels(&raw[..head_end]);
        for l in labels {
            self.labels.insert(l, Target::Text(number.clone()));
        }
        let raw = format!("{head}{}", &raw[head_end..]);
        let mut start = format!("{title} {number}").trim().to_string();
        if let Some(n) = name.filter(|n| !n.is_empty()) {
            start.push_str(&format!(" ({n})"));
        }
        out.end_paragraph();
        out.text(&format!("{start}."), &Marks::bold());
        out.text(" ", &Marks::default());
        // Definitions, remarks and examples are set upright.
        let upright = [
            "definition",
            "remark",
            "example",
            "exercise",
            "problem",
            "assumption",
        ]
        .iter()
        .any(|w| title.to_lowercase().contains(w));
        let m = Marks {
            italic: marks.italic || !upright,
            ..marks.clone()
        };
        self.flow(&mut Cur::new(raw.trim_start()), out, &m);
        out.end_paragraph();
        true
    }

    fn proof(&mut self, inner: &mut Cur, out: &mut Out, marks: &Marks) {
        let title = match inner.opt() {
            Some(t) => self.plain(&t),
            None => "Proof".into(),
        };
        out.end_paragraph();
        let italic = Marks {
            italic: true,
            ..Default::default()
        };
        out.text(&format!("{}.", title.trim_end_matches('.')), &italic);
        out.text(" ", &Marks::default());
        inner.skip_all_space();
        self.flow(inner, out, marks);
        // The end sign goes on the last line of text.
        trim_end_space(out);
        if out.inline.is_empty()
            && let Some(last) = out.blocks.pop_if(|b| b["type"] == "paragraph")
        {
            out.inline = last["content"].as_array().cloned().unwrap_or_default();
        }
        out.text(" ∎", &Marks::default());
        out.end_paragraph();
    }

    pub(super) fn abstract_text(&mut self, raw: &str, out: &mut Out) {
        let mut o = Out::default();
        self.flow(&mut Cur::new(raw), &mut o, &Marks::default());
        // Keywords inside the abstract come after it.
        let (keywords, mut blocks): (Vec<Value>, Vec<Value>) = o
            .finish()
            .into_iter()
            .partition(|b| b["type"] == "_keywords");
        out.end_paragraph();
        if !blocks.is_empty() {
            let bold = json!([{"type": "bold"}]);
            let word = |t: &str| json!({"type": "text", "text": t, "marks": bold});
            if self.columns > 1 {
                // Narrow columns: the word starts the text, as journals do.
                match blocks[0]["content"].as_array_mut() {
                    Some(c) if blocks_start_with_text(c) => c.insert(0, word("Abstract. ")),
                    _ => blocks.insert(
                        0,
                        json!({"type": "paragraph", "content": [word("Abstract")]}),
                    ),
                }
                out.blocks.extend(blocks);
            } else {
                out.blocks.push(json!({"type": "paragraph",
                    "attrs": {"textAlign": "center"}, "content": [word("Abstract")]}));
                if blocks.iter().all(|b| b["type"] == "paragraph") {
                    out.blocks
                        .push(json!({"type": "blockquote", "content": blocks}));
                } else {
                    out.blocks.extend(blocks);
                }
            }
        }
        out.blocks.extend(keywords);
    }

    /// Program code and other text taken letter by letter.
    fn verbatim(&mut self, env: &str, raw: &str, out: &mut Out) {
        if env.starts_with("filecontents") {
            return;
        }
        // `[language=R]` and minted's `{python}` stand on the first line.
        let first = raw.find('\n').unwrap_or(raw.len());
        let options = env == "minted" || raw[..first].trim_start().starts_with('[');
        let raw = if options { &raw[first..] } else { raw };
        let lines: Vec<String> = raw
            .trim_matches('\n')
            .lines()
            .map(|l| l.trim_end().replace('\t', "    "))
            .collect();
        let spaces = |l: &String| l.len() - l.trim_start_matches(' ').len();
        let Some(indent) = lines.iter().filter(|l| !l.is_empty()).map(spaces).min() else {
            return;
        };
        let mut content = vec![];
        for (i, l) in lines.iter().enumerate() {
            if i > 0 {
                content.push(json!({"type": "hardBreak"}));
            }
            if let Some(t) = l.get(indent..).filter(|t| !t.is_empty()) {
                content.push(json!({"type": "text", "text": t, "marks": [{"type": "code"}]}));
            }
        }
        out.block(json!({"type": "paragraph",
            "attrs": {"textAlign": "left"}, "content": content}));
    }

    /// LaTeX that stays as it is, in a box that is not printed.
    pub(super) fn code(&mut self, kind: &'static str, raw: &str, out: &mut Out) {
        *self.report.code.entry(kind).or_default() += 1;
        out.block(json!({"type": "latexCode", "attrs": {"kind": kind},
            "content": [{"type": "text", "text": raw.trim()}]}));
    }

    pub(super) fn code_environment(
        &mut self,
        kind: &'static str,
        env: &str,
        raw: &str,
        out: &mut Out,
    ) {
        if kind == "algorithm" {
            // Scrift doesn't number algorithms; references get the number.
            let n = self.counters.entry("algorithm".into()).or_default();
            *n += 1;
            let n = n.to_string();
            for l in take_labels(raw).1 {
                self.labels.insert(l, Target::Text(n.clone()));
            }
        }
        self.code(kind, &format!("\\begin{{{env}}}{raw}\\end{{{env}}}"), out);
    }

    fn list(&mut self, kind: &str, raw: &str, out: &mut Out, marks: &Marks) {
        let mut cur = Cur::new(raw);
        let opts = cur.opt().unwrap_or_default();
        if kind == "labeling" {
            cur.group();
        }
        let ordered = kind.contains("enum");
        // How deep in lists of this kind: LaTeX numbers 1. (a) i. A.
        let counter = if ordered { "_enumerate" } else { "_itemize" };
        let level = self.counters.entry(counter.into()).or_default();
        *level += 1;
        let level = *level;
        let mut items = vec![];
        for (n, item) in split_top(&rest(&mut cur), &["\\item", "\\task"])
            .iter()
            .skip(1)
            .enumerate()
        {
            let mut cur = Cur::new(item);
            let term = cur.opt().filter(|t| !t.trim().is_empty());
            let body = rest(&mut cur);
            // The item's own label: not one in a list or equation inside it.
            let own = body.find("\\begin").unwrap_or(body.len());
            let (first, labels) = take_labels(&body[..own]);
            for l in labels {
                self.labels.insert(l, Target::Text((n + 1).to_string()));
            }
            let mut o = Out::default();
            if let Some(t) = term {
                let m = Marks {
                    bold: marks.bold || kind != "itemize",
                    ..marks.clone()
                };
                o.inline = self.inline_with(&t, &m);
                o.text(" ", &Marks::default());
            }
            let body = format!("{}{}", first.trim_start(), &body[own..]);
            self.flow(&mut Cur::new(&body), &mut o, marks);
            let mut blocks = o.finish();
            // An item starts with a paragraph in the editor.
            if blocks.first().is_none_or(|b| b["type"] != "paragraph") {
                blocks.insert(0, json!({"type": "paragraph"}));
            }
            items.push(json!({"type": "listItem", "content": blocks}));
        }
        if let Some(n) = self.counters.get_mut(counter) {
            *n -= 1;
        }
        if items.is_empty() {
            return;
        }
        let kind = if ordered { "orderedList" } else { "bulletList" };
        let mut list = json!({"type": kind, "content": items});
        if ordered {
            let usual = match level {
                1 => None,
                2 => Some("a)"),
                3 => Some("i."),
                _ => Some("A."),
            };
            if let Some(s) = list_style(&opts).or(usual) {
                list["attrs"] = json!({"numbering": s});
            }
        } else if opts.contains("--") || opts.contains("endash") {
            list["attrs"] = json!({"marker": "dash"});
        }
        out.block(list);
    }
}

fn blocks_start_with_text(content: &[Value]) -> bool {
    !content.is_empty()
}

/// Takes the space off the end of the paragraph being written.
fn trim_end_space(out: &mut Out) {
    super::trim(&mut out.inline);
}
