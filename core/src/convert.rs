//! Converts the editor's document (TipTap/ProseMirror JSON) to Typst source.
//!
//! The editor is the source of truth; Typst source is always generated from
//! it and never parsed back. Everything the user typed is escaped, so text
//! can never be mistaken for Typst code, whatever characters it contains.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

use serde_json::Value;

use crate::columns;
use crate::language;
use crate::layout::{COLUMN_GAP, Layout};
use crate::numbering::{self, Kind, Numbers, Part, Target};

/// The document's bibliography, if one is linked.
#[derive(Clone)]
pub struct Bibliography {
    /// File inside the document folder, e.g. `references.bib`.
    pub file: String,
    /// A built-in style name (e.g. `vancouver`) or a `.csl` file in the
    /// document folder.
    pub style: String,
    /// Keys present in the file; citations of other keys are shown as
    /// `[?key]` instead of failing the whole document.
    pub keys: HashSet<String>,
}

/// Settings that affect conversion.
#[derive(Default, Clone)]
pub struct Options {
    /// `en` or `da`: titles such as "References" / "Litteratur".
    pub lang: String,
    pub bibliography: Option<Bibliography>,
    /// The document's design and Layout settings.
    pub layout: Layout,
    /// Invisible markers before each top-level block, so the preview can
    /// find the page of the block with the cursor ([`crate::block_positions`]).
    pub markers: bool,
}

/// What the converter knows about the whole document while converting one
/// part of it. Kept per thread so the many small helper functions don't all
/// need an extra parameter.
#[derive(Default)]
struct Ctx {
    /// Labels that can be referred to (headings, figures, captioned tables).
    targets: HashSet<String>,
    /// Their numbers and language.
    numbered: HashMap<String, Target>,
    /// Labels already written, so a duplicate (e.g. a copied figure) is
    /// written only once instead of breaking the document.
    written: HashSet<String>,
    bib_keys: Option<HashSet<String>>,
    cited: bool,
    /// The language of the block being written: the document's, or the one
    /// the block is marked with.
    lang: String,
    /// The supplement or appendices, once their mark is passed.
    numbers: Numbers,
    /// The reference list is placed by the user.
    places_bibliography: bool,
    /// The reference list goes in the supplement or appendices: its title
    /// then has no number.
    bibliography_after_mark: bool,
    /// The list of abbreviations with English and with Danish explanations,
    /// if the document prints one.
    abbreviations: [Vec<(String, String)>; 2],
    /// The document's settings; `columns` is that of the section being
    /// written.
    layout: Layout,
    /// The number of columns of each of the document's own blocks.
    columns: Vec<u8>,
    /// The number of columns of a reference list the user has not placed,
    /// if there is one.
    references_columns: Option<u8>,
}

thread_local! {
    /// Set right after a front page with a page of its own.
    static SKIP_BREAK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };

    static CTX: RefCell<Ctx> = RefCell::new(Ctx::default());
}

/// Converts a whole document with default options (English, no
/// bibliography). Unknown node types are skipped rather than failing, so an
/// older app version can still open a newer document.
pub fn to_typst(doc: &Value) -> String {
    to_typst_with(doc, &Options::default())
}

/// Converts a whole document.
pub fn to_typst_with(doc: &Value, options: &Options) -> String {
    // Tracked changes: the PDF shows the text as if all were accepted.
    let accepted = with_changes_accepted(doc);
    let doc = &accepted;
    let mut targets = HashSet::new();
    collect_targets(doc, &mut targets);
    let layout = options.layout.sanitized();
    let places_bibliography = has_node(doc, "bibliography");
    let bibliography = options.bibliography.is_some() && has_node(doc, "citation");
    SKIP_BREAK.with(|s| s.set(false));
    CTX.with(|c| {
        *c.borrow_mut() = Ctx {
            targets,
            written: HashSet::new(),
            bib_keys: options.bibliography.as_ref().map(|b| b.keys.clone()),
            cited: false,
            lang: if options.lang == "da" {
                "da".into()
            } else {
                "en".into()
            },
            numbered: numbering::targets(doc, &layout, &options.lang, bibliography),
            numbers: Numbers::default(),
            places_bibliography,
            bibliography_after_mark: false,
            abbreviations: if has_node(doc, "abbreviationList") {
                ["en", "da"].map(|l| {
                    crate::abbreviations::list(doc, &layout.abbreviations, &options.lang, l)
                })
            } else {
                Default::default()
            },
            layout: layout.clone(),
            columns: columns::of_blocks(children(doc), &layout, bibliography),
            references_columns: bibliography.then_some(layout.columns),
        }
    });

    let mut out = String::new();
    let blocks = children(doc);

    write_metadata(&mut out, blocks, &layout);
    write_columns_of(&mut out, 0);

    // A title page holds the title and what follows it, up to the first
    // Heading 1, contents list or page break.
    let title_at = blocks
        .iter()
        .position(|b| node_type(b) == "title" && !plain_text(b).trim().is_empty());
    // A front page replaces the title page setting.
    let has_front = blocks.iter().any(|b| node_type(b) == "frontPage");
    match title_at {
        Some(t) if layout.title_page && !has_front => {
            let end = blocks[t + 1..]
                .iter()
                .position(|b| {
                    matches!(
                        node_type(b),
                        "tableOfContents"
                            | "listOfFigures"
                            | "listOfTables"
                            | "abbreviationList"
                            | "pageBreak"
                            | "bibliography"
                            | "partStart"
                    ) || (node_type(b) == "heading"
                        && b["attrs"]["level"].as_u64().unwrap_or(1) == 1)
                })
                .map(|i| t + 1 + i)
                .unwrap_or(blocks.len());
            let mut front = String::new();
            write_top(&mut front, &blocks[..end], 0, options.markers);
            let unnumbered = if layout.line_numbers.on && layout.line_numbers.skip_front {
                "#set par.line(numbering: none)\n"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "#page(columns: 1, header: none, footer: none)[\n{unnumbered}#v(1fr)\n{front}\n#v(2fr)\n]\n"
            );
            // A page break right after the title page is already done.
            let skip = match blocks.get(end) {
                Some(b) if node_type(b) == "pageBreak" => end + 1,
                _ => end,
            };
            write_top(&mut out, &blocks[skip..], skip, options.markers);
        }
        _ => write_top(&mut out, blocks, 0, options.markers),
    }

    // A bibliography is needed as soon as anything is cited. It goes where
    // the user placed one, or else at the end, as in Word with Zotero.
    let cited = CTX.with(|c| c.borrow().cited);
    let code = match (&options.bibliography, cited) {
        (Some(bib), true) => bibliography_code(bib),
        _ => String::new(),
    };
    if out.contains(BIB_PLACEHOLDER) {
        out = out
            .replacen(BIB_PLACEHOLDER, &code, 1)
            .replace(BIB_PLACEHOLDER, "");
    } else if !code.is_empty() {
        write_columns(&mut out, layout.columns);
        let _ = writeln!(out, "\n{code}");
    }
    out
}

fn has_node(node: &Value, kind: &str) -> bool {
    node_type(node) == kind || children(node).iter().any(|c| has_node(c, kind))
}

/// `#set document(..)`: the properties from File → Info go into the PDF's
/// metadata. Without a title there, the front page's title or the Title
/// paragraph is used, and without authors, the front page's authors.
fn write_metadata(out: &mut String, blocks: &[Value], layout: &Layout) {
    let info = layout.info.sanitized();
    let front = blocks
        .iter()
        .find(|b| node_type(b) == "frontPage")
        .map(|b| crate::frontpage::Fields::of(&b["attrs"]));
    let title = if !info.title.is_empty() {
        info.title.clone()
    } else {
        front
            .as_ref()
            .map(|f| f.title.replace('\n', " "))
            .filter(|t| !t.trim().is_empty())
            .or_else(|| {
                blocks
                    .iter()
                    .find(|b| node_type(b) == "title")
                    .map(plain_text)
            })
            .unwrap_or_default()
    };
    let authors: Vec<String> = if !info.authors.is_empty() {
        info.authors.clone()
    } else {
        front
            .as_ref()
            .map(|f| {
                f.authors
                    .lines()
                    .map(|a| a.trim().to_string())
                    .filter(|a| !a.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let list = |v: &[String]| {
        let items: Vec<String> = v.iter().map(|x| string_literal(x)).collect();
        format!("({},)", items.join(", "))
    };
    let mut args = vec![];
    if !title.trim().is_empty() {
        args.push(format!("title: {}", string_literal(title.trim())));
    }
    if !authors.is_empty() {
        args.push(format!("author: {}", list(&authors)));
    }
    // PDF readers show the description as the subject.
    let subject = if !info.subject.is_empty() {
        &info.subject
    } else {
        &info.description
    };
    if !subject.is_empty() {
        args.push(format!("description: {}", string_literal(subject)));
    }
    if !info.keywords.is_empty() {
        args.push(format!("keywords: {}", list(&info.keywords)));
    }
    if !args.is_empty() {
        let _ = writeln!(out, "#set document({})\n", args.join(", "));
    }
}

/// Labels of everything a cross-reference can point to.
fn collect_targets(node: &Value, out: &mut HashSet<String>) {
    let label = node["attrs"]["label"].as_str().filter(|l| is_safe_label(l));
    match (node_type(node), label) {
        ("heading" | "figure", Some(l)) => {
            out.insert(l.to_string());
        }
        ("tableFigure", Some(l)) if has_table_caption(node) => {
            out.insert(l.to_string());
        }
        ("textBox", Some(l)) if !box_caption(node).is_empty() => {
            out.insert(l.to_string());
        }
        ("mathBlock", Some(l))
            if math_ok(node) && node["attrs"]["numbered"].as_bool() != Some(false) =>
        {
            out.insert(l.to_string());
        }
        _ => {}
    }
    for c in children(node) {
        collect_targets(c, out);
    }
}

fn has_table_caption(node: &Value) -> bool {
    children(node)
        .iter()
        .any(|p| node_type(p) == "tableCaption" && !plain_text(p).trim().is_empty())
}

/// Returns ` <label>` the first time a label is written, else nothing.
fn label_suffix(label: Option<&str>) -> String {
    let Some(l) = label.filter(|l| is_safe_label(l)) else {
        return String::new();
    };
    let first = CTX.with(|c| c.borrow_mut().written.insert(l.to_string()));
    if first {
        format!(" <{l}>")
    } else {
        String::new()
    }
}

fn lang() -> String {
    CTX.with(|c| c.borrow().lang.clone())
}

fn bibliography_code(bib: &Bibliography) -> String {
    let custom = CTX.with(|c| c.borrow().layout.references.title.trim().to_string());
    let title = if !custom.is_empty() {
        escape(&custom)
    } else if lang() == "da" {
        "Litteratur".into()
    } else {
        "References".into()
    };
    // The title is an ordinary heading, so it is numbered, styled and listed
    // in the contents like the others (unless turned off in List design).
    let numbered = CTX.with(|c| {
        let c = c.borrow();
        c.layout.references.numbered && !c.bibliography_after_mark
    });
    let heading = if numbered {
        format!("= {title}")
    } else {
        format!("#heading(numbering: none)[{title}]")
    };
    format!(
        "{heading} <td-references>\n#bibliography({}, style: {}, title: none)",
        string_literal(&bib.file),
        string_literal(&bib.style)
    )
}

/// Counts words in the document text, for the status bar.
pub fn word_count(doc: &Value) -> usize {
    plain_text(doc).split_whitespace().count()
}

/// The document's own blocks; `first` is the index of `blocks[0]` in the document.
fn write_top(out: &mut String, blocks: &[Value], first: usize, markers: bool) {
    let mut i = 0;
    while i < blocks.len() {
        if i > 0 {
            out.push('\n');
        }
        let part = Part::of(&blocks[i]);
        if part.is_some() {
            write_references_before_mark(out);
        }
        write_columns_of(out, first + i);
        if markers {
            let _ = writeln!(out, "#metadata({}) <td-block>", first + i);
        }
        let done = CTX.with(|c| {
            let c = c.borrow();
            let next = &c.columns[(first + i).min(c.columns.len())..];
            columns::break_is_done(&blocks[i..], next, 0)
        });
        if done {
            i += 1;
            continue;
        }
        if beside(&blocks[i], blocks.get(i + 1)) {
            if markers {
                let _ = writeln!(out, "#metadata({}) <td-block>", first + i + 1);
            }
            write_box_and_text(out, &blocks[i], &blocks[i + 1], "");
            i += 2;
            continue;
        }
        if let Some(part) = part {
            write_part_start(out, &blocks[i], part);
            i += 1;
            continue;
        }
        if node_type(&blocks[i]) == "heading" && blocks[i]["attrs"]["level"].as_u64() == Some(1) {
            write_next_appendix(out);
        }
        write_block(out, &blocks[i], 0);
        i += 1;
    }
}

fn write_blocks(out: &mut String, blocks: &[Value], indent: usize) {
    let pad = " ".repeat(indent);
    let mut i = 0;
    while i < blocks.len() {
        if i > 0 {
            out.push('\n');
        }
        if beside(&blocks[i], blocks.get(i + 1)) {
            write_box_and_text(out, &blocks[i], &blocks[i + 1], &pad);
            i += 2;
            continue;
        }
        write_block(out, &blocks[i], indent);
        i += 1;
    }
}

/// The reference list belongs to the main text, unless placed elsewhere: it
/// goes before the first supplement or appendix mark.
fn write_references_before_mark(out: &mut String) {
    let (here, columns) = CTX.with(|c| {
        let c = c.borrow();
        (
            c.numbers.part == Part::Main && !c.places_bibliography && c.bib_keys.is_some(),
            c.references_columns,
        )
    });
    if here {
        if let Some(n) = columns {
            write_columns(out, n);
        }
        let _ = writeln!(out, "{BIB_PLACEHOLDER}\n");
    }
}

/// Sets the number of columns block `i` of the document has.
fn write_columns_of(out: &mut String, i: usize) {
    if let Some(n) = CTX.with(|c| c.borrow().columns.get(i).copied()) {
        write_columns(out, n);
    }
}

/// From here on the pages have `n` columns. Typst starts a new page, unless
/// this one is still empty.
fn write_columns(out: &mut String, n: u8) {
    let before = CTX.with(|c| std::mem::replace(&mut c.borrow_mut().layout.columns, n));
    if before == n {
        return;
    }
    let _ = writeln!(out, "#set page(columns: {n})");
    if n > 1 {
        let _ = writeln!(out, "#set columns(gutter: {COLUMN_GAP})");
    }
}

/// "Supplement starts here" or "Appendices start here": a new page, a title
/// if there is one, and everything numbered from the start again (see
/// [`numbering`]). The rules hold for the rest of the document.
fn write_part_start(out: &mut String, block: &Value, part: Part) {
    let attrs = &block["attrs"];
    CTX.with(|c| c.borrow_mut().numbers.start(part));
    if attrs["newPage"].as_bool() != Some(false) && !SKIP_BREAK.with(|s| s.replace(false)) {
        let _ = writeln!(out, "#pagebreak(weak: true)");
    }
    let title: String = attrs["title"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect();
    if !title.trim().is_empty() {
        let _ = writeln!(out, "#heading(numbering: none)[{}]", escape(title.trim()));
    }
    let (numbering, dot) = CTX.with(|c| {
        let n = &c.borrow().layout.numbering;
        (n.clone(), if n.ends_with('.') { "." } else { "" })
    });
    let code = match part {
        Part::Appendix => format!(
            "(..n) => if n.pos().len() == 1 {{ \"{} \" + std.numbering(\"A.\", ..n) }} else {{ std.numbering(\"A.1{dot}\", ..n) }}",
            numbering::appendix_word(&lang())
        ),
        _ if numbering == "none" => "none".into(),
        _ => format!("(..n) => \"S\" + std.numbering(\"1.1{dot}\", ..n)"),
    };
    let _ = writeln!(
        out,
        "#counter(heading).update(0)\n#set heading(numbering: {code})"
    );
    if part == Part::Appendix && numbering == "none" {
        for level in 2..=4 {
            let _ = writeln!(
                out,
                "#show heading.where(level: {level}): set heading(numbering: none)"
            );
        }
    }
    write_figure_numbers(out);
}

/// Before a Heading 1: in the appendices it is the next letter, and its
/// figures and tables start again with it.
fn write_next_appendix(out: &mut String) {
    let appendix = CTX.with(|c| {
        let mut c = c.borrow_mut();
        let layout = c.layout.clone();
        c.numbers.heading(&layout, 1, "en");
        c.numbers.part == Part::Appendix
    });
    if appendix {
        write_figure_numbers(out);
    }
}

/// Figures, tables, boxes and equations from 1 again, with the "S" or the
/// appendix's letter before their number.
fn write_figure_numbers(out: &mut String) {
    let prefix = CTX.with(|c| c.borrow().numbers.prefix());
    let _ = writeln!(
        out,
        "#{{ for k in (image, table, \"box\") {{ counter(figure.where(kind: k)).update(0) }}; counter(math.equation).update(0) }}\n#set figure(numbering: n => \"{prefix}\" + str(n))\n#set math.equation(numbering: n => \"({prefix}\" + str(n) + \")\")\n"
    );
}

/// Runs `f` with `lang` as the language of what is written.
fn in_language<T>(lang: &str, f: impl FnOnce() -> T) -> T {
    let before = CTX.with(|c| std::mem::replace(&mut c.borrow_mut().lang, lang.to_string()));
    let out = f();
    CTX.with(|c| c.borrow_mut().lang = before);
    out
}

/// The inline content of a paragraph, in its own language if that differs
/// from what is around it.
fn inline_of(node: &Value) -> String {
    match language::own(node).filter(|l| *l != lang()) {
        Some(l) => {
            let text = in_language(l, || inline(children(node)));
            if text.trim().is_empty() {
                text
            } else {
                format!("#text(lang: \"{l}\")[{text}];")
            }
        }
        None => inline(children(node)),
    }
}

/// A half-width text box and the paragraph beside it, each in its language.
fn write_box_and_text(out: &mut String, block: &Value, next: &Value, pad: &str) {
    match language::of_block(block).filter(|l| *l != lang()) {
        Some(l) => {
            // The paragraph would take the box's language: say its own.
            let mut next = next.clone();
            if language::own(&next).is_none()
                && let Some(a) = next.as_object_mut()
            {
                let attrs = a.entry("attrs").or_insert_with(|| serde_json::json!({}));
                attrs["lang"] = lang().into();
            }
            let _ = writeln!(out, "{pad}#[\n{pad}#set text(lang: \"{l}\")");
            in_language(l, || write_text_box(out, block, Some(&next), pad));
            let _ = writeln!(out, "{pad}]");
        }
        None => write_text_box(out, block, Some(next), pad),
    }
}

/// A half-width text box takes the paragraph after it beside it.
fn beside(block: &Value, next: Option<&Value>) -> bool {
    node_type(block) == "textBox"
        && matches!(
            block["attrs"]["layout"].as_str(),
            Some("half-left" | "half-right")
        )
        && next.is_some_and(|n| node_type(n) == "paragraph" && !plain_text(n).trim().is_empty())
}

/// A text box's caption (plain text); empty when it has none.
fn box_caption(node: &Value) -> String {
    node["attrs"]["caption"]
        .as_str()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(500)
        .collect::<String>()
        .trim()
        .to_string()
}

/// A text box: formatted text in a frame, in the text at full or half
/// width (with the next paragraph beside it), or placed freely on the page.
/// With a caption it is numbered like a figure: "Box 1".
fn write_text_box(out: &mut String, block: &Value, next: Option<&Value>, pad: &str) {
    let a = &block["attrs"];
    let mut inner = String::new();
    write_blocks(&mut inner, children(block), 0);
    let border = a["borderWidth"]
        .as_f64()
        .filter(|v| v.is_finite())
        .unwrap_or(0.75)
        .clamp(0.0, 6.0);
    let stroke = if border > 0.0 {
        let color = a["border"]
            .as_str()
            .and_then(css_color)
            .unwrap_or_else(|| "luma(35%)".into());
        format!("{}pt + {color}", fmt_num(border))
    } else {
        "none".into()
    };
    let fill = a["fill"]
        .as_str()
        .and_then(css_color)
        .unwrap_or_else(|| "none".into());
    let inset = a["inset"]
        .as_f64()
        .filter(|v| v.is_finite())
        .unwrap_or(8.0)
        .clamp(0.0, 40.0);
    let layout = a["layout"].as_str().unwrap_or("full");
    let free = layout == "free";
    let cm = |key: &str, default: f64, lo: f64, hi: f64| {
        a[key]
            .as_f64()
            .filter(|v| v.is_finite())
            .unwrap_or(default)
            .clamp(lo, hi)
    };
    let width = if free {
        format!("{}cm", fmt_num(cm("width", 6.0, 1.0, 30.0)))
    } else if layout == "full" || next.is_some() {
        "100%".into()
    } else {
        "50%".into()
    };
    let frame = format!(
        "block(width: {width}, stroke: {stroke}, fill: {fill}, inset: {}pt, radius: 2pt)[\n#set par(first-line-indent: 0pt)\n#set align(left)\n{inner}]",
        fmt_num(inset)
    );
    let caption = box_caption(block);
    let boxed = if caption.is_empty() {
        format!("[#{frame}]")
    } else {
        let word = if lang() == "da" { "Boks" } else { "Box" };
        let label = label_suffix(a["label"].as_str());
        format!(
            "[#figure(kind: \"box\", supplement: [{word}], caption: figure.caption(position: top)[{}], {frame}){label}]",
            escape(&caption)
        )
    };
    match (layout, next) {
        ("free", _) => {
            let _ = writeln!(
                out,
                "{pad}#place(top + left, dx: {}cm, dy: {}cm, {boxed})",
                fmt_num(cm("x", 0.0, -5.0, 40.0)),
                fmt_num(cm("y", 0.0, -5.0, 40.0))
            );
        }
        (_, Some(para)) => {
            // The paragraph runs beside the box for as many words as fit
            // the box's height, and goes on under it at full width.
            let mut pieces = vec![];
            let own = language::own(para).filter(|l| *l != lang());
            in_language(own.unwrap_or(&lang()), || {
                for node in children(para) {
                    if node_type(node) == "text" {
                        let marks = node["marks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                        for word in node["text"].as_str().unwrap_or("").split_inclusive(' ') {
                            pieces.push(apply_marks(word, marks));
                        }
                    } else {
                        pieces.push(inline(std::slice::from_ref(node)));
                    }
                }
            });
            let parts = pieces
                .iter()
                .map(|p| match own {
                    Some(l) => format!("text(lang: \"{l}\")[{p}]"),
                    None => format!("[{p}]"),
                })
                .collect::<Vec<_>>()
                .join(", ");
            let (columns, cells) = if layout == "half-left" {
                ("(bw, tw)", "bx, beside")
            } else {
                ("(tw, bw)", "beside, bx")
            };
            let _ = writeln!(
                out,
                "{pad}#layout(size => {{\n{pad}  let bx = {boxed}\n{pad}  let parts = ({parts},)\n{pad}  let gap = 1.2em.to-absolute()\n{pad}  let bw = size.width * 0.48\n{pad}  let tw = size.width - bw - gap\n{pad}  let bh = measure(block(width: bw, bx)).height\n{pad}  let text(k) = parts.slice(0, k).join()\n{pad}  let lo = 0\n{pad}  let hi = parts.len()\n{pad}  while lo < hi {{\n{pad}    let mid = calc.quo(lo + hi + 1, 2)\n{pad}    if measure(block(width: tw, par(text(mid)))).height <= bh {{ lo = mid }} else {{ hi = mid - 1 }}\n{pad}  }}\n{pad}  let beside = if lo == 0 {{ [] }} else if lo < parts.len() {{ par(text(lo) + linebreak(justify: true)) }} else {{ par(text(lo)) }}\n{pad}  grid(columns: {columns}, column-gutter: gap, {cells})\n{pad}  if lo < parts.len() {{ block(above: par.leading, par(first-line-indent: 0pt, parts.slice(lo).join())) }}\n{pad}}})"
            );
        }
        ("half-left", None) => {
            let _ = writeln!(out, "{pad}#align(left, {boxed})");
        }
        ("half-right", None) => {
            let _ = writeln!(out, "{pad}#align(right, {boxed})");
        }
        _ => {
            let _ = writeln!(out, "{pad}#{{{boxed}}}");
        }
    }
}

/// A signature: the picture of a signature over a line, with the name
/// and an optional place and date under it. A picture, not a digital
/// (certificate) signature.
fn write_signature(out: &mut String, block: &Value, pad: &str) {
    let a = &block["attrs"];
    let width = a["width"]
        .as_f64()
        .filter(|v| v.is_finite())
        .unwrap_or(5.0)
        .clamp(2.0, 12.0);
    let w = format!("{}cm", fmt_num(width));
    let mut parts = vec![];
    match a["src"]
        .as_str()
        .filter(|s| s.starts_with("assets/") && !s.contains(".."))
    {
        Some(src) => parts.push(format!(
            "image({}, width: {w}, height: {}cm, fit: \"contain\")",
            string_literal(src),
            fmt_num(width * 0.4)
        )),
        None => parts.push(format!("v({}cm)", fmt_num(width * 0.3))),
    }
    if a["line"].as_bool() != Some(false) {
        parts.push(format!("line(length: {w}, stroke: 0.5pt)"));
    }
    let text = |key: &str| {
        a[key]
            .as_str()
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(200)
            .collect::<String>()
            .trim()
            .to_string()
    };
    let name = text("name");
    if !name.is_empty() {
        parts.push(format!("[{}]", escape(&name)));
    }
    let role = text("role");
    if !role.is_empty() {
        parts.push(format!("text(size: 0.9em)[{}]", escape(&role)));
    }
    let when: Vec<String> = [text("place"), text("date")]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect();
    if !when.is_empty() {
        parts.push(format!("text(size: 0.9em)[{}]", escape(&when.join(", "))));
    }
    let align = match a["align"].as_str() {
        Some("center") => "center",
        Some("right") => "right",
        _ => "left",
    };
    let _ = writeln!(
        out,
        "{pad}#align({align}, block(breakable: false, above: 1.2em, below: 1.2em, {{ set align(left); set par(first-line-indent: 0pt); stack(spacing: 0.4em, {}) }}))",
        parts.join(", ")
    );
}

/// One block. Marked as being in the other language, it is set in that:
/// hyphenation, quotation marks, and "Figur" for a figure in it.
fn write_block(out: &mut String, block: &Value, indent: usize) {
    match language::of_block(block).filter(|l| *l != lang()) {
        Some(l) => {
            let pad = " ".repeat(indent);
            let _ = writeln!(out, "{pad}#[\n{pad}#set text(lang: \"{l}\")");
            in_language(l, || write_block_in(out, block, indent));
            let _ = writeln!(out, "{pad}]");
        }
        None => write_block_in(out, block, indent),
    }
}

fn write_block_in(out: &mut String, block: &Value, indent: usize) {
    let pad = " ".repeat(indent);
    if node_type(block) != "pageBreak" {
        SKIP_BREAK.with(|s| s.set(false));
    }
    match node_type(block) {
        "paragraph" => {
            let text = inline(children(block));
            if text.trim().is_empty() {
                // An empty paragraph is a blank line in the editor: one line
                // of space in the PDF too, also right after a heading (weak
                // spacing would vanish there).
                let _ = writeln!(out, "{pad}#v(1.25em)");
            } else if let Some(code) = styled_paragraph(&block["attrs"], &guard_line_start(&text)) {
                let _ = writeln!(out, "{pad}{code}");
            } else {
                let _ = writeln!(out, "{pad}{}", guard_line_start(&text));
            }
        }
        "heading" => {
            let level = block["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
            let text = inline(children(block));
            let label = label_suffix(block["attrs"]["label"].as_str());
            match paragraph_align(&block["attrs"]) {
                // Aligned on its own (Home → Paragraph).
                Some(a) => {
                    let a = if a == "justify" { "left" } else { a };
                    let _ = writeln!(
                        out,
                        "{pad}#[\n{pad}#show heading: set align({a})\n{pad}{} {}{label}\n{pad}]",
                        "=".repeat(level),
                        text.trim()
                    );
                }
                None => {
                    let _ = writeln!(out, "{pad}{} {}{label}", "=".repeat(level), text.trim());
                }
            }
        }
        "tableOfContents" => {
            let depth = block["attrs"]["depth"].as_u64().unwrap_or(3).clamp(1, 4);
            let custom = CTX.with(|c| c.borrow().layout.contents.title.trim().to_string());
            let title = if !custom.is_empty() {
                escape(&custom)
            } else if lang() == "da" {
                "Indhold".into()
            } else {
                "Contents".into()
            };
            let _ = writeln!(out, "{pad}#outline(title: [{title}], depth: {depth})");
        }
        "listOfFigures" | "listOfTables" => {
            let figures = node_type(block) == "listOfFigures";
            let title = match (figures, lang().as_str()) {
                (true, "da") => "Figurer",
                (true, _) => "List of Figures",
                (false, "da") => "Tabeller",
                (false, _) => "List of Tables",
            };
            let kind = if figures { "image" } else { "table" };
            let _ = writeln!(
                out,
                "{pad}#outline(title: [{title}], target: figure.where(kind: {kind}))"
            );
        }
        "abbreviationList" => {
            let danish = lang() == "da";
            let rows = CTX.with(|c| c.borrow().abbreviations[usize::from(danish)].clone());
            if rows.is_empty() {
                return;
            }
            let custom = block["attrs"]["title"].as_str().unwrap_or("").trim();
            let title = match custom {
                "" => crate::abbreviations::title(&lang()),
                t => t,
            };
            let _ = writeln!(
                out,
                "{pad}#heading(level: 1, numbering: none, outlined: false)[{}]",
                escape(title)
            );
            let _ = writeln!(
                out,
                "{pad}#block(below: 1.6em, grid(columns: (auto, 1fr), column-gutter: 1.5em, row-gutter: 0.7em,"
            );
            for (short, long) in &rows {
                let _ = writeln!(out, "{pad}  [*{}*], [{}],", escape(short), escape(long));
            }
            let _ = writeln!(out, "{pad}))");
        }
        "bibliography" => {
            let bib = CTX.with(|c| {
                let mut c = c.borrow_mut();
                if c.numbers.part != Part::Main {
                    c.bibliography_after_mark = true;
                }
                c.bib_keys.is_some()
            });
            if bib {
                // The real call is filled in by `finish_bibliography`.
                let _ = writeln!(out, "{pad}{BIB_PLACEHOLDER}");
            }
        }
        "title" => {
            let text = inline(children(block));
            if !text.trim().is_empty() {
                let (columns, title_page, st) = CTX.with(|c| {
                    let c = c.borrow();
                    (
                        c.layout.columns,
                        c.layout.title_page,
                        c.layout.style("title"),
                    )
                });
                let fill = css_color(&st.color).unwrap_or_else(|| "black".into());
                let mut text_args = format!(
                    "font: ({}, \"New Computer Modern\"), size: {}pt, weight: \"{}\", style: \"{}\", fill: {fill}, hyphenate: false",
                    string_literal(&st.font),
                    fmt_num(st.size),
                    if st.bold { "bold" } else { "regular" },
                    if st.italic { "italic" } else { "normal" },
                );
                if st.small_caps {
                    text_args.push_str(", features: (\"smcp\",)");
                }
                let align = if st.align == "justify" {
                    "left"
                } else {
                    st.align.as_str()
                };
                // Titles are set ragged and never hyphenated.
                let body = format!(
                    "align({align}, block(above: {}pt, below: {}pt, {{ set par(justify: false, first-line-indent: 0pt); set text({text_args}); [{}] }}))",
                    fmt_num(st.above),
                    fmt_num(st.below),
                    text.trim()
                );
                if columns > 1 && !title_page {
                    // Across all columns at the top of the first page. The
                    // clearance also keeps it above figures floated to the top.
                    let _ = writeln!(
                        out,
                        "{pad}#place(top + center, scope: \"parent\", float: true, clearance: 1.5em, {body})"
                    );
                } else {
                    let _ = writeln!(out, "{pad}#{body}");
                }
            }
        }
        "bulletList" | "orderedList" => {
            let bullets = node_type(block) == "bulletList";
            let marker = if bullets { "-" } else { "+" };
            // A chosen bullet or numbering style applies to this list and
            // the lists inside it.
            let marker_rule = if bullets {
                list_marker(block["attrs"]["marker"].as_str())
                    .map(|m| format!("#set list(marker: [{m}])"))
            } else {
                enum_numbering(block["attrs"]["numbering"].as_str())
                    .map(|n| format!("#set enum(numbering: \"{n}\")"))
            };
            // Line spacing set on the list's paragraphs (Home → line spacing)
            // applies to the whole list: the lines in each item and the gaps
            // between items.
            let leading = children(block).iter().find_map(|item| {
                children(item)
                    .iter()
                    .filter(|p| node_type(p) == "paragraph")
                    .find_map(|p| p["attrs"]["lineHeight"].as_f64())
                    .filter(|v| v.is_finite())
                    .map(|v| v.clamp(0.8, 3.0))
            });
            let leading_rule = leading.map(|m| {
                format!(
                    "#set par(leading: {}em)",
                    fmt_num(crate::layout::leading_em(m))
                )
            });
            let rule = match (marker_rule, leading_rule) {
                (Some(a), Some(b)) => Some(format!("{a}\n{pad}{b}")),
                (a, b) => a.or(b),
            };
            if let Some(rule) = &rule {
                let _ = writeln!(out, "{pad}#[\n{pad}{rule}");
            }
            // A list that starts at another number ("3. "): Typst counts on
            // from the number of the first item.
            let start = block["attrs"]["start"]
                .as_u64()
                .filter(|&n| !bullets && n != 1)
                .map(|n| format!("{n}."));
            for (i, item) in children(block).iter().enumerate() {
                let marker = start.as_deref().filter(|_| i == 0).unwrap_or(marker);
                write_list_item(out, item, marker, indent);
            }
            if rule.is_some() {
                let _ = writeln!(out, "{pad}]");
            }
        }
        "blockquote" => {
            let mut inner = String::new();
            write_blocks(&mut inner, children(block), 0);
            let _ = writeln!(out, "{pad}#quote(block: true)[\n{}]", inner);
        }
        "pageBreak" => {
            if !SKIP_BREAK.with(|s| s.replace(false)) {
                let _ = writeln!(out, "{pad}#pagebreak()");
            }
        }
        "horizontalRule" => {
            let _ = writeln!(out, "{pad}#line(length: 100%, stroke: 0.5pt)");
        }
        "frontPage" => {
            let (mut code, skip_numbers) = CTX.with(|c| {
                let c = c.borrow();
                (
                    crate::frontpage::to_typst(&block["attrs"], &c.layout, &c.lang),
                    c.layout.line_numbers.on && c.layout.line_numbers.skip_front,
                )
            });
            if skip_numbers {
                code = format!("#[\n#set par.line(numbering: none)\n{code}]\n");
            }
            out.push_str(&code);
            // A page break straight after a front page would leave a blank page.
            SKIP_BREAK.with(|s| s.set(code.contains("#page(")));
        }
        "figure" => write_figure(out, block, &pad),
        "textBox" => write_text_box(out, block, None, &pad),
        "signature" => write_signature(out, block, &pad),
        "tableFigure" => write_table_figure(out, block, &pad),
        "table" => {
            let _ = writeln!(out, "{pad}{}", table_code(block, "booktabs", false));
        }
        "mathBlock" => {
            let math = block["attrs"]["math"].as_str().unwrap_or("");
            if !math_ok(block) {
                if !math.trim().is_empty() {
                    let _ = writeln!(out, "{pad}{BROKEN_MATH}");
                }
                return;
            }
            let body = math_source(math);
            if block["attrs"]["numbered"].as_bool() == Some(false) {
                let _ = writeln!(
                    out,
                    "{pad}#math.equation(block: true, numbering: none, $ {body} $)"
                );
            } else {
                let label = label_suffix(block["attrs"]["label"].as_str());
                let _ = writeln!(out, "{pad}$ {body} ${label}");
            }
        }
        "rBlock" => write_r_block(out, block, indent),
        "typstBlock" => {
            // Raw Typst typed by the user: passed through unchanged.
            let code = plain_text(block);
            let _ = writeln!(out, "{code}");
        }
        _ => {}
    }
}

/// An equation with an error is shown as a red note instead of stopping
/// the whole document from typesetting.
const BROKEN_MATH: &str = "#text(fill: rgb(\"#b3261e\"))[\\[equation with an error\\]];";

fn write_list_item(out: &mut String, item: &Value, marker: &str, indent: usize) {
    let pad = " ".repeat(indent);
    let parts = children(item);
    let mut first = true;
    for part in parts {
        match node_type(part) {
            "paragraph" if first => {
                let text = inline_of(part);
                let _ = writeln!(out, "{pad}{marker} {}", text.trim());
            }
            "paragraph" => {
                // A second paragraph in the same item: blank line, indented.
                let text = inline_of(part);
                let _ = writeln!(out, "\n{pad}  {}", guard_line_start(text.trim()));
            }
            _ => {
                if first {
                    let _ = writeln!(out, "{pad}{marker}");
                }
                write_block(out, part, indent + 2);
            }
        }
        first = false;
    }
    if parts.is_empty() {
        let _ = writeln!(out, "{pad}{marker}");
    }
}

/// Whether an R block's code is in the PDF and the Word copy: as the block
/// says, or else as the document does (Insert → R → Show code).
pub fn shows_r_code(block: &Value, layout: &Layout) -> bool {
    match block["attrs"]["code"].as_str() {
        Some("show") => true,
        Some("hide") => false,
        _ => layout.r_show_code,
    }
}

/// An R block: its code, if shown, and its results. Figures and tables
/// among them are ordinary ones, numbered with the others.
fn write_r_block(out: &mut String, block: &Value, indent: usize) {
    let pad = " ".repeat(indent);
    let show = CTX.with(|c| shows_r_code(block, &c.borrow().layout));
    for part in children(block) {
        match node_type(part) {
            "rCode" if show && !plain_text(part).trim().is_empty() => {
                let _ = writeln!(
                    out,
                    "{pad}#block(width: 100%, fill: luma(245), inset: 8pt, radius: 2pt, raw(block: true, lang: \"r\", {}))\n",
                    string_literal(plain_text(part).trim_end())
                );
            }
            "rCode" => {}
            "rOutput" => {
                let text = part["attrs"]["text"].as_str().unwrap_or("");
                if !text.trim().is_empty() {
                    let _ = writeln!(
                        out,
                        "{pad}#block(width: 100%, inset: (x: 8pt), raw(block: true, {}))\n",
                        string_literal(text.trim_end())
                    );
                }
            }
            _ => {
                write_block(out, part, indent);
                out.push('\n');
            }
        }
    }
}

fn write_figure(out: &mut String, block: &Value, pad: &str) {
    let attrs = &block["attrs"];
    let span = attrs["width"].as_str() == Some("span");
    let own = attrs["width"].as_str().unwrap_or("100%");
    let cm = width_cm(own);
    let width = match cm {
        Some(_) => "100%",
        None if is_safe_length(own) => own,
        None => "100%",
    };
    let Some(mut body) = figure_content(attrs, width) else {
        return;
    };
    if let Some(cm) = cm {
        body = at_most(cm, &body);
    }
    let caption = inline(children(block));
    let label = attrs["label"].as_str().filter(|l| is_safe_label(l));

    let _ = write!(out, "{pad}#figure(\n{pad}  {body},\n");
    write_placement(out, attrs, span, pad);
    if !caption.trim().is_empty() {
        let _ = writeln!(out, "{pad}  caption: [{}],", caption.trim());
    }
    let _ = write!(out, "{pad}){}", label_suffix(label));
    out.push('\n');
}

/// What a figure shows, `width` wide: a drawing made in Scrift, several
/// panels (Insert → Figure panels), or a picture from the assets folder.
pub fn figure_content(attrs: &Value, width: &str) -> Option<String> {
    if let Some(p) = panels_of(attrs) {
        return panels_body(&p, width);
    }
    if let Some(d) = drawing_of(attrs) {
        return crate::drawing::figure_body(&d, width, enlarged(attrs));
    }
    let src = attrs["src"].as_str().filter(|s| !s.is_empty())?;
    Some(match crop_of(attrs) {
        Some(c) => cropped_image(&string_literal(src), &width_expr(width), c),
        None => format!("image({}, width: {width})", string_literal(src)),
    })
}

/// The panels of a figure made in the figure panel composer. Stored as a
/// JSON string (an attribute value), like drawings.
pub fn panels_of(attrs: &Value) -> Option<Value> {
    match &attrs["panels"] {
        Value::String(s) if !s.trim().is_empty() => serde_json::from_str(s).ok(),
        v @ Value::Object(_) => Some(v.clone()),
        _ => None,
    }
    .filter(|p: &Value| p["panels"].as_array().is_some_and(|a| !a.is_empty()))
}

/// The letter of panel `i` (0 → A), in the chosen case.
pub fn panel_letter(i: usize, lower: bool) -> String {
    let mut n = i;
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    if lower { s.to_lowercase() } else { s }
}

/// Several pictures or drawings in a grid, as one figure: labelled A, B, C
/// in the document's font, each with an optional sub-caption under it.
fn panels_body(p: &Value, width: &str) -> Option<String> {
    let items = p["panels"].as_array()?;
    let columns = p["columns"].as_u64().unwrap_or(2).clamp(1, 6) as usize;
    let gap = match p["gap"].as_str() {
        Some("tight") => "0.4em",
        Some("wide") => "1.6em",
        _ => "0.9em",
    };
    let labels = &p["labels"];
    let position = match labels["position"].as_str() {
        Some("outside") => "outside",
        Some("none") => "none",
        _ => "inside",
    };
    let bold = labels["bold"].as_bool() != Some(false);
    let lower = labels["case"].as_str() == Some("lower");
    let mut cells = vec![];
    for (i, item) in items.iter().take(26 * 27).enumerate() {
        // Each panel is a picture or a drawing, as wide as its cell.
        let art = if let Some(d) = drawing_of(item) {
            crate::drawing::figure_body(&d, "100%", false)
        } else {
            item["src"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|src| match crop_of(item) {
                    Some(c) => cropped_image(&string_literal(src), &width_expr("100%"), c),
                    None => format!("image({}, width: 100%)", string_literal(src)),
                })
        };
        let art = art.unwrap_or_else(|| "block(width: 100%, height: 2cm)".into());
        let letter = escape(&panel_letter(i, lower));
        let mark = if bold {
            format!("text(weight: \"bold\")[{letter}]")
        } else {
            format!("[{letter}]")
        };
        let panel = match position {
            "inside" => format!(
                "box(width: 100%, {{ {art}; place(top + left, dx: 2pt, dy: 2pt, box(fill: white.transparentize(15%), inset: (x: 2pt, y: 1.5pt), {mark})) }})"
            ),
            "outside" => format!("stack(spacing: 0.3em, align(left, {mark}), {art})"),
            _ => art,
        };
        let sub = item["caption"]
            .as_str()
            .map(|c| {
                c.chars()
                    .filter(|c| !c.is_control())
                    .take(300)
                    .collect::<String>()
            })
            .filter(|c| !c.trim().is_empty());
        let cell = match sub {
            Some(c) => format!(
                "stack(spacing: 0.4em, {panel}, align(center, text(size: 0.85em)[{}]))",
                escape(c.trim())
            ),
            None => panel,
        };
        let span = item["span"].as_u64().unwrap_or(1).clamp(1, columns as u64);
        cells.push(if span > 1 {
            format!("grid.cell(colspan: {span}, {cell})")
        } else {
            cell
        });
    }
    if cells.is_empty() {
        return None;
    }
    Some(format!(
        "block(width: {width}, grid(columns: ({}), column-gutter: {gap}, row-gutter: {gap}, align: top + left, {}))",
        vec!["1fr"; columns].join(", ") + if columns == 1 { "," } else { "" },
        cells.join(", ")
    ))
}

/// A figure on its own, for Save figure as: without its caption, at the
/// width it has in the document (`text_width_cm` wide for full width).
/// Drawings are drawn at their own size, at most that wide.
pub fn figure_export_body(attrs: &Value, text_width_cm: f64) -> Option<String> {
    let fraction = width_share(attrs["width"].as_str().unwrap_or("100%"), text_width_cm);
    let w = format!("{}cm", fmt_num(text_width_cm * fraction));
    if panels_of(attrs).is_none()
        && let Some(d) = drawing_of(attrs)
    {
        let code = crate::drawing::to_typst(&d)?;
        let most = if enlarged(attrs) { "" } else { "1.0, " };
        return Some(format!(
            "context {{ let d = {code}; let s = measure(d); let r = calc.min({most}{w} / s.width); scale(r * 100%, reflow: true, d) }}"
        ));
    }
    figure_content(attrs, &w)
}

/// Whether a drawing may be made larger than it was drawn.
pub fn enlarged(attrs: &Value) -> bool {
    attrs["enlarge"].as_str() == Some("yes")
}

/// A width set in centimetres ("8.5cm").
fn width_cm(width: &str) -> Option<f64> {
    width
        .strip_suffix("cm")
        .and_then(|n| n.trim().parse::<f64>().ok())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n.clamp(0.5, 60.0))
}

/// The share of the text width (at most 1) a figure or table takes: "60%",
/// "60" or "8.5cm". Anything else is the full width.
pub fn width_share(width: &str, text_width_cm: f64) -> f64 {
    let share = match width_cm(width) {
        Some(cm) => cm / text_width_cm.max(0.1),
        None => {
            let n = width.strip_suffix('%').unwrap_or(width);
            n.parse::<f64>().map_or(1.0, |p| p / 100.0)
        }
    };
    if share.is_finite() && share > 0.0 {
        share.clamp(0.05, 1.0)
    } else {
        1.0
    }
}

/// `body` in a block `cm` wide, or as wide as there is room for.
fn at_most(cm: f64, body: &str) -> String {
    format!(
        "layout(size => block(width: calc.min({}cm, size.width), {body}))",
        fmt_num(cm)
    )
}

/// The crop of a figure's picture (left, top, right, bottom fractions),
/// put there from the image library before converting.
pub fn crop_of(attrs: &Value) -> Option<[f64; 4]> {
    let a = attrs["crop"].as_array()?;
    if a.len() != 4 {
        return None;
    }
    let mut c = [0.0; 4];
    for (i, v) in a.iter().enumerate() {
        c[i] = v.as_f64()?;
    }
    crate::assets::clean_crop(c)
}

/// A figure width as a length: a percentage of the space available.
fn width_expr(width: &str) -> String {
    match width.strip_suffix('%') {
        Some(p) => format!("({p}% * size.width)"),
        None => width.to_string(),
    }
}

/// A picture cut down to its crop, `width` wide (a Typst length that may use
/// `size`, the space available). The picture is drawn larger and clipped,
/// so PDF and SVG figures stay vector.
pub fn cropped_image(src: &str, width: &str, c: [f64; 4]) -> String {
    let [l, t, r, b] = c.map(fmt_num);
    format!(
        "layout(size => {{ let w = {width}; let full = w / (1 - {l} - {r}); let h = measure(image({src}, width: full)).height; box(width: w, height: h * (1 - {t} - {b}), clip: true, place(top + left, dx: -full * {l}, dy: -h * {t}, image({src}, width: full, height: h))) }})"
    )
}

/// The drawing on a figure, if it has one. It is stored as a JSON string
/// (an attribute value) or, in older or hand-made files, as an object.
pub fn drawing_of(attrs: &Value) -> Option<Value> {
    match &attrs["drawing"] {
        Value::String(s) if !s.trim().is_empty() => serde_json::from_str(s).ok(),
        v @ Value::Object(_) => Some(v.clone()),
        _ => None,
    }
    .filter(|d: &Value| d["shapes"].is_array())
}

/// `here` (default) keeps the figure in the text; `top`/`bottom` let it
/// float to the top or bottom of a page, as journals do.
fn placement(attrs: &Value) -> Option<&'static str> {
    match attrs["placement"].as_str() {
        Some("top") => Some("top"),
        Some("bottom") => Some("bottom"),
        _ => None,
    }
}

/// Where a figure goes. In a layout with columns, a figure set to span all
/// columns floats to the top (or bottom) of a page, across the columns.
fn write_placement(out: &mut String, attrs: &Value, span: bool, pad: &str) {
    let columns = CTX.with(|c| c.borrow().layout.columns);
    if span && columns > 1 {
        let p = placement(attrs).unwrap_or("auto");
        let _ = write!(out, "{pad}  placement: {p},\n{pad}  scope: \"parent\",\n");
    } else if let Some(p) = placement(attrs) {
        let _ = writeln!(out, "{pad}  placement: {p},");
    }
}

/// Bullet shapes offered in the editor.
fn list_marker(m: Option<&str>) -> Option<&'static str> {
    match m? {
        "dash" => Some("–"),
        "circle" => Some("◦"),
        "square" => Some("▪"),
        "arrow" => Some("‣"),
        _ => None, // the default bullet
    }
}

/// Numbering styles offered in the editor.
fn enum_numbering(n: Option<&str>) -> Option<&'static str> {
    match n? {
        "1)" => Some("1)"),
        "a)" => Some("a)"),
        "a." => Some("a."),
        "i." => Some("i."),
        "A." => Some("A."),
        "I." => Some("I."),
        _ => None, // 1.
    }
}

/// A table with its caption. Without a caption it is an unnumbered table.
fn write_table_figure(out: &mut String, block: &Value, pad: &str) {
    let attrs = &block["attrs"];
    let parts = children(block);
    let Some(table) = parts.iter().find(|p| node_type(p) == "table") else {
        return;
    };
    let caption = parts
        .iter()
        .find(|p| node_type(p) == "tableCaption")
        .map(inline_of)
        .unwrap_or_default();
    let style = attrs["style"].as_str().unwrap_or("booktabs");
    let look = TableLook::from_attrs(attrs, style);
    let width = attrs["width"].as_str().unwrap_or("natural");
    let span = width == "span";
    let percent = width
        .parse::<f64>()
        .ok()
        .filter(|p| (10.0..=100.0).contains(p));
    let cm = width_cm(width);
    let full_width = span || width == "full" || percent.is_some() || cm.is_some();
    let mut body = table_code_with(table, attrs, &look, full_width);
    if let Some(p) = percent {
        body = format!("block(width: {}%, {body})", fmt_num(p));
    } else if let Some(cm) = cm {
        body = at_most(cm, &body);
    }
    // Notes under the table, as wide as the table.
    let notes = attrs["notes"].as_str().map(str::trim).unwrap_or("");
    if !notes.is_empty() {
        let text = notes
            .lines()
            .map(|l| escape(l.trim()))
            .collect::<Vec<_>>()
            .join(" \\ ");
        body = format!(
            "{{ let t = {body}; layout(size => {{ let w = calc.min(measure(t, width: size.width).width, size.width); stack(spacing: 0.5em, t, block(width: w, {{ set par(justify: false, first-line-indent: 0pt); set text(size: 0.85em); align(left)[{text}] }})) }}) }}"
        );
    }
    let label = attrs["label"].as_str().filter(|l| is_safe_label(l));
    // On a page of its own, turned sideways (wide tables); it never floats.
    let landscape = attrs["landscape"].as_str() == Some("yes");
    let breakable = attrs["breakable"].as_str() == Some("yes");
    let float = !landscape && !breakable;

    let mut code = String::new();
    let spans = float && span && CTX.with(|c| c.borrow().layout.columns > 1);
    if caption.trim().is_empty() && !spans {
        let _ = writeln!(code, "{pad}#{body}");
    } else if caption.trim().is_empty() {
        let p = placement(attrs).unwrap_or("auto");
        let _ = writeln!(
            code,
            "{pad}#place({p}, scope: \"parent\", float: true, {body})"
        );
    } else {
        let position = if attrs["captionPosition"].as_str() == Some("below") {
            "bottom"
        } else {
            "top"
        };
        let _ = write!(code, "{pad}#figure(\n{pad}  kind: table,\n");
        if float {
            write_placement(&mut code, attrs, span, pad);
        }
        let _ = write!(
            code,
            "{pad}  caption: figure.caption(position: {position})[{}],\n{pad}  {body},\n{pad})",
            caption.trim()
        );
        let _ = write!(code, "{}", label_suffix(label));
        code.push('\n');
    }
    // A long table may continue on the next page, with its header repeated.
    if breakable {
        code = format!("{pad}#[\n{pad}#show figure: set block(breakable: true)\n{code}{pad}]\n");
    }
    if landscape {
        code = format!("{pad}#page(flipped: true, columns: 1)[\n{code}{pad}]\n");
    }
    out.push_str(&code);
}

fn table_code(table: &Value, style: &str, small: bool) -> String {
    let mut look = TableLook::from_attrs(&Value::Null, style);
    if small {
        look.size = Some("0.85em".to_string());
    }
    table_code_with(table, &Value::Null, &look, false)
}

/// The lines of a table, in points (0 = no line). Shared by the PDF and
/// the Word copy. The style gives the defaults (three lines, or a grid);
/// Table → Design… can set each kind of line on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TableLines {
    /// Above the table.
    pub top: f64,
    /// Under the header rows.
    pub head: f64,
    /// Under the table.
    pub bottom: f64,
    /// Between rows.
    pub rows: f64,
    /// Between columns.
    pub cols: f64,
    /// The left and right sides.
    pub frame: f64,
}

impl TableLines {
    pub fn from_attrs(attrs: &Value, style: &str) -> TableLines {
        let base = if style == "grid" {
            TableLines {
                top: 0.5,
                head: 0.5,
                bottom: 0.5,
                rows: 0.5,
                cols: 0.5,
                frame: 0.5,
            }
        } else {
            TableLines {
                top: 0.8,
                head: 0.5,
                bottom: 0.8,
                rows: 0.0,
                cols: 0.0,
                frame: 0.0,
            }
        };
        let pick = |k: &str, d: f64| line_width(&attrs[k]).unwrap_or(d);
        TableLines {
            top: pick("topRule", base.top),
            head: pick("headRule", base.head),
            bottom: pick("bottomRule", base.bottom),
            rows: pick("rowLines", base.rows),
            cols: pick("colLines", base.cols),
            frame: pick("frame", base.frame),
        }
    }
}

/// A line thickness in points from an attribute ("" = not set).
pub fn line_width(v: &Value) -> Option<f64> {
    v.as_str()
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|w| w.is_finite())
        .map(|w| w.clamp(0.0, 3.0))
}

/// A column width set in Table → Design….
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColWidth {
    Auto,
    Cm(f64),
    Percent(f64),
    Fr(f64),
}

/// Column widths set in Table → Design… (`colWidths`: "4cm,auto,20%" then
/// `|` and the editor widths they were written with). They apply only while
/// the editor's columns still have those widths: dragging a column edge
/// afterwards goes back to the dragged widths.
pub fn custom_widths(attrs: &Value, editor_px: &[Option<f64>]) -> Option<Vec<ColWidth>> {
    let (specs, sig) = attrs["colWidths"].as_str()?.split_once('|')?;
    let specs: Vec<&str> = specs.split(',').map(str::trim).collect();
    let sig: Vec<f64> = sig
        .split(',')
        .map(|v| v.trim().parse::<f64>().ok())
        .collect::<Option<_>>()?;
    if specs.len() != editor_px.len() || sig.len() != editor_px.len() {
        return None;
    }
    let same = editor_px
        .iter()
        .zip(&sig)
        .all(|(px, s)| (px.unwrap_or(0.0) - s).abs() < 1.5);
    if !same {
        return None;
    }
    specs
        .iter()
        .map(|s| {
            let num = |suffix: &str| {
                s.strip_suffix(suffix)
                    .and_then(|n| n.trim().parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n > 0.0)
            };
            if *s == "auto" {
                Some(ColWidth::Auto)
            } else if let Some(n) = num("cm") {
                Some(ColWidth::Cm(n.clamp(0.2, 60.0)))
            } else if let Some(n) = num("%") {
                Some(ColWidth::Percent(n.clamp(1.0, 100.0)))
            } else {
                num("fr").map(|n| ColWidth::Fr(n.clamp(0.1, 100.0)))
            }
        })
        .collect()
}

/// Whether a cell holds a number (also "< 0.001", "−2.3", "12 (4.5%)",
/// "0.84 (0.40–1.78)", and "–" or "NA" for a missing number).
pub fn looks_numeric(text: &str) -> bool {
    if matches!(text.trim(), "-" | "–" | "—" | "·" | "." | "NA" | "n/a") {
        return true;
    }
    let t = text.trim().trim_start_matches([
        '<', '>', '≤', '≥', '±', '−', '-', '–', '+', '~', '≈', '(', ' ',
    ]);
    // A label such as "0 h (ref)" or "4-7 years" starts with a digit too:
    // numbers have no letters (except an exponent, 1.2e-5).
    let letters = t
        .char_indices()
        .filter(|(i, c)| {
            c.is_alphabetic()
                && !(matches!(c, 'e' | 'E') && t[..*i].ends_with(|p: char| p.is_ascii_digit()))
        })
        .count();
    t.chars().next().is_some_and(|c| c.is_ascii_digit()) && letters == 0
}

/// A table's own look (Table tab and Table → Design…).
struct TableLook {
    /// A Typst length (`9pt`, `0.85em`), or none for the style's size.
    size: Option<String>,
    header_size: Option<String>,
    header_fill: Option<String>,
    stripe_fill: Option<String>,
    border: Option<String>,
    striped: bool,
    /// Space inside the cells: (x, y) in points.
    inset: (f64, f64),
    lines: TableLines,
    /// `top`, `horizon` or `bottom`.
    valign: &'static str,
    hyphenate: bool,
    /// Alignment of numbers in the body, unless a cell has its own.
    numbers: Option<&'static str>,
    header_align: Option<&'static str>,
    header_bold: bool,
    header_italic: bool,
    first_col_bold: bool,
    font: Option<String>,
    repeat_header: bool,
    /// Make the text smaller when the table is wider than the room.
    shrink: bool,
}

impl TableLook {
    fn from_attrs(attrs: &Value, style: &str) -> TableLook {
        let color = |k: &str| {
            attrs[k]
                .as_str()
                .filter(|c| css_color(c).is_some())
                .map(str::to_string)
        };
        let points = |k: &str| {
            attrs[k]
                .as_str()
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .map(|v| format!("{}pt", fmt_num(v.clamp(4.0, 30.0))))
        };
        let size = match attrs["fontSize"].as_str() {
            Some("small") => Some("0.85em".to_string()),
            _ => points("fontSize"),
        };
        let align = |k: &str| match attrs[k].as_str() {
            Some("left") => Some("left"),
            Some("center") => Some("center"),
            Some("right") => Some("right"),
            _ => None,
        };
        let yes = |k: &str| attrs[k].as_str() == Some("yes");
        TableLook {
            size,
            header_size: points("headerSize"),
            header_fill: color("headerFill"),
            stripe_fill: color("stripeFill"),
            border: color("borderColor"),
            striped: style == "striped",
            inset: table_inset(attrs["padding"].as_str().unwrap_or("normal")),
            lines: TableLines::from_attrs(attrs, style),
            valign: match attrs["valign"].as_str() {
                Some("top") => "top",
                Some("bottom") => "bottom",
                _ => "horizon",
            },
            hyphenate: yes("hyphenate"),
            numbers: align("numbers"),
            header_align: align("headerAlign"),
            header_bold: yes("headerBold"),
            header_italic: yes("headerItalic"),
            first_col_bold: yes("firstColBold"),
            font: attrs["font"]
                .as_str()
                .map(str::trim)
                .filter(|f| !f.is_empty() && f.len() < 80)
                .map(str::to_string),
            repeat_header: attrs["repeatHeader"].as_str() != Some("no"),
            shrink: attrs["shrink"].as_str() != Some("no"),
        }
    }
}

/// Space inside table cells, (x, y) in points: a preset, or "y,x".
pub fn table_inset(padding: &str) -> (f64, f64) {
    match padding {
        "compact" => (5.0, 2.0),
        "roomy" => (7.0, 7.0),
        "tall" => (8.0, 11.0),
        "normal" => (6.0, 4.0),
        custom => {
            let mut it = custom
                .split(',')
                .map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite()));
            match (it.next().flatten(), it.next().flatten()) {
                (Some(y), Some(x)) => (x.clamp(0.0, 30.0), y.clamp(0.0, 30.0)),
                _ => (6.0, 4.0),
            }
        }
    }
}

/// Whether text on this colour (`#rrggbb`) should be white.
pub fn is_dark(hex: &str) -> bool {
    let Ok(n) = u32::from_str_radix(hex.trim_start_matches('#'), 16) else {
        return false;
    };
    let (r, g, b) = ((n >> 16) & 255, (n >> 8) & 255, n & 255);
    (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) < 128.0
}

/// The cells of a table laid out on a grid, taking merged cells into
/// account. Shared by the PDF and the Word copy.
pub struct TableGrid {
    pub ncols: usize,
    /// The first column of each cell, by (row, index in row).
    pub col_of: HashMap<(usize, usize), usize>,
    /// Editor widths (pixels) of each column, where set.
    pub editor_px: Vec<Option<f64>>,
    /// (row, index in row, column count, rowspan) of every cell spanning
    /// several columns.
    pub spans: Vec<(usize, usize, usize, usize)>,
    /// How many leading rows are header rows.
    pub header_rows: usize,
}

impl TableGrid {
    pub fn new(table: &Value) -> TableGrid {
        let rows = children(table);
        let mut occupied: Vec<Vec<bool>> = Vec::new();
        let mut ncols = 0;
        let mut widths: Vec<Option<f64>> = Vec::new();
        let mut spans = Vec::new();
        let mut col_of = HashMap::new();
        for (r, row) in rows.iter().enumerate() {
            let mut c = 0;
            for (idx, cell) in children(row).iter().enumerate() {
                while occupied
                    .get(r)
                    .and_then(|o| o.get(c))
                    .copied()
                    .unwrap_or(false)
                {
                    c += 1;
                }
                col_of.insert((r, idx), c);
                let colspan = cell["attrs"]["colspan"].as_u64().unwrap_or(1).max(1) as usize;
                let rowspan = cell["attrs"]["rowspan"].as_u64().unwrap_or(1).max(1) as usize;
                if colspan > 1 {
                    spans.push((r, idx, colspan, rowspan));
                }
                for dr in 0..rowspan {
                    for dc in 0..colspan {
                        let (rr, cc) = (r + dr, c + dc);
                        if occupied.len() <= rr {
                            occupied.resize(rr + 1, Vec::new());
                        }
                        if occupied[rr].len() <= cc {
                            occupied[rr].resize(cc + 1, false);
                        }
                        occupied[rr][cc] = true;
                    }
                }
                // Column widths (pixels from the editor), one per spanned column.
                if let Some(ws) = cell["attrs"]["colwidth"].as_array() {
                    for (i, w) in ws.iter().enumerate() {
                        if widths.len() <= c + i {
                            widths.resize(c + i + 1, None);
                        }
                        if widths[c + i].is_none() {
                            widths[c + i] = w.as_f64().filter(|w| *w > 0.0);
                        }
                    }
                }
                c += colspan;
            }
            ncols = ncols.max(occupied.get(r).map_or(c, |o| o.len()).max(c));
        }
        let ncols = ncols.max(1);
        widths.resize(ncols, None);
        let header_rows = rows
            .iter()
            .take_while(|row| {
                let cells = children(row);
                !cells.is_empty() && cells.iter().all(|c| node_type(c) == "tableHeader")
            })
            .count();
        TableGrid {
            ncols,
            col_of,
            editor_px: widths,
            spans,
            header_rows,
        }
    }

    /// The longest word of each column, in its header and in its body
    /// (cells spanning several columns don't count): what a column can't
    /// get narrower than.
    pub fn longest_words(&self, table: &Value) -> Vec<(String, String)> {
        let mut words = vec![(String::new(), String::new()); self.ncols];
        for (r, row) in children(table).iter().enumerate() {
            for (idx, cell) in children(row).iter().enumerate() {
                if cell["attrs"]["colspan"].as_u64().unwrap_or(1) > 1 {
                    continue;
                }
                let Some(&c) = self.col_of.get(&(r, idx)) else {
                    continue;
                };
                for word in words_of(&plain_text(cell))
                    .iter()
                    .flat_map(|w| word_pieces(w))
                {
                    let Some((head, body)) = words.get_mut(c) else {
                        continue;
                    };
                    let slot = if r < self.header_rows { head } else { body };
                    if word.chars().count() > slot.chars().count() {
                        *slot = word.to_string();
                    }
                }
            }
        }
        words
    }

    /// The longest word of each cell spanning several columns: (first
    /// column, column count, whether it is a header, word). The columns
    /// under it must have room for it together.
    pub fn spanning_words(&self, table: &Value) -> Vec<(usize, usize, bool, String)> {
        self.spans
            .iter()
            .filter_map(|&(r, idx, n, _)| {
                let c = *self.col_of.get(&(r, idx))?;
                let cell = children(children(table).get(r)?).get(idx)?;
                let words = words_of(&plain_text(cell));
                let word = words
                    .iter()
                    .flat_map(|w| word_pieces(w))
                    .max_by_key(|w| w.chars().count())?;
                (!word.is_empty()).then(|| (c, n, r < self.header_rows, word.to_string()))
            })
            .collect()
    }

    /// How much room each column's text wants, as weights: the longest
    /// line of body text (up to a point), but at least its longest word.
    /// Cells spanning several columns count by their longest word.
    pub fn content_weights(&self, table: &Value) -> Vec<f64> {
        let mut weights = vec![3.0_f64; self.ncols];
        for (r, row) in children(table).iter().enumerate() {
            for (idx, cell) in children(row).iter().enumerate() {
                if cell["attrs"]["colspan"].as_u64().unwrap_or(1) > 1 {
                    continue;
                }
                let Some(&c) = self.col_of.get(&(r, idx)) else {
                    continue;
                };
                let text = plain_text(cell);
                let len = text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
                let word = text
                    .split_whitespace()
                    .map(|w| w.chars().count())
                    .max()
                    .unwrap_or(0) as f64;
                // Header text wraps happily; body text sets the width.
                let want = if r < self.header_rows {
                    word
                } else {
                    len.min(24.0).max(word)
                };
                if c < weights.len() {
                    weights[c] = weights[c].max(want);
                }
            }
        }
        for (c, n, _, word) in self.spanning_words(table) {
            let end = (c + n).min(weights.len());
            if c < end {
                fill_up(&mut weights[c..end], word.chars().count() as f64);
            }
        }
        weights
    }
}

/// Raises the smallest of `widths` until they add up to `need`.
fn fill_up(widths: &mut [f64], need: f64) {
    let mut sorted = widths.to_vec();
    sorted.sort_by(f64::total_cmp);
    // The `k` smallest are raised to one level, the others stay.
    for k in (1..=sorted.len()).rev() {
        let level = (need - sorted[k..].iter().sum::<f64>()) / k as f64;
        if level >= sorted[k - 1] {
            widths.iter_mut().for_each(|w| *w = w.max(level));
            return;
        }
    }
}

/// Parts of a word a line may break between: after a hyphen that joins
/// letters ("person-" "years"), but not inside numbers ("0.40-1.78").
fn word_pieces(word: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let chars: Vec<(usize, char)> = word.char_indices().collect();
    for i in 1..chars.len().saturating_sub(1) {
        let (at, c) = chars[i];
        if c == '-' && chars[i - 1].1.is_alphabetic() && chars[i + 1].1.is_alphabetic() {
            out.push(&word[start..at + 1]);
            start = at + 1;
        }
    }
    out.push(&word[start..]);
    out
}

/// Builds a Typst `table(...)` expression (no leading `#`).
///
/// Merged cells become `table.cell(colspan:, rowspan:)`, leading rows of
/// header cells become `table.header(...)`, and column widths come from
/// Table → Design…, from dragging in the editor (proportional `fr`), or
/// from how much text each column holds.
fn table_code_with(table: &Value, attrs: &Value, look: &TableLook, full_width: bool) -> String {
    let rows = children(table);
    let grid = TableGrid::new(table);
    let ncols = grid.ncols;
    let header_rows = grid.header_rows;
    let widths = &grid.editor_px;

    let custom = custom_widths(attrs, widths);
    let columns = if let Some(custom) = &custom {
        let parts: Vec<String> = custom
            .iter()
            .map(|w| match w {
                ColWidth::Auto => "auto".to_string(),
                ColWidth::Cm(v) => format!("{}cm", fmt_num(*v)),
                ColWidth::Percent(v) => format!("{}%", fmt_num(*v)),
                ColWidth::Fr(v) => format!("{}fr", fmt_num(*v)),
            })
            .collect();
        format!("({},)", parts.join(", "))
    } else if widths.iter().all(Option::is_some) {
        let parts: Vec<String> = widths
            .iter()
            .map(|w| format!("{:.0}fr", w.unwrap()))
            .collect();
        format!("({},)", parts.join(", "))
    } else if full_width {
        // Each column as wide as its text needs; the table is then
        // stretched to the full width (below).
        format!("({},)", vec!["auto"; ncols].join(", "))
    } else {
        ncols.to_string()
    };

    let lines = look.lines;
    let ink = look
        .border
        .as_deref()
        .and_then(css_color)
        .unwrap_or_else(|| "black".into());
    let hline = |w: f64| format!("table.hline(stroke: {}pt + {ink})", fmt_num(w));
    // Booktabs "cmidrule": a short rule under each header cell that spans
    // columns and has header rows below it, trimmed at both ends so rules of
    // neighbouring spans don't run together. It is placed, so it never
    // changes column widths; it matches the cell inset.
    let midrule = |r: usize, idx: usize| {
        lines.head > 0.0
            && lines.cols == 0.0
            && grid
                .spans
                .iter()
                .any(|&(sr, si, _, rs)| sr == r && si == idx && r + rs < header_rows)
    };
    let (inset_x, inset_y) = look.inset;
    let stretch = full_width;
    // Contents of cells in one column, for measuring their widths: (column, content).
    let measured: RefCell<Vec<(usize, String)>> = RefCell::new(Vec::new());
    // Body cells spanning some of the columns: (column, column count, content).
    let measured_spans: RefCell<Vec<(usize, usize, String)>> = RefCell::new(Vec::new());
    let valign = look.valign;
    let cell_code = |r: usize, idx: usize, cell: &Value| -> String {
        let mut content = String::new();
        write_blocks(&mut content, children(cell), 0);
        let mut content = content.trim().to_string();
        let header = r < header_rows;
        let col = grid.col_of.get(&(r, idx)).copied().unwrap_or(0);
        if midrule(r, idx) {
            // `ix` is the cell's horizontal inset (see below).
            let _ = write!(
                content,
                "#place(bottom + left, dx: -(ix - 2pt), dy: {y}pt, line(length: 100% + 2 * (ix - 2pt), stroke: 0.4pt + {ink}));",
                y = fmt_num(inset_y),
            );
        }
        let mut text_args = Vec::new();
        if header {
            if look.header_bold {
                text_args.push("weight: \"bold\"".to_string());
            }
            if look.header_italic {
                text_args.push("style: \"italic\"".to_string());
            }
            if let Some(s) = &look.header_size {
                text_args.push(format!("size: {s}"));
            }
        } else if col == 0 && look.first_col_bold {
            text_args.push("weight: \"bold\"".to_string());
        }
        let mut args = Vec::new();
        let colspan = cell["attrs"]["colspan"].as_u64().unwrap_or(1);
        let rowspan = cell["attrs"]["rowspan"].as_u64().unwrap_or(1);
        if colspan > 1 {
            args.push(format!("colspan: {colspan}"));
        }
        if rowspan > 1 {
            args.push(format!("rowspan: {rowspan}"));
        }
        let own_align = match cell["attrs"]["align"].as_str() {
            Some("center") => Some("center"),
            Some("right") => Some("right"),
            Some("left") => Some("left"),
            _ => None,
        };
        let align = own_align.or(if header {
            look.header_align
        } else if look.numbers.is_some() && looks_numeric(&plain_text(cell)) {
            look.numbers
        } else {
            None
        });
        if let Some(a) = align {
            args.push(format!("align: {a} + {valign}"));
        }
        // A cell's own fill; dark fills (also a dark header row) get white text.
        let own = cell["attrs"]["background"]
            .as_str()
            .filter(|c| css_color(c).is_some());
        if let Some(c) = own {
            args.push(format!("fill: {}", css_color(c).unwrap()));
        }
        let fill = own.or(if header {
            look.header_fill.as_deref()
        } else {
            None
        });
        if fill.is_some_and(is_dark) {
            text_args.push("fill: white".to_string());
        }
        if !text_args.is_empty() {
            content = format!("#set text({});{content}", text_args.join(", "));
        }
        // Body text sets how wide a column would like to be; header text
        // wraps well, so it only counts by its longest word.
        if colspan == 1 && !header {
            measured.borrow_mut().push((col, content.clone()));
        } else if !header && (colspan as usize) < ncols {
            // (A row that is one cell across the whole table may wrap.)
            let span = (col, colspan as usize, content.clone());
            measured_spans.borrow_mut().push(span);
        }
        if args.is_empty() {
            format!("[{content}]")
        } else {
            format!("table.cell({})[{content}]", args.join(", "))
        }
    };
    let row_code = |r: usize, row: &Value| -> String {
        children(row)
            .iter()
            .enumerate()
            .map(|(i, c)| cell_code(r, i, c))
            .collect::<Vec<_>>()
            .join(", ")
    };
    // A line under one row, set on the row (Table tab → Line below).
    let row_line = |row: &Value| line_width(&row["attrs"]["lineBelow"]).filter(|w| *w > 0.0);

    let mut items: Vec<String> = Vec::new();
    let mut header_items: Vec<String> = Vec::new();
    {
        let target = if header_rows > 0 {
            &mut header_items
        } else {
            &mut items
        };
        if lines.top > 0.0 {
            target.push(hline(lines.top));
        }
    }
    for (r, row) in rows.iter().enumerate().take(header_rows) {
        header_items.push(row_code(r, row));
        if r + 1 < header_rows
            && let Some(w) = row_line(row).or((lines.rows > 0.0).then_some(lines.rows))
        {
            header_items.push(hline(w));
        }
    }
    if header_rows > 0 {
        if lines.head > 0.0 {
            header_items.push(hline(lines.head));
        }
        let repeat = if look.repeat_header {
            ""
        } else {
            "repeat: false, "
        };
        items.push(format!(
            "table.header({repeat}{})",
            header_items.join(",\n    ")
        ));
    }
    let last = rows.len().saturating_sub(1);
    for (r, row) in rows.iter().enumerate().skip(header_rows) {
        items.push(row_code(r, row));
        if r < last
            && let Some(w) = row_line(row).or((lines.rows > 0.0).then_some(lines.rows))
        {
            items.push(hline(w));
        }
    }
    if lines.bottom > 0.0 {
        items.push(hline(lines.bottom));
    }
    let vline = |x: usize, w: f64| format!("table.vline(x: {x}, stroke: {}pt + {ink})", fmt_num(w));
    if lines.cols > 0.0 {
        for x in 1..ncols {
            items.push(vline(x, lines.cols));
        }
    }
    if lines.frame > 0.0 {
        items.push(vline(0, lines.frame));
        items.push(vline(ncols, lines.frame));
    }

    // Header row colour, then stripes on every other body row.
    let header_fill = look.header_fill.as_deref().and_then(css_color);
    let stripe = look.striped.then(|| {
        look.stripe_fill
            .as_deref()
            .and_then(css_color)
            .unwrap_or_else(|| "luma(240)".into())
    });
    let fill = match (&header_fill, &stripe) {
        (None, None) => String::new(),
        (h, st) => {
            let h = h
                .as_deref()
                .map(|h| format!("if y < {header_rows} {{ {h} }} else "))
                .unwrap_or_default();
            let st = st
                .as_deref()
                .map(|c| format!("if y >= {header_rows} and calc.odd(y - {header_rows}) {{ {c} }}"))
                .unwrap_or_else(|| "{ none }".into());
            format!("\n  fill: (_, y) => {h}{st},")
        }
    };
    // The table as a function of the horizontal cell inset `ix` and the
    // column widths.
    // Dragged in the editor: proportional widths, as dragged.
    let fixed = custom.is_none() && widths.iter().all(Option::is_some);
    // Set in Table → Design…: lengths, shares and parts of the rest stay as
    // set; `auto` columns are fitted to their text in the room left.
    let spec = match &custom {
        Some(custom) => custom
            .iter()
            .map(|w| match w {
                ColWidth::Auto => "auto".to_string(),
                ColWidth::Cm(v) => format!("{}cm", fmt_num(*v)),
                ColWidth::Percent(v) => format!("{}%", fmt_num(*v)),
                ColWidth::Fr(v) => format!("{}fr", fmt_num(*v)),
            })
            .collect::<Vec<_>>()
            .join(", "),
        None => vec!["auto"; ncols].join(", "),
    };
    let table_fn = format!(
        "let t(ix, cols) = table(\n  columns: cols,\n  stroke: none,\n  inset: (x: ix, y: {}pt),\n  align: left + {valign},{fill}\n  {},\n)",
        fmt_num(inset_y),
        items.join(",\n  ")
    );
    let x = format!("{}pt", fmt_num(inset_x));
    let place = if fixed {
        format!("t({x}, {columns})")
    } else {
        // Column widths worked out the way browsers do it, from what the
        // text in each column needs: `nat` (its longest line) and `low`
        // (its longest word; a column can't be narrower). Only `auto`
        // columns are fitted; the others keep the width set for them.
        // - Everything fits on one line: each column as wide as its text,
        //   plus (full width) an equal share of the room left.
        // - Otherwise each column gets its minimum, and the room left is
        //   shared in proportion to how much more each would like.
        // - Even the minimums don't fit: less padding (2pt), then (unless
        //   turned off) smaller text, down to 60%.
        let cells: Vec<String> = measured
            .borrow()
            .iter()
            .map(|(c, content)| format!("({c}, [{content}])"))
            .collect();
        // Words are measured in their own style (a bold header is wider).
        let mut head_style = Vec::new();
        if look.header_bold {
            head_style.push("weight: \"bold\"".to_string());
        }
        if look.header_italic {
            head_style.push("style: \"italic\"".to_string());
        }
        if let Some(size) = &look.header_size {
            head_style.push(format!("size: {size}"));
        }
        let styled = |style: &[String], w: &str| {
            if style.is_empty() {
                format!("[{}]", escape(w))
            } else {
                format!("[#set text({});{}]", style.join(", "), escape(w))
            }
        };
        let bold = ["weight: \"bold\"".to_string()];
        let mut words: Vec<String> = Vec::new();
        for (c, (head, body)) in grid.longest_words(table).iter().enumerate() {
            if !head.is_empty() {
                words.push(format!("({c}, {})", styled(&head_style, head)));
            }
            if !body.is_empty() {
                let style: &[String] = if c == 0 && look.first_col_bold {
                    &bold
                } else {
                    &[]
                };
                words.push(format!("({c}, {})", styled(style, body)));
            }
        }
        // The same for cells spanning several columns: (column, column
        // count, content), what they need and what they would like.
        let mut span_words: Vec<String> = Vec::new();
        for (c, n, head, word) in grid.spanning_words(table) {
            let style: &[String] = if head {
                &head_style
            } else if c == 0 && look.first_col_bold {
                &bold
            } else {
                &[]
            };
            span_words.push(format!("({c}, {n}, {}),", styled(style, &word)));
        }
        let span_cells: Vec<String> = measured_spans
            .borrow()
            .iter()
            .map(|(c, n, content)| format!("({c}, {n}, [{content}]),"))
            .collect();
        let shrink = if look.shrink {
            "if minimum > size.width { return text(size: calc.max(0.6, 0.98 * size.width / minimum) * 1em, context { let (cols, _) = fit(2pt, true); t(2pt, cols) }) }; "
        } else {
            ""
        };
        format!(
            "let cells = ({cells}); let words = ({words}); layout(size => {{
    let spec = ({spec},)
    let fit(ix, squeeze) = {{
      let nat = (2 * ix,) * {ncols}
      let low = (2 * ix,) * {ncols}
      for (c, body) in cells {{ nat.at(c) = calc.max(nat.at(c), measure(body).width + 2 * ix) }}
      for (c, body) in words {{ low.at(c) = calc.max(low.at(c), measure(body).width + 2 * ix) }}
      // Columns under a cell spanning them have room for it together: the
      // narrowest are widened, all to the same width.
      let given = spec.map(s => if type(s) == length {{ s }} else if type(s) == ratio {{ s * size.width }} else {{ 0pt }})
      let fill-up(widths, spans) = {{
        for (c, n, body) in spans {{
          let under = range(c, c + n)
          if under.any(i => type(spec.at(i)) == fraction) {{ continue }}
          let free = under.filter(i => spec.at(i) == auto)
          let need = measure(body).width + 2 * ix - under.map(i => given.at(i)).sum(default: 0pt)
          let sorted = free.map(i => widths.at(i)).sorted()
          for k in range(free.len(), 0, step: -1) {{
            let level = (need - sorted.slice(k).sum(default: 0pt)) / k
            if level >= sorted.at(k - 1) {{
              for i in free {{ widths.at(i) = calc.max(widths.at(i), level) }}
              break
            }}
          }}
        }}
        widths
      }}
      low = fill-up(low, ({span_words}))
      nat = nat.zip(low).map(((n, l)) => calc.max(n, l))
      nat = fill-up(nat, ({span_cells}))
      // Room taken by columns with a set width; parts of the rest (fr)
      // only get what the fitted columns leave.
      let fitted = range({ncols}).filter(i => spec.at(i) == auto)
      let has-fr = spec.any(s => type(s) == fraction)
      let sn = fitted.map(i => nat.at(i)).sum(default: 0pt)
      let sl = fitted.map(i => low.at(i)).sum(default: 0pt)
      let minimum = sl + given.sum()
      // Last resort: set widths that leave no room for the rest are
      // narrowed together, but never below their own longest word.
      if squeeze and given.sum() > 0pt and minimum > size.width {{
        let k = calc.max(0.0, (size.width - sl) / given.sum())
        given = range({ncols}).map(i => if given.at(i) > 0pt {{ calc.max(given.at(i) * k, low.at(i)) }} else {{ 0pt }})
      }}
      let room = size.width - given.sum()
      let width = i => if sn <= room {{
        nat.at(i) + if has-fr {{ 0pt }} else {{ {grow} }}
      }} else if sl < room {{
        low.at(i) + (nat.at(i) - low.at(i)) * ((room - sl) / (sn - sl))
      }} else {{ low.at(i) }}
      let cols = range({ncols}).map(i => if spec.at(i) == auto {{ width(i) }} else if type(spec.at(i)) == fraction {{ spec.at(i) }} else {{ given.at(i) }})
      (cols, minimum)
    }}
    let ix = {x}
    let (cols, minimum) = fit(ix, false)
    if minimum > size.width {{ ix = 2pt; (cols, minimum) = fit(ix, false) }}
    {shrink}if minimum > size.width {{ (cols, minimum) = fit(ix, true) }}
    t(ix, cols)
  }})",
            cells = cells.join(", ") + if cells.len() == 1 { "," } else { "" },
            words = words.join(", ") + if words.len() == 1 { "," } else { "" },
            span_words = span_words.join(" "),
            span_cells = span_cells.join(" "),
            grow = if stretch {
                "(room - sn) / fitted.len()".to_string()
            } else {
                "0pt".to_string()
            },
        )
    };
    // Words in table cells are never split (unless asked) and lines are
    // never stretched: cells are narrow, so both look bad there.
    let mut text_args = vec![format!("hyphenate: {}", look.hyphenate)];
    if let Some(size) = &look.size {
        text_args.push(format!("size: {size}"));
    }
    if let Some(font) = &look.font {
        text_args.push(format!(
            "font: ({}, \"New Computer Modern\")",
            string_literal(font)
        ));
    }
    format!(
        "{{ set par(justify: false, first-line-indent: 0pt); set text({}); {table_fn}; {place} }}",
        text_args.join(", ")
    )
}

/// The document as it reads with every tracked change accepted: text and
/// inline items marked as deleted are left out (insertions stay).
pub fn with_changes_accepted(node: &Value) -> Value {
    let deleted = |n: &Value| {
        n["marks"]
            .as_array()
            .is_some_and(|m| m.iter().any(|m| m["type"] == "deletion"))
    };
    let mut out = node.clone();
    if let Some(content) = node["content"].as_array() {
        out["content"] = Value::Array(
            content
                .iter()
                .filter(|n| !deleted(n))
                .map(with_changes_accepted)
                .collect(),
        );
    }
    out
}

/// Converts inline content (text with formatting, line breaks) to Typst
/// markup. Formatting uses function calls (`#strong[..];`) instead of `*..*`
/// so it also works in the middle of a word; the `;` ends the call so the
/// following text can never be read as part of it.
fn inline(nodes: &[Value]) -> String {
    let mut out = String::new();
    for node in nodes {
        match node_type(node) {
            "text" => {
                let text = node["text"].as_str().unwrap_or("");
                let marks = node["marks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
                out.push_str(&apply_marks(text, marks));
            }
            "hardBreak" => out.push_str("#linebreak();"),
            "citation" => out.push_str(&citation(node)),
            "mathInline" => {
                let math = node["attrs"]["math"].as_str().unwrap_or("");
                if math_ok(node) {
                    let _ = write!(out, "${}$", math_source(math));
                } else if !math.trim().is_empty() {
                    out.push_str(BROKEN_MATH);
                }
            }
            "footnote" => {
                let text = node["attrs"]["text"].as_str().unwrap_or("").trim();
                if !text.is_empty() {
                    let _ = write!(out, "#footnote[{}];", escape(text));
                }
            }
            "crossRef" => {
                let target = node["attrs"]["target"].as_str().unwrap_or("");
                let ok = CTX.with(|c| c.borrow().targets.contains(target));
                let unnumbered = CTX.with(|c| {
                    let c = c.borrow();
                    c.numbered
                        .get(target)
                        .filter(|t| t.kind == Kind::Heading && t.number.is_empty())
                        .map(|t| t.text.clone())
                });
                if let (true, Some(text)) = (ok, unnumbered) {
                    // Headings without a number are referred to by name.
                    let _ = write!(
                        out,
                        "#link(label({}))[“{}”];",
                        string_literal(target),
                        escape(&text)
                    );
                } else if let (true, Some(name)) = (ok, special_name(target)) {
                    let _ = write!(
                        out,
                        "#link(label({}))[{}];",
                        string_literal(target),
                        escape(&name).replace(' ', "~")
                    );
                } else if ok {
                    // "Figur 1" in Danish text, whatever language the
                    // figure is in.
                    let here = lang();
                    let word = CTX.with(|c| {
                        c.borrow()
                            .numbered
                            .get(target)
                            .filter(|t| t.lang != here)
                            .map(|t| t.word(&here))
                    });
                    let supplement = word
                        .map(|w| format!(", supplement: [{w}]"))
                        .unwrap_or_default();
                    let _ = write!(out, "#ref(label({}){supplement});", string_literal(target));
                    // A panel of a figure: "Figure 2B".
                    if let Some(p) = node["attrs"]["panel"].as_str().filter(|p| {
                        !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_alphabetic())
                    }) {
                        out.push_str(p);
                    }
                } else {
                    // Like LaTeX: a reference to something deleted shows ??.
                    out.push_str("#strong[??];");
                }
            }
            _ => out.push_str(&escape(&plain_text(node))),
        }
    }
    out
}

/// How to refer to a heading or equation in the supplement or appendices
/// ("Appendix A", "Section S1.2", "Equation S1"). Typst would print
/// "Section Appendix A." and "Equation (S1)".
fn special_name(label: &str) -> Option<String> {
    let here = lang();
    CTX.with(|c| {
        c.borrow()
            .numbered
            .get(label)
            .filter(|t| {
                matches!(t.kind, Kind::Heading | Kind::Equation)
                    && t.part != Part::Main
                    && !t.number.is_empty()
            })
            .map(|t| t.name(&here).replace(['(', ')'], ""))
    })
}

/// One citation, possibly of several works: `#cite(..);#cite(..);`. Typst
/// groups adjacent citations, so numbered styles print [1, 2].
fn citation(node: &Value) -> String {
    let attrs = &node["attrs"];
    let keys: Vec<&str> = attrs["keys"]
        .as_array()
        .map(|k| k.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let form = match attrs["form"].as_str() {
        Some("prose") => Some("prose"),
        Some("year") => Some("year"),
        Some("author") => Some("author"),
        _ => None,
    };
    let supplement = attrs["supplement"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let known = CTX.with(|c| c.borrow().bib_keys.clone());
    let mut out = String::new();
    for (i, key) in keys.iter().enumerate() {
        let valid = known.as_ref().is_some_and(|k| k.contains(*key));
        if !valid {
            let _ = write!(out, "#strong[\\[?{}\\]];", escape(key));
            continue;
        }
        CTX.with(|c| c.borrow_mut().cited = true);
        let mut args = vec![format!("label({})", string_literal(key))];
        if let Some(f) = form {
            args.push(format!("form: {}", string_literal(f)));
        }
        if let (Some(s), true) = (supplement, i + 1 == keys.len()) {
            args.push(format!("supplement: [{}]", escape(s)));
        }
        let _ = write!(out, "#cite({});", args.join(", "));
    }
    out
}

fn apply_marks(text: &str, marks: &[Value]) -> String {
    // Inline code is shown literally, so it is not escaped as markup.
    if marks.iter().any(|m| node_type(m) == "code") {
        return format!("#raw({});", string_literal(text));
    }
    let mut s = escape(text);
    for mark in marks {
        s = match node_type(mark) {
            "bold" => format!("#strong[{s}];"),
            "italic" => format!("#emph[{s}];"),
            "underline" => format!("#underline[{s}];"),
            "strike" => format!("#strike[{s}];"),
            "subscript" => format!("#sub[{s}];"),
            "superscript" => format!("#super[{s}];"),
            "link" => match mark["attrs"]["href"].as_str() {
                // A place in the document: a heading, figure, table or box.
                Some(href) if href.starts_with('#') => {
                    let target = &href[1..];
                    let ok =
                        is_safe_label(target) && CTX.with(|c| c.borrow().targets.contains(target));
                    if ok {
                        link_look(
                            format!("#link(label({}))[{s}];", string_literal(target)),
                            marks,
                        )
                    } else {
                        s
                    }
                }
                // Typst stops at an empty or very long address, and with it
                // the whole document: those are plain text.
                Some(href) if !href.trim().is_empty() && href.len() <= 8000 => {
                    link_look(format!("#link({})[{s}];", string_literal(href)), marks)
                }
                _ => s,
            },
            "textStyle" => {
                let a = &mark["attrs"];
                let mut args = vec![];
                if let Some(f) = a["font"].as_str().map(str::trim).filter(|f| !f.is_empty()) {
                    // The document font stays as a fallback for missing letters.
                    args.push(format!(
                        "font: ({}, \"New Computer Modern\")",
                        string_literal(&f.chars().take(80).collect::<String>())
                    ));
                }
                if let Some(size) = a["size"].as_f64().filter(|v| v.is_finite()) {
                    args.push(format!(
                        "size: {}pt",
                        (size.clamp(4.0, 96.0) * 10.0).round() / 10.0
                    ));
                }
                if let Some(c) = a["color"].as_str().and_then(css_color) {
                    args.push(format!("fill: {c}"));
                }
                if args.is_empty() {
                    s
                } else {
                    format!("#text({})[{s}];", args.join(", "))
                }
            }
            "highlight" => {
                let fill = mark["attrs"]["color"]
                    .as_str()
                    .and_then(css_color)
                    .unwrap_or_else(|| "rgb(\"#fff1a8\")".into());
                format!("#highlight(fill: {fill})[{s}];")
            }
            _ => s,
        };
    }
    s
}

/// A link as it looks in the editor and in the Word copy: blue and
/// underlined. A colour chosen for the words is kept.
fn link_look(link: String, marks: &[Value]) -> String {
    let mut s = link;
    if !marks.iter().any(|m| node_type(m) == "underline") {
        s = format!("#underline[{s}];");
    }
    let coloured = marks.iter().any(|m| {
        node_type(m) == "textStyle" && m["attrs"]["color"].as_str().and_then(css_color).is_some()
    });
    if !coloured {
        s = format!("#text(fill: rgb(\"#0563c1\"))[{s}];");
    }
    s
}

/// A colour from the editor ("#a1b2c3") as Typst code, or None if it is
/// not a plain hex colour.
pub fn css_color(c: &str) -> Option<String> {
    let c = c.trim();
    let hex = c.strip_prefix('#')?;
    let ok = (hex.len() == 6 || hex.len() == 3) && hex.chars().all(|x| x.is_ascii_hexdigit());
    ok.then(|| format!("rgb(\"#{hex}\")"))
}

/// Typst math as typed in the equation dialog, made safe to put between
/// `$ … $`: a `$` cannot end the equation early.
pub fn math_source(math: &str) -> String {
    let mut out = String::with_capacity(math.len());
    let mut escaped = false;
    for c in math.chars() {
        if c == '$' && !escaped {
            out.push_str("\\$");
        } else if c == '\n' || c == '\r' {
            out.push(' ');
        } else {
            out.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    out.trim().to_string()
}

fn math_ok(node: &Value) -> bool {
    node["attrs"]["valid"].as_bool() != Some(false)
        && !node["attrs"]["math"]
            .as_str()
            .unwrap_or("")
            .trim()
            .is_empty()
}

/// Escapes text so Typst shows it exactly as typed. Typst's typography still
/// applies: straight quotes become curly and `--` becomes a dash.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let next = chars.get(i + 1).copied();
        let needs_escape = match c {
            '\\' | '#' | '$' | '*' | '_' | '`' | '@' | '<' | '>' | '[' | ']' | '~' => true,
            // `//` and `/*` start comments.
            '/' => {
                matches!(next, Some('/') | Some('*')) || chars.get(i.wrapping_sub(1)) == Some(&'/')
            }
            _ => false,
        };
        if needs_escape {
            out.push('\\');
        }
        // A space inside a number ("12 000") never breaks the line.
        if c == ' '
            && i > 0
            && chars[i - 1].is_ascii_digit()
            && next.is_some_and(|n| n.is_ascii_digit())
        {
            out.push('~');
            continue;
        }
        out.push(c);
    }
    out
}

/// Words a line may break between: a space inside a number ("12 000")
/// does not count, as the PDF never breaks there.
fn words_of(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let in_number = c == ' '
            && i > 0
            && chars[i - 1].is_ascii_digit()
            && chars.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        if c.is_whitespace() && !in_number {
            if !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Text at the start of a line could be read as a heading, list or term
/// (`= `, `- `, `+ `, `/ `, `1. `); escape the first character if so.
fn guard_line_start(text: &str) -> String {
    let trimmed = text.trim_start();
    let first = trimmed.chars().next();
    let starts_numbered = {
        let digits: String = trimmed.chars().take_while(|c| c.is_ascii_digit()).collect();
        !digits.is_empty() && trimmed[digits.len()..].starts_with('.')
    };
    if matches!(first, Some('=') | Some('-') | Some('+') | Some('/')) {
        format!("\\{trimmed}")
    } else if starts_numbered {
        // Escape the dot: "2021. The year…" must not become a numbered list.
        let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
        format!("{}\\{}", &trimmed[..digits], &trimmed[digits..])
    } else {
        trimmed.to_string()
    }
}

/// Marks where a user-placed bibliography goes; replaced at the end, once
/// it is known whether anything was cited.
const BIB_PLACEHOLDER: &str = "/*scrift:bibliography*/";

/// A Typst string literal with everything escaped.
pub fn string_literal(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn is_safe_length(w: &str) -> bool {
    let num_end = w
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(w.len());
    num_end > 0 && matches!(&w[num_end..], "%" | "cm" | "mm" | "pt" | "in" | "em")
}

fn is_safe_label(l: &str) -> bool {
    !l.is_empty()
        && l.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
}

fn node_type(v: &Value) -> &str {
    v["type"].as_str().unwrap_or("")
}

fn children(v: &Value) -> &[Value] {
    v["content"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn plain_text(v: &Value) -> String {
    if let Some(t) = v["text"].as_str() {
        return t.to_string();
    }
    let mut s = String::new();
    for (i, c) in children(v).iter().enumerate() {
        let is_block = c["content"].is_array() && node_type(c) != "text";
        if i > 0 && is_block {
            s.push('\n');
        }
        if node_type(c) == "hardBreak" {
            s.push('\n');
        }
        s.push_str(&plain_text(c));
    }
    s
}

/// A number as Typst wants it: 12, 1.5 (no trailing zeros).
pub(crate) fn fmt_num(v: f64) -> String {
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn paragraph_align(attrs: &Value) -> Option<&str> {
    attrs["textAlign"]
        .as_str()
        .filter(|a| ["left", "center", "right", "justify"].contains(a))
}

/// A paragraph with its own settings from Home → Paragraph (alignment, line
/// spacing, space above and below, no first-line indent), or `None` when it
/// has none and follows the document's styles.
fn styled_paragraph(attrs: &Value, text: &str) -> Option<String> {
    let align = paragraph_align(attrs);
    let leading = attrs["lineHeight"]
        .as_f64()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.8, 3.0));
    let above = attrs["spaceBefore"]
        .as_f64()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 200.0));
    let below = attrs["spaceAfter"]
        .as_f64()
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(0.0, 200.0));
    let no_indent = attrs["indent"].as_bool() == Some(false);
    // Tab on the paragraph: its first line is indented, whatever the style says.
    let indent =
        attrs["indent"].as_bool() == Some(true) && !matches!(align, Some("center" | "right"));
    if align.is_none()
        && leading.is_none()
        && above.is_none()
        && below.is_none()
        && !no_indent
        && !indent
    {
        return None;
    }
    let mut args = Vec::new();
    match align {
        Some("justify") => args.push("justify: true".to_string()),
        Some(_) => args.push("justify: false".to_string()),
        None => {}
    }
    if let Some(m) = leading {
        args.push(format!(
            "leading: {}em",
            fmt_num(crate::layout::leading_em(m))
        ));
    }
    if indent {
        let cm = CTX.with(|c| c.borrow().layout.style("body").indent);
        args.push(format!(
            "first-line-indent: (amount: {}cm, all: true)",
            fmt_num(if cm > 0.0 { cm } else { 1.27 })
        ));
    } else if no_indent || matches!(align, Some("center" | "right")) {
        args.push("first-line-indent: 0pt".into());
    }
    let mut code = format!("par({})[{}]", args.join(", "), text.trim());
    if let Some(a @ ("center" | "right")) = align {
        code = format!("align({a}, {code})");
    }
    if above.is_some() || below.is_some() {
        let mut b = Vec::new();
        if let Some(v) = above {
            b.push(format!("above: {}pt", fmt_num(v)));
        }
        if let Some(v) = below {
            b.push(format!("below: {}pt", fmt_num(v)));
        }
        code = format!("block({}, {code})", b.join(", "));
    }
    Some(format!("#{code}"))
}

#[cfg(test)]
mod table_tests {
    use super::*;

    #[test]
    fn numbers_and_labels() {
        for n in [
            "12",
            "0.84 (0.40-1.78)",
            "< 0.001",
            "−2.3",
            "10000 (100%)",
            "1.2e-5",
            "–",
            "NA",
        ] {
            assert!(looks_numeric(n), "{n}");
        }
        for l in ["0 h (ref)", "4-7 h", "> 7 h", "Overall", "p < 0.05", ""] {
            assert!(!looks_numeric(l), "{l}");
        }
    }

    #[test]
    fn word_pieces_break_after_hyphens_between_letters() {
        assert_eq!(word_pieces("person-years"), vec!["person-", "years"]);
        assert_eq!(word_pieces("(0.40-1.78)"), vec!["(0.40-1.78)"]);
    }

    #[test]
    fn custom_widths_only_while_the_editor_widths_match() {
        let attrs = serde_json::json!({"colWidths": "3cm,auto,20%,1fr|113,0,124,0"});
        let px = [Some(113.0), None, Some(124.0), None];
        assert_eq!(
            custom_widths(&attrs, &px),
            Some(vec![
                ColWidth::Cm(3.0),
                ColWidth::Auto,
                ColWidth::Percent(20.0),
                ColWidth::Fr(1.0)
            ])
        );
        // A column was dragged afterwards: back to the dragged widths.
        assert_eq!(
            custom_widths(&attrs, &[Some(150.0), None, Some(124.0), None]),
            None
        );
    }

    #[test]
    fn numbers_with_spaces_stay_together() {
        assert_eq!(escape("12 000 adults, 3 912"), "12~000 adults, 3~912");
        assert_eq!(escape("Table 1 shows"), "Table 1 shows");
        assert_eq!(words_of("3 912 (32.6%)"), vec!["3 912", "(32.6%)"]);
    }
}
