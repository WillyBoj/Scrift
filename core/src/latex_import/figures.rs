//! Figures and tables as LaTeX writes them (what stands in the
//! environment), and pictures.

use serde_json::{Value, json};

use super::blocks::code_kind;
use super::text::Cur;
use super::words::*;
use super::{Importer, Marks, Out, Target};
use crate::convert::panel_letter;

/// One picture, or one part of a figure with (a), (b), ….
#[derive(Default)]
pub struct Panel {
    /// `None`: drawn in code, so a stand-in is shown.
    file: Option<String>,
    opts: String,
    /// The part's own width, as `\begin{subfigure}{0.48\textwidth}` has it.
    width: String,
    caption: String,
    labels: Vec<String>,
}

/// What was found in a figure or table.
#[derive(Default)]
pub struct Parts {
    pub panels: Vec<Panel>,
    pub caption: Option<String>,
    /// The caption came before the tables.
    pub caption_first: bool,
    pub labels: Vec<String>,
    pub code: Vec<(&'static str, String, String)>,
    /// Environment, its text, and the caption of a `subtable`.
    pub tables: Vec<(String, String, String)>,
    pub notes: Vec<String>,
    pub small: bool,
    /// Figures side by side, each with a caption of its own.
    pub own: Vec<Parts>,
    /// Other text, as LaTeX.
    pub left: String,
}

pub const TABULARS: &[&str] = &[
    "tabular",
    "tabular*",
    "tabularx",
    "tabulary",
    "tabu",
    "longtabu",
    "tblr",
    "longtblr",
    "longtable",
    "xltabular",
    "supertabular",
    "xtabular",
    "NiceTabular",
];

/// Whether a group holds more than words.
fn holds_parts(s: &str) -> bool {
    [
        "\\includegraphics",
        "\\begin",
        "\\caption",
        "\\label",
        "\\subfloat",
    ]
    .iter()
    .any(|w| s.contains(w))
}

/// An ending of a picture Scrift can show.
fn is_picture(e: &str) -> bool {
    matches!(e, "pdf" | "png" | "jpg" | "jpeg" | "svg")
}

impl Importer<'_, '_> {
    /// Sorts what stands in a figure or table.
    pub(super) fn parts(&mut self, cur: &mut Cur, p: &mut Parts) {
        if self.depth >= super::MAX_NESTING {
            return;
        }
        self.depth += 1;
        while let Some(c) = cur.peek() {
            match c {
                '\\' => {
                    let name = cur.command();
                    self.part(&name, cur, p);
                }
                '{' => {
                    let g = cur.group().unwrap_or_default();
                    if holds_parts(&g) {
                        self.parts(&mut Cur::new(&g), p);
                    } else {
                        p.left.push_str(&format!("{{{g}}}"));
                    }
                }
                _ => {
                    cur.bump();
                    p.left.push(c);
                }
            }
        }
        self.depth -= 1;
    }

    fn part(&mut self, name: &str, cur: &mut Cur, p: &mut Parts) {
        if self.budget > 0
            && let Some(m) = self.macros.commands.get(name)
            && holds_parts(&m.body)
        {
            self.budget -= 1;
            let t = m.expand(cur);
            cur.push(&t);
            return;
        }
        match name {
            "includegraphics" | "includegraphics*" | "includesvg" | "epsfbox" => {
                let opts = cur.opt().unwrap_or_default();
                p.panels.push(Panel {
                    file: Some(cur.arg()),
                    opts,
                    ..Default::default()
                });
            }
            "caption" | "caption*" | "captionof" | "captionof*" | "tcaption" | "tbl"
            | "topcaption" | "tablecaption" => {
                if name.starts_with("captionof") {
                    cur.arg();
                }
                cur.opt();
                let (text, labels) = take_labels(&cur.arg());
                p.labels.extend(labels);
                p.caption_first |= p.tables.is_empty();
                // A second caption is kept as text.
                if p.caption.is_none() {
                    p.caption = Some(text);
                } else {
                    p.left.push_str(&format!("\n\n{text}\n\n"));
                }
            }
            "label" => p.labels.push(cur.arg().trim().to_string()),
            "subfloat" | "subfigure" | "subfigure*" | "subtable" => {
                let mut caption = cur.opt().unwrap_or_default();
                if let Some(c) = cur.opt() {
                    caption = c;
                }
                let body = cur.arg();
                self.sub(&body, caption, String::new(), p);
            }
            "subcaptionbox" | "subcaptionbox*" => {
                let caption = cur.arg();
                let width = cur.opt().unwrap_or_default();
                cur.opt();
                let body = cur.arg();
                self.sub(&body, caption, width, p);
            }
            "resizebox" | "resizebox*" | "scalebox" | "adjustbox" | "rotatebox" | "raisebox"
            | "makebox" | "framebox" | "fbox" | "parbox" | "centerline" | "mbox" | "hbox"
            | "frame" | "subfigimg" => {
                let skip = match name {
                    "resizebox" | "resizebox*" => 2,
                    "scalebox" | "adjustbox" | "rotatebox" | "raisebox" | "parbox" => 1,
                    _ => 0,
                };
                while cur.opt().is_some() {}
                for _ in 0..skip {
                    cur.arg();
                    while cur.opt().is_some() {}
                }
                let body = cur.arg();
                self.parts(&mut Cur::new(&body), p);
            }
            "tikz" => {
                cur.opt();
                let code = cur.group().unwrap_or_else(|| cur.until(";"));
                p.code
                    .push(("drawing", "tikz".into(), format!("\\tikz{{{code}}}")));
            }
            "small" | "footnotesize" | "scriptsize" | "tiny" => p.small = true,
            "\\" => {
                cur.eat("*");
                if cur.peek() == Some('[') {
                    cur.opt();
                }
                p.left.push(' ');
            }
            "begin" => {
                let env = cur.group().unwrap_or_default().trim().to_string();
                let raw = cur.environment(&env, &self.macros);
                let mut inner = Cur::new(&raw);
                match env.as_str() {
                    e if TABULARS.contains(&e) => {
                        if raw.contains("\\includegraphics") {
                            // A table used to place pictures.
                            tabular_args(e, &mut inner);
                            let raw = rest(&mut inner).replace("\\&", "\\and").replace('&', " ");
                            self.parts(&mut Cur::new(&raw), p);
                        } else {
                            p.tables.push((env.clone(), raw, String::new()));
                        }
                    }
                    e if code_kind(e).is_some() => {
                        let kind = code_kind(e).unwrap_or("drawing");
                        p.code.push((
                            kind,
                            env.clone(),
                            format!("\\begin{{{env}}}{raw}\\end{{{env}}}"),
                        ));
                    }
                    "subfigure" | "subfigure*" | "subtable" => {
                        inner.opt();
                        let width = inner.group().unwrap_or_default();
                        self.sub(&rest(&mut inner), String::new(), width, p);
                    }
                    "minipage" | "column" | "floatrow" => {
                        while inner.opt().is_some() {}
                        let width = inner.group().unwrap_or_default();
                        let mut q = Parts::default();
                        self.parts(&mut inner, &mut q);
                        if q.caption.is_some() && !(q.panels.is_empty() && q.tables.is_empty()) {
                            p.own.push(q);
                        } else {
                            for x in &mut q.panels {
                                if x.width.is_empty() {
                                    x.width = width.clone();
                                }
                            }
                            p.merge(q);
                        }
                    }
                    "tablenotes" | "TableNotes" => {
                        inner.opt();
                        for item in split_top(&rest(&mut inner), &["\\item"]) {
                            let mut c = Cur::new(&item);
                            let mark = c.opt().map(|m| self.plain(&m)).unwrap_or_default();
                            let text = self.plain(&rest(&mut c));
                            let note = format!("{} {text}", superscript(&mark));
                            if !note.trim().is_empty() {
                                p.notes.push(note.trim().to_string());
                            }
                        }
                    }
                    "center"
                    | "centering"
                    | "threeparttable"
                    | "measuredfigure"
                    | "adjustbox"
                    | "tabnote"
                    | "landscape"
                    | "small"
                    | "footnotesize"
                    | "scriptsize"
                    | "subfigures"
                    | "subcaptiongroup"
                    | "table"
                    | "table*"
                    | "figure"
                    | "scaletikzpicturetowidth" => {
                        p.small |= matches!(env.as_str(), "small" | "footnotesize" | "scriptsize");
                        while inner.opt().is_some() {}
                        if env == "adjustbox" {
                            inner.group();
                        }
                        self.parts(&mut inner, p);
                    }
                    _ => p
                        .left
                        .push_str(&format!("\\begin{{{env}}}{raw}\\end{{{env}}}")),
                }
            }
            _ => {
                p.left.push('\\');
                p.left.push_str(name);
            }
        }
    }

    /// One part of a figure with several, with its own small caption.
    fn sub(&mut self, body: &str, caption: String, width: String, p: &mut Parts) {
        let mut q = Parts::default();
        self.parts(&mut Cur::new(body), &mut q);
        let (caption, mut labels) = take_labels(&caption);
        labels.append(&mut q.labels);
        let caption = q.caption.take().unwrap_or(caption);
        if !q.tables.is_empty() {
            for (i, t) in q.tables.iter_mut().enumerate() {
                if i == 0 {
                    t.2 = caption.clone();
                }
            }
            p.labels.append(&mut labels);
        } else {
            if q.panels.is_empty() {
                q.panels.push(Panel::default());
            }
            let first = &mut q.panels[0];
            first.caption = caption;
            first.labels = labels;
            for x in &mut q.panels {
                x.width = width.clone();
            }
        }
        p.merge(q);
    }

    pub(super) fn figure(&mut self, raw: &str, place: &str, wide: bool, out: &mut Out) {
        let mut p = Parts::default();
        self.parts(&mut Cur::new(raw), &mut p);
        self.write_parts(p, place, wide, out);
    }

    /// Writes what `parts` found, figures and tables alike.
    pub(super) fn write_parts(&mut self, mut p: Parts, place: &str, wide: bool, out: &mut Out) {
        out.end_paragraph();
        for q in std::mem::take(&mut p.own) {
            self.write_parts(q, place, wide, out);
        }
        if !p.tables.is_empty() {
            return self.write_tables(p, place, wide, false, out);
        }
        let caption = p.caption.take().map(|c| self.inline(&c));
        let code = std::mem::take(&mut p.code);
        // A figure drawn in code keeps its number and caption.
        if p.panels.is_empty() && !code.is_empty() && caption.is_some() {
            p.panels.push(Panel::default());
        }
        let placement = self.placement(place, wide);
        if !p.panels.is_empty() {
            self.report.figures += 1;
            let label = self.label_for("fig", &p.labels);
            let mut node = if p.panels.len() == 1 {
                let x = &p.panels[0];
                for l in &x.labels {
                    self.labels.insert(l.clone(), Target::Node(label.clone()));
                }
                let x = p.panels.remove(0);
                // A single part's own caption goes with the figure's.
                let mut content = caption.unwrap_or_default();
                if !x.caption.trim().is_empty() {
                    let own = self.inline(&x.caption);
                    if !content.is_empty() {
                        content.push(json!({"type": "text", "text": " "}));
                    }
                    content.extend(own);
                }
                let opts = if x.opts.contains("width") || x.width.is_empty() {
                    x.opts
                } else {
                    format!("width={}", x.width)
                };
                self.picture_of(x.file.as_deref(), &opts, content, label)
            } else {
                self.panels(p.panels, caption.unwrap_or_default(), label)
            };
            node["attrs"]["placement"] = json!(placement);
            if wide && self.columns > 1 {
                node["attrs"]["width"] = json!("span");
            }
            out.blocks.push(node);
        } else if let Some(c) = caption.filter(|c| !c.is_empty()) {
            // Text or program code with a caption: Scrift numbers only
            // pictures and tables.
            self.left(&p.left, out);
            p.left.clear();
            out.blocks.push(json!({"type": "paragraph",
                "attrs": {"textAlign": "center"}, "content": c}));
            self.report.text_figures += 1;
        }
        for (kind, env, raw) in code {
            if kind == "algorithm" {
                let start = format!("\\begin{{{env}}}");
                let end = format!("\\end{{{env}}}");
                let inner = raw
                    .strip_prefix(&start)
                    .and_then(|r| r.strip_suffix(&end))
                    .unwrap_or(&raw)
                    .to_string();
                self.code_environment(kind, &env, &inner, out);
            } else {
                self.code(kind, &raw, out);
            }
        }
        self.left(&p.left, out);
    }

    /// Other text in a figure, after it.
    fn left(&mut self, raw: &str, out: &mut Out) {
        let mut o = Out::default();
        self.flow(&mut Cur::new(raw), &mut o, &Marks::default());
        out.blocks.extend(o.finish());
    }

    pub(super) fn placement(&self, place: &str, wide: bool) -> &'static str {
        // `h` anywhere asks for the place in the text.
        if wide && self.columns > 1 {
            return if place.starts_with('b') {
                "bottom"
            } else {
                "top"
            };
        }
        match place.trim_start_matches('!').chars().next() {
            _ if place.contains(['h', 'H']) => "here",
            Some('b') => "bottom",
            // A chapter's own heading stays above its figures.
            Some('t') if !self.chapters => "top",
            None if self.columns > 1 => "top",
            _ => "here",
        }
    }

    fn panels(&mut self, panels: Vec<Panel>, content: Vec<Value>, label: String) -> Value {
        let n = panels.len();
        let share = panels
            .iter()
            .find_map(|x| {
                let own = (!x.width.is_empty()).then(|| format!("width={}", x.width));
                own.and_then(|w| width_share(&w))
                    .or_else(|| width_share(&x.opts))
            })
            .filter(|s| *s > 0.0);
        let columns = match share {
            Some(s) => (1.03 / s).floor() as usize,
            None if n <= 3 => n,
            None => 2,
        }
        .clamp(1, n.min(6));
        // Pictures side by side without parts have no letters.
        let lettered = panels
            .iter()
            .any(|x| !x.labels.is_empty() || !x.caption.trim().is_empty() || !x.width.is_empty());
        let mut items = vec![];
        for (i, x) in panels.into_iter().enumerate() {
            let letter = panel_letter(i, true);
            for l in x.labels {
                self.labels
                    .insert(l, Target::Panel(label.clone(), letter.clone()));
            }
            let src = self.picture(x.file.as_deref());
            let mut item = json!({"src": src});
            let caption = self.plain(&x.caption);
            if !caption.is_empty() {
                item["caption"] = json!(caption);
            }
            items.push(item);
        }
        let panels = json!({"columns": columns, "gap": "normal", "panels": items,
            "labels": {"position": if lettered { "outside" } else { "none" },
                "bold": true, "case": "lower"}});
        let mut node = json!({"type": "figure", "attrs": {
            "src": "", "panels": panels.to_string(), "width": "100%",
            "placement": "here", "label": label}});
        if !content.is_empty() {
            node["content"] = json!(content);
        }
        node
    }

    /// A figure with one picture.
    pub(super) fn picture_node(
        &mut self,
        file: &str,
        opts: &str,
        content: Vec<Value>,
        label: Option<String>,
    ) -> Value {
        let label = label.unwrap_or_else(|| self.label_for("fig", &[]));
        self.picture_of(Some(file), opts, content, label)
    }

    fn picture_of(
        &mut self,
        file: Option<&str>,
        opts: &str,
        content: Vec<Value>,
        label: String,
    ) -> Value {
        let src = self.picture(file);
        self.report.trimmed += usize::from(opts.contains("trim") || opts.contains("viewport"));
        let mut node = json!({"type": "figure", "attrs": {
            "src": src, "width": picture_width(opts), "placement": "here", "label": label}});
        if !content.is_empty() {
            node["content"] = json!(content);
        }
        node
    }

    /// Puts a picture in the document and gives its name there. When there
    /// is none to show, a stand-in keeps the figure, its number and its
    /// caption.
    fn picture(&mut self, file: Option<&str>) -> String {
        let Some(file) = file else {
            return self.stand_in("drawing", "Drawn in LaTeX code: put a picture here");
        };
        let file = file.trim().trim_matches('"').replace("\\string", "");
        // `{{name.with.dots}}`
        let file = file.trim_matches(['{', '}']).trim().to_string();
        let base = file.rsplit('/').next().unwrap_or(&file).to_string();
        let (stem, ext) = match base.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), e.to_lowercase()),
            None => (base.clone(), String::new()),
        };
        let mut names = vec![];
        if is_picture(&ext) {
            names.push(file.clone());
        }
        // LaTeX picks the ending when none is written. EPS is a format
        // Scrift does not have, but often its PDF lies beside it.
        let known = is_picture(&ext) || matches!(ext.as_str(), "eps" | "ps" | "pgf");
        let without = if known {
            &file[..file.len() - ext.len() - 1]
        } else {
            &file[..]
        };
        for e in ["pdf", "png", "jpg", "jpeg", "svg", "PDF", "PNG", "JPG"] {
            names.push(format!("{without}.{e}"));
            if ext == "eps" {
                names.push(format!("{without}-eps-converted-to.{e}"));
            }
        }
        let mut folders = vec![String::new()];
        folders.extend(self.graphics_paths.iter().cloned());
        for folder in &folders {
            for n in &names {
                let sep = if folder.is_empty() || folder.ends_with('/') {
                    ""
                } else {
                    "/"
                };
                let Some(data) = self.project.read(&format!("{folder}{sep}{n}")) else {
                    continue;
                };
                let ext = n.rsplit('.').next().unwrap_or("").to_lowercase();
                let stem = if known { &stem } else { &base };
                match (self.store)(&format!("{stem}.{ext}"), &data) {
                    Ok(name) => {
                        self.report.pictures += 1;
                        return format!("assets/{name}");
                    }
                    Err(e) => {
                        self.report.bad_pictures.push(format!("{file} ({e})"));
                        return self.stand_in(stem, &format!("{base} could not be read"));
                    }
                }
            }
        }
        let eps = folders.iter().any(|f| {
            let sep = if f.is_empty() || f.ends_with('/') {
                ""
            } else {
                "/"
            };
            ["eps", "ps"].iter().any(|e| {
                self.project
                    .read(&format!("{f}{sep}{without}.{e}"))
                    .is_some()
            })
        });
        let (note, why) = if eps {
            (
                format!("{file} (an EPS picture, which Scrift can't show)"),
                "is an EPS picture",
            )
        } else {
            (format!("{file} (not in the project)"), "is missing")
        };
        self.report.bad_pictures.push(note);
        self.stand_in(&stem, &format!("{base} {why}"))
    }

    /// A grey frame with a line of text.
    fn stand_in(&mut self, name: &str, text: &str) -> String {
        let text: String = text
            .chars()
            .filter(|c| !c.is_control())
            .take(60)
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"480\" height=\"200\" viewBox=\"0 0 480 200\"><rect x=\"1\" y=\"1\" width=\"478\" height=\"198\" fill=\"#f4f4f4\" stroke=\"#9a9a9a\" stroke-dasharray=\"6 4\"/><text x=\"240\" y=\"105\" font-family=\"sans-serif\" font-size=\"15\" fill=\"#666666\" text-anchor=\"middle\">{text}</text></svg>"
        );
        (self.store)(&format!("missing-{name}.svg"), svg.as_bytes())
            .map(|n| format!("assets/{n}"))
            .unwrap_or_default()
    }
}

impl Parts {
    fn merge(&mut self, q: Parts) {
        self.caption_first |= q.caption_first && self.tables.is_empty();
        self.panels.extend(q.panels);
        if self.caption.is_none() {
            self.caption = q.caption;
        }
        self.labels.extend(q.labels);
        self.code.extend(q.code);
        self.tables.extend(q.tables);
        self.notes.extend(q.notes);
        self.small |= q.small;
        self.own.extend(q.own);
        self.left.push_str(&q.left);
    }
}

/// Reads the arguments of a table environment and gives its columns.
pub fn tabular_args(env: &str, cur: &mut Cur) -> String {
    match env {
        "tabular*" | "tabularx" | "tabulary" | "xltabular" => {
            cur.arg();
            cur.opt();
        }
        "tabu" | "longtabu" => {
            // `\begin{tabu} to \textwidth {…}`
            while cur.peek().is_some_and(|c| c != '{') {
                cur.bump();
            }
        }
        _ => while cur.opt().is_some() {},
    }
    cur.group().unwrap_or_default()
}
