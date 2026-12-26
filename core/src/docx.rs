//! Saves an editable Word copy (.docx) of a document.
//!
//! The copy is meant for co-authors and journals that work in Word: the
//! text, headings (as Word heading styles), lists, tables, figures (as
//! pictures), captions, citations and the reference list all come across
//! as ordinary Word content. It does not try to look identical to the PDF.
//! Headings keep their numbers as text, captions use Word's own caption
//! numbering (SEQ fields) and the table of contents is a real Word field,
//! so Word can update them.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use hayagriva::citationberg::{
    self, FontStyle, FontWeight, LocaleCode, VerticalAlign, taxonomy::Locator,
};
use hayagriva::{
    BibliographyDriver, BibliographyRequest, CitationItem, CitationRequest, CitePurpose, ElemChild,
    ElemChildren, Formatting, LocatorPayload, SpecificLocator, archive::ArchivedStyle,
};
use serde_json::Value;

use crate::columns;
use crate::language;
use crate::layout::{Layout, ResolvedStyle};
use crate::numbering::{self, Kind, Numbers, Part, Target};

/// What the Word copy is made from, besides the document itself.
pub struct WordOptions<'a> {
    pub lang: &'a str,
    pub layout: &'a Layout,
    /// The bibliography file and style, as for the PDF.
    pub bibliography: Option<(&'a str, &'a str)>,
    pub title: &'a str,
    /// The document's comments (comments.json); resolved ones are left out.
    pub comments: &'a [Value],
}

/// Turns an image in the document folder (PDF, SVG, PNG or JPG) into PNG
/// bytes of about the given width, plus its size in pixels.
pub type Rasterize<'a> = dyn FnMut(&str, f64) -> Result<(Vec<u8>, u32, u32), String> + 'a;

/// Builds the .docx file.
pub fn export(
    doc: &Value,
    root: &Path,
    options: &WordOptions,
    rasterize: &mut Rasterize,
) -> Result<Vec<u8>, String> {
    let mut layout = options.layout.sanitized();
    // A front page replaces the title page setting.
    if children(doc).iter().any(|b| node_type(b) == "frontPage") {
        layout.title_page = false;
    }
    let mut w = Writer::new(&layout, options.lang);
    for c in options.comments {
        if c["resolved"].as_bool() != Some(true)
            && let Some(id) = c["id"].as_str()
        {
            w.comment_data.insert(id.to_string(), c.clone());
        }
    }
    w.render_citations(doc, root, options.bibliography);
    w.targets = numbering::targets(doc, &layout, w.lang(), !w.bib_items.is_empty());
    w.find_cross_language(doc);
    let places_bibliography = has_node(doc, "bibliography");
    if has_node(doc, "abbreviationList") {
        w.abbreviations = ["en", "da"].map(|l| {
            crate::abbreviations::list(doc, &layout.abbreviations, lang_code(w.doc_da), l)
        });
    }
    w.prerender_math(doc, rasterize);

    let blocks = children(doc);
    let columns = columns::of_blocks(blocks, &layout, !w.bib_items.is_empty());
    for (i, block) in blocks.iter().enumerate() {
        let part = Part::of(block);
        // The reference list belongs to the main text, unless placed
        // elsewhere.
        if part.is_some() && !places_bibliography && !w.bib_written && !w.bib_items.is_empty() {
            w.set_columns(layout.columns);
            w.bibliography();
            w.skip_break = false;
        }
        w.set_columns(columns[i]);
        if columns::break_is_done(blocks, &columns, i) {
            continue;
        }
        match part {
            Some(part) => w.part_start(block, part),
            None => w.block(block, rasterize),
        }
    }
    // A reference list is added at the end when something is cited and
    // no place was chosen for it, as in the PDF.
    if !w.bib_written && !w.bib_items.is_empty() {
        w.set_columns(layout.columns);
        w.bibliography();
    }
    w.finish(options.title)
}

// ---- Small helpers ----

fn children(node: &Value) -> &[Value] {
    node["content"].as_array().map(Vec::as_slice).unwrap_or(&[])
}

fn node_type(node: &Value) -> &str {
    node["type"].as_str().unwrap_or("")
}

fn has_node(node: &Value, kind: &str) -> bool {
    node_type(node) == kind || children(node).iter().any(|c| has_node(c, kind))
}

/// Tells Word that these runs are in another language than the document, so
/// it checks their spelling in that one.
fn with_language(content: &str, da: bool) -> String {
    let mark = format!(r#"<w:lang w:val="{}"/>"#, language::word_tag(lang_code(da)));
    let mut out = String::with_capacity(content.len() + content.len() / 8);
    let mut rest = content;
    while let Some(i) = rest.find("<w:r>") {
        let (before, after) = rest.split_at(i + "<w:r>".len());
        out.push_str(before);
        rest = after;
        match rest.find("</w:rPr>") {
            Some(end) if rest.starts_with("<w:rPr>") => {
                out.push_str(&rest[..end]);
                out.push_str(&mark);
                rest = &rest[end..];
            }
            _ => {
                let _ = write!(out, "<w:rPr>{mark}</w:rPr>");
            }
        }
    }
    out.push_str(rest);
    out
}

fn lang_code(da: bool) -> &'static str {
    if da { "da" } else { "en" }
}

fn plain_text(node: &Value) -> String {
    if let Some(t) = node["text"].as_str() {
        return t.to_string();
    }
    children(node)
        .iter()
        .map(plain_text)
        .collect::<Vec<_>>()
        .join("")
}

/// Escapes text for XML, dropping characters XML cannot hold.
fn xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

/// Fonts bundled with Scrift are not on most PCs; Word gets a close
/// standard font instead.
fn word_font(name: &str) -> String {
    match name {
        "New Computer Modern" | "Libertinus Serif" | "Source Serif 4" => "Cambria".into(),
        "Source Sans 3" | "Libertinus Sans" => "Calibri".into(),
        "" => "Cambria".into(),
        other => other.into(),
    }
}

/// Hidden bookmarks where the supplement and the appendices start, with
/// "_title" after them around a title. They bring the marks back when the
/// Word copy is opened in Scrift.
pub const SUPPLEMENT_MARK: &str = "_scrift_supplement";
pub const APPENDIX_MARK: &str = "_scrift_appendix";
/// Kept in every copy, so Scrift knows its own.
pub const COPY_MARK: &str = "_scrift_copy";

/// Whether this `document.xml` is from a Word copy Scrift made.
pub fn made_by_scrift(document: &[u8]) -> bool {
    let mark = format!("w:name=\"{COPY_MARK}\"");
    document.windows(mark.len()).any(|w| w == mark.as_bytes())
}

const CM: f64 = 566.93; // twips per cm

#[derive(Default, Clone, Copy)]
struct RunStyle {
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    sub: bool,
    sup: bool,
    code: bool,
}

impl RunStyle {
    fn props(&self) -> String {
        let mut p = String::new();
        if self.code {
            p.push_str(r#"<w:rFonts w:ascii="Consolas" w:hAnsi="Consolas" w:cs="Consolas"/>"#);
        }
        if self.bold {
            p.push_str("<w:b/>");
        }
        if self.italic {
            p.push_str("<w:i/>");
        }
        if self.strike {
            p.push_str("<w:strike/>");
        }
        if self.underline {
            p.push_str(r#"<w:u w:val="single"/>"#);
        }
        if self.sub {
            p.push_str(r#"<w:vertAlign w:val="subscript"/>"#);
        } else if self.sup {
            p.push_str(r#"<w:vertAlign w:val="superscript"/>"#);
        }
        if p.is_empty() {
            p
        } else {
            format!("<w:rPr>{p}</w:rPr>")
        }
    }
}

/// "#a1b2c3" -> "A1B2C3" for Word; None if not a hex colour.
fn hex6(c: &str) -> Option<String> {
    let h = c.trim().strip_prefix('#')?;
    if !h.chars().all(|x| x.is_ascii_hexdigit()) {
        return None;
    }
    match h.len() {
        6 => Some(h.to_uppercase()),
        3 => Some(
            h.chars()
                .flat_map(|x| [x, x])
                .collect::<String>()
                .to_uppercase(),
        ),
        _ => None,
    }
}

/// Adds run properties (font, size, colour) to a run made by `run`.
fn with_props(run_xml: String, props: &str) -> String {
    if props.is_empty() || run_xml.is_empty() {
        return run_xml;
    }
    if run_xml.contains("<w:rPr>") {
        run_xml.replacen("<w:rPr>", &format!("<w:rPr>{props}"), 1)
    } else {
        run_xml.replacen("<w:r>", &format!("<w:r><w:rPr>{props}</w:rPr>"), 1)
    }
}

fn run(text: &str, style: RunStyle) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!(
        r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
        style.props(),
        xml(text)
    )
}

/// One list style in numbering.xml.
#[derive(Clone, PartialEq)]
enum ListKind {
    Bullet(String),
    Ordered(String),
}

struct Writer<'a> {
    layout: &'a Layout,
    /// The document is in Danish.
    doc_da: bool,
    /// What is being written is in Danish (see `language`).
    da: bool,
    body: String,
    rels: Vec<(String, String, String)>, // id, type, target (+ external flag in type)
    media: Vec<(String, Vec<u8>)>,
    /// List styles; each list gets its own w:num so numbering restarts.
    abstract_lists: Vec<ListKind>,
    nums: Vec<(usize, u64)>, // num id - 1 -> abstract index, first number
    /// What cross-references can point to, by label.
    targets: HashMap<String, Target>,
    /// Those that text in the other language refers to: their number gets a
    /// bookmark of its own.
    cross_language: HashSet<String>,
    citations: Vec<Vec<(String, RunStyle)>>,
    cite_index: usize,
    bib_items: Vec<Vec<(String, RunStyle)>>,
    bib_written: bool,
    numbers: Numbers,
    /// The list of abbreviations with English and with Danish explanations.
    abbreviations: [Vec<(String, String)>; 2],
    /// A Heading 1 has been written.
    any_chapter: bool,
    /// The text, and whether it is in Danish.
    footnotes: Vec<(String, bool)>,
    /// Inline equations rendered before writing: math -> PNG and size.
    inline_math: HashMap<String, Option<(Vec<u8>, u32, u32)>>,
    comment_data: HashMap<String, Value>,
    /// Comments written so far, in Word's numbering.
    comment_ids: Vec<String>,
    bookmark: usize,
    image_count: usize,
    /// Text sizes (half-points) of tables with their own size: a paragraph
    /// style each, "Table Text 9pt".
    table_sizes: std::collections::BTreeSet<i64>,
    /// Set right after a front page: a page break following it is dropped.
    skip_break: bool,
    /// The bookmark for the next paragraph, where a new part starts.
    part_mark: String,
    /// The next paragraph starts a new page.
    page_break_next: bool,
    /// The last id given to a tracked change.
    change_id: usize,
    /// The number of columns of the section being written.
    columns: u8,
    /// A section with another number of columns is written.
    any_section: bool,
}

impl<'a> Writer<'a> {
    fn new(layout: &'a Layout, lang: &str) -> Self {
        Writer {
            layout,
            doc_da: lang == "da",
            da: lang == "da",
            body: String::new(),
            rels: vec![],
            media: vec![],
            abstract_lists: vec![],
            nums: vec![],
            targets: HashMap::new(),
            cross_language: HashSet::new(),
            citations: vec![],
            cite_index: 0,
            bib_items: vec![],
            bib_written: false,
            numbers: Numbers::default(),
            abbreviations: Default::default(),
            any_chapter: false,
            footnotes: vec![],
            inline_math: HashMap::new(),
            comment_data: HashMap::new(),
            comment_ids: vec![],
            bookmark: 0,
            image_count: 0,
            table_sizes: Default::default(),
            skip_break: false,
            part_mark: COPY_MARK.into(),
            page_break_next: false,
            change_id: 0,
            columns: layout.columns,
            any_section: false,
        }
    }

    fn lang(&self) -> &'static str {
        lang_code(self.da)
    }

    /// Writes with `node`'s language, if it is marked with another one.
    fn in_language_of<T>(
        &mut self,
        node: &Value,
        lang: Option<&str>,
        write: impl FnOnce(&mut Self, &Value) -> T,
    ) -> (T, bool) {
        let before = self.da;
        self.da = lang.map_or(before, |l| l == "da");
        let out = write(self, node);
        let changed = self.da != before;
        self.da = before;
        (out, changed)
    }

    /// The inline content of a paragraph, heading or caption, in its own
    /// language.
    fn inline_of(&mut self, node: &Value) -> String {
        let (content, changed) =
            self.in_language_of(node, language::own(node), |w, n| w.inline(children(n)));
        if changed {
            with_language(&content, !self.da)
        } else {
            content
        }
    }

    fn word(&self, en: &'static str) -> &'static str {
        if !self.da {
            return en;
        }
        match en {
            "Contents" => "Indhold",
            "References" => "Litteratur",
            "List of Figures" => "Figurer",
            "List of Tables" => "Tabeller",
            other => other,
        }
    }

    fn rel(&mut self, kind: &str, target: &str) -> String {
        let id = format!("rId{}", self.rels.len() + 10);
        self.rels
            .push((id.clone(), kind.to_string(), target.to_string()));
        id
    }

    /// Text width in twips, for tables and pictures.
    fn text_width(&self) -> f64 {
        let page = crate::layout::paper_cm(&self.layout.paper).0 * 566.93;
        let (l, r) = self.margins_lr();
        let width = page - l - r;
        let cols = self.columns.max(1) as f64;
        (width - (cols - 1.0) * 0.6 * CM) / cols
    }

    fn margins_lr(&self) -> (f64, f64) {
        match self.layout.margins.as_str() {
            "narrow" => (1.8 * CM, 1.8 * CM),
            "wide" => (3.2 * CM, 2.6 * CM),
            _ => (2.5 * CM, 2.5 * CM),
        }
    }

    // ---- Numbers for cross-references ----

    /// Finds the labels that text in the other language refers to.
    fn find_cross_language(&mut self, doc: &Value) {
        fn walk(w: &mut Writer, node: &Value, lang: &str) {
            let lang = language::own(node).unwrap_or(lang);
            if node_type(node) == "crossRef"
                && let Some(label) = node["attrs"]["target"].as_str()
                && w.targets.get(label).is_some_and(|t| t.lang != lang)
            {
                w.cross_language.insert(label.to_string());
            }
            for c in children(node) {
                walk(w, c, lang);
            }
        }
        let lang = self.lang();
        walk(self, doc, lang);
    }

    // ---- Citations, rendered with the document's citation style ----

    fn render_citations(&mut self, doc: &Value, root: &Path, bib: Option<(&str, &str)>) {
        let Some((file, style_name)) = bib else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(root.join(file)) else {
            return;
        };
        let Ok(library) = hayagriva::io::from_biblatex_str(&text) else {
            return;
        };
        let style = if style_name.ends_with(".csl") {
            std::fs::read_to_string(root.join(style_name))
                .ok()
                .and_then(|x| citationberg::IndependentStyle::from_xml(&x).ok())
        } else {
            match ArchivedStyle::by_name(style_name).map(ArchivedStyle::get) {
                Some(citationberg::Style::Independent(s)) => Some(s),
                _ => None,
            }
        };
        let Some(style) = style else { return };
        let locales = hayagriva::archive::locales();
        let locale = Some(LocaleCode(if self.da {
            "da-DK".into()
        } else {
            "en-US".into()
        }));

        // Every citation in document order.
        let mut cites = vec![];
        collect_citations(doc, &mut cites);
        let supplements: Vec<Option<String>> = cites
            .iter()
            .map(|c| {
                c["attrs"]["supplement"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|s| {
                        s.trim_start_matches("pp.")
                            .trim_start_matches("p.")
                            .trim_start_matches("s.")
                            .trim()
                            .to_string()
                    })
            })
            .collect();
        let mut driver = BibliographyDriver::new();
        let mut rendered_any = vec![];
        for (i, c) in cites.iter().enumerate() {
            let keys: Vec<&str> = c["attrs"]["keys"]
                .as_array()
                .map(|k| k.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let purpose = match c["attrs"]["form"].as_str() {
                Some("prose") => Some(CitePurpose::Prose),
                Some("year") => Some(CitePurpose::Year),
                Some("author") => Some(CitePurpose::Author),
                _ => None,
            };
            let mut items = vec![];
            for (j, key) in keys.iter().enumerate() {
                if let Some(entry) = library.get(key) {
                    // A page or note applies to the last work cited.
                    let locator = match (&supplements[i], j + 1 == keys.len()) {
                        (Some(s), true) => Some(SpecificLocator(
                            Locator::Page,
                            LocatorPayload::Str(s.as_str()),
                        )),
                        _ => None,
                    };
                    let mut item = CitationItem::with_locator(entry, locator);
                    item.purpose = purpose;
                    items.push(item);
                }
            }
            rendered_any.push(!items.is_empty());
            if !items.is_empty() {
                driver.citation(CitationRequest::new(
                    items,
                    &style,
                    locale.clone(),
                    &locales,
                    None,
                ));
            }
        }
        let rendered = driver.finish(BibliographyRequest::new(&style, locale, &locales));
        let mut it = rendered.citations.into_iter();
        for (i, ok) in rendered_any.into_iter().enumerate() {
            if ok {
                let r = it.next().map(|r| runs_of(&r.citation)).unwrap_or_default();
                self.citations.push(r);
            } else {
                let keys = cites[i]["attrs"]["keys"]
                    .as_array()
                    .map(|k| {
                        k.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                self.citations
                    .push(vec![(format!("[?{keys}]"), RunStyle::default())]);
            }
        }
        if let Some(b) = rendered.bibliography {
            for item in b.items {
                let mut runs = vec![];
                if let Some(first) = &item.first_field {
                    let mut tmp = vec![];
                    child_runs(first, &mut tmp, Formatting::default());
                    runs.extend(tmp);
                    runs.push(("\t".into(), RunStyle::default()));
                }
                runs.extend(runs_of(&item.content));
                self.bib_items.push(runs);
            }
        }
    }

    // ---- Blocks ----

    fn para(&mut self, style: Option<&str>, extra_ppr: &str, content: &str) {
        let mut ppr = String::new();
        if let Some(s) = style {
            let _ = write!(ppr, r#"<w:pStyle w:val="{s}"/>"#);
        }
        if std::mem::take(&mut self.page_break_next) && !extra_ppr.contains("<w:pageBreakBefore/>")
        {
            ppr.push_str("<w:pageBreakBefore/>");
        }
        ppr.push_str(extra_ppr);
        let ppr = if ppr.is_empty() {
            String::new()
        } else {
            format!("<w:pPr>{ppr}</w:pPr>")
        };
        let mark = match std::mem::take(&mut self.part_mark) {
            m if m.is_empty() => m,
            m => {
                self.bookmark += 1;
                format!(
                    r#"<w:bookmarkStart w:id="{0}" w:name="{m}"/><w:bookmarkEnd w:id="{0}"/>"#,
                    self.bookmark
                )
            }
        };
        let _ = write!(self.body, "<w:p>{ppr}{mark}{content}</w:p>");
    }

    fn block(&mut self, block: &Value, rasterize: &mut Rasterize) {
        let outer = std::mem::take(&mut self.body);
        let (_, changed) = self.in_language_of(block, language::of_block(block), |w, b| {
            w.block_in(b, rasterize);
        });
        let written = std::mem::replace(&mut self.body, outer);
        if changed {
            self.body.push_str(&with_language(&written, !self.da));
        } else {
            self.body.push_str(&written);
        }
    }

    /// "Supplement starts here" or "Appendices start here" (see
    /// `numbering`): a new page, and a title if there is one.
    fn part_start(&mut self, block: &Value, part: Part) {
        let attrs = &block["attrs"];
        self.numbers.start(part);
        let new_page = attrs["newPage"].as_bool() != Some(false) && !self.skip_break;
        let title = attrs["title"].as_str().unwrap_or("").trim();
        let mark = match part {
            Part::Appendix => APPENDIX_MARK,
            _ => SUPPLEMENT_MARK,
        };
        self.skip_break = false;
        if !title.is_empty() {
            let ppr = if new_page { "<w:pageBreakBefore/>" } else { "" };
            self.part_mark = format!("{mark}_title");
            self.para(Some("Heading1"), ppr, &run(title, RunStyle::default()));
        } else {
            self.part_mark = mark.to_string();
            self.page_break_next = new_page;
        }
    }

    fn block_in(&mut self, block: &Value, rasterize: &mut Rasterize) {
        if node_type(block) != "pageBreak" && node_type(block) != "frontPage" {
            self.skip_break = false;
        }
        match node_type(block) {
            "title" => {
                let c = self.inline(children(block));
                self.para(Some("Title"), "", &c);
                if self.layout.title_page {
                    // The rest of the front matter follows on the same
                    // page; the first heading starts a new page (below).
                }
            }
            "paragraph" => {
                let c = self.inline(children(block));
                let ppr = paragraph_ppr(&block["attrs"]);
                self.para(None, &ppr, &c);
            }
            "heading" => {
                let level = block["attrs"]["level"].as_u64().unwrap_or(1).clamp(1, 6) as usize;
                let lang = self.lang();
                let number = self.numbers.heading(self.layout, level, lang);
                let first_chapter = level == 1 && !std::mem::replace(&mut self.any_chapter, true);
                // The bookmark covers the number (or, unnumbered, the text),
                // which is what Word shows for a cross-reference to it.
                let text = self.inline(children(block));
                let content = if number.is_empty() {
                    self.bookmarked(block, text)
                } else {
                    let num = self.bookmarked(
                        block,
                        run(number.trim_end_matches('.'), RunStyle::default()),
                    );
                    let dot = if number.ends_with('.') { "." } else { "" };
                    format!(
                        "{num}{}{text}",
                        run(&format!("{dot}\t"), RunStyle::default())
                    )
                };
                let style = format!("Heading{}", level.min(4));
                let mut extra = String::new();
                if level == 1
                    && (self.layout.chapter_new_page || (self.layout.title_page && first_chapter))
                {
                    extra.push_str("<w:pageBreakBefore/>");
                }
                if let Some(a) = block["attrs"]["textAlign"].as_str() {
                    extra.push_str(word_jc(a));
                }
                self.para(Some(&style), &extra, &content);
            }
            "bulletList" | "orderedList" => self.list(block, 0, rasterize),
            "blockquote" => {
                for p in children(block) {
                    if node_type(p) == "paragraph" {
                        let c = self.inline_of(p);
                        self.para(Some("Quote"), "", &c);
                    } else {
                        self.block(p, rasterize);
                    }
                }
            }
            "pageBreak" => {
                if !std::mem::take(&mut self.skip_break) {
                    let _ = write!(self.body, r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
                }
            }
            "horizontalRule" => {
                self.para(None, r#"<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:pBdr>"#, "");
            }
            "figure" => self.figure(block, rasterize),
            "textBox" => self.text_box(block, rasterize),
            "signature" => self.signature(block, rasterize),
            "frontPage" => self.front_page(block, rasterize),
            "tableFigure" => self.table_figure(block),
            "table" => self.table(block, "booktabs", &Value::Null),
            "mathBlock" => {
                let math = block["attrs"]["math"].as_str().unwrap_or("").to_string();
                if math.trim().is_empty() {
                    return;
                }
                let pic = self.equation_run(&math, true, rasterize);
                let numbered = block["attrs"]["numbered"].as_bool() != Some(false);
                let valid = block["attrs"]["valid"].as_bool() != Some(false);
                let content = match numbered && valid {
                    true => {
                        let n = self.numbers.next(Kind::Equation);
                        let num = format!("({}{n})", self.numbers.prefix());
                        let tag = self.bookmarked(block, run(&num, RunStyle::default()));
                        format!(
                            "{}{pic}{}{tag}",
                            run("\t", RunStyle::default()),
                            run("\t", RunStyle::default())
                        )
                    }
                    false => format!("{}{pic}", run("\t", RunStyle::default())),
                };
                let width = self.text_width() as i64;
                let tabs = format!(
                    r#"<w:tabs><w:tab w:val="center" w:pos="{}"/><w:tab w:val="right" w:pos="{width}"/></w:tabs><w:spacing w:before="120" w:after="120"/><w:ind w:firstLine="0"/><w:jc w:val="left"/>"#,
                    width / 2
                );
                self.para(None, &tabs, &content);
            }
            "rBlock" => {
                for part in children(block) {
                    match node_type(part) {
                        "rCode" if !crate::convert::shows_r_code(block, self.layout) => {}
                        "rCode" => self.code_lines(&plain_text(part)),
                        "rOutput" => {
                            self.code_lines(part["attrs"]["text"].as_str().unwrap_or(""));
                        }
                        _ => self.block(part, rasterize),
                    }
                }
            }
            "typstBlock" => self.code_lines(&plain_text(block)),
            "tableOfContents" => {
                let depth = block["attrs"]["depth"].as_u64().unwrap_or(3).clamp(1, 4);
                self.outline_heading(&self.contents_title());
                self.field(
                    &format!(r#"TOC \o "1-{depth}" \h \z \u"#),
                    "Right-click and choose Update Field to fill in the table of contents.",
                );
            }
            "listOfFigures" | "listOfTables" => {
                let figures = node_type(block) == "listOfFigures";
                let title = self.word(if figures {
                    "List of Figures"
                } else {
                    "List of Tables"
                });
                self.outline_heading(title);
                let kind = if figures { Kind::Figure } else { Kind::Table };
                let seq = numbering::word(kind, lang_code(self.doc_da));
                self.field(
                    &format!(r#"TOC \h \z \c "{seq}""#),
                    "Right-click and choose Update Field to fill in this list.",
                );
            }
            "abbreviationList" => self.abbreviation_list(block),
            "bibliography" if !self.bib_items.is_empty() => {
                self.bibliography();
            }
            _ => {}
        }
    }

    /// Code or printed output, line by line in a fixed-width font.
    fn code_lines(&mut self, text: &str) {
        for line in text.trim_end().lines() {
            let c = run(
                line,
                RunStyle {
                    code: true,
                    ..Default::default()
                },
            );
            self.para(Some("Code"), "", &c);
        }
    }

    fn contents_title(&self) -> String {
        let t = self.layout.contents.title.trim();
        if t.is_empty() {
            self.word("Contents").into()
        } else {
            t.into()
        }
    }

    /// An unnumbered heading styled like Heading 1, left out of the
    /// table of contents (as in the PDF).
    fn outline_heading(&mut self, title: &str) {
        let c = run(title, RunStyle::default());
        self.para(Some("TOCHeading"), "", &c);
    }

    /// A Word field (TOC, list of figures) with placeholder text.
    fn field(&mut self, instr: &str, placeholder: &str) {
        let _ = write!(
            self.body,
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
            xml(instr),
            run(
                placeholder,
                RunStyle {
                    italic: true,
                    ..Default::default()
                }
            )
        );
    }

    /// The list of abbreviations: the short form, a tab and the long form.
    fn abbreviation_list(&mut self, block: &Value) {
        let rows = self.abbreviations[usize::from(self.da)].clone();
        if rows.is_empty() {
            return;
        }
        let title = match block["attrs"]["title"].as_str().unwrap_or("").trim() {
            "" => crate::abbreviations::title(self.lang()),
            t => t,
        };
        self.outline_heading(title);
        let longest = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
        let tab = ((longest as f64 * 0.75 + 1.5) * self.layout.font_size * 20.0) as i64;
        let tab = tab.min((self.text_width() / 2.0) as i64);
        let ppr = format!(
            r#"<w:tabs><w:tab w:val="left" w:pos="{tab}"/></w:tabs><w:spacing w:before="0" w:after="60"/><w:ind w:left="{tab}" w:hanging="{tab}"/>"#
        );
        let bold = RunStyle {
            bold: true,
            ..Default::default()
        };
        for (short, long) in rows {
            let content = format!(
                "{}{}",
                run(&short, bold),
                run(&format!("\t{long}"), RunStyle::default())
            );
            self.para(None, &ppr, &content);
        }
    }

    fn bibliography(&mut self) {
        self.bib_written = true;
        let custom = self.layout.references.title.trim().to_string();
        let title = if custom.is_empty() {
            self.word("References").to_string()
        } else {
            custom
        };
        if self.layout.references.numbered && self.numbers.part == Part::Main {
            // A numbered Heading 1, as in the PDF.
            let number = self.numbers.heading(self.layout, 1, "en");
            let content = if number.is_empty() {
                run(&title, RunStyle::default())
            } else {
                format!(
                    "{}{}",
                    run(&format!("{}\t", number), RunStyle::default()),
                    run(&title, RunStyle::default())
                )
            };
            self.para(Some("Heading1"), "", &content);
        } else {
            self.outline_heading(&title);
        }
        let items = std::mem::take(&mut self.bib_items);
        for item in &items {
            let content: String = item.iter().map(|(t, s)| run(t, *s)).collect();
            self.para(Some("Bibliography"), "", &content);
        }
        self.bib_items = items;
    }

    /// Wraps content in a bookmark named after the label, so the Word copy
    /// keeps the places cross-references point to.
    fn bookmarked(&mut self, node: &Value, content: String) -> String {
        let Some(label) = node["attrs"]["label"].as_str().filter(|l| !l.is_empty()) else {
            return content;
        };
        self.bookmark += 1;
        let name = bookmark_name(label);
        format!(
            r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>{content}<w:bookmarkEnd w:id="{id}"/>"#,
            id = self.bookmark,
        )
    }

    fn list(&mut self, list: &Value, level: usize, rasterize: &mut Rasterize) {
        let kind = if node_type(list) == "bulletList" {
            ListKind::Bullet(list["attrs"]["marker"].as_str().unwrap_or("").to_string())
        } else {
            ListKind::Ordered(
                list["attrs"]["numbering"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
            )
        };
        let abs = match self.abstract_lists.iter().position(|k| *k == kind) {
            Some(i) => i,
            None => {
                self.abstract_lists.push(kind);
                self.abstract_lists.len() - 1
            }
        };
        self.nums
            .push((abs, list["attrs"]["start"].as_u64().unwrap_or(1)));
        let num_id = self.nums.len();
        self.list_items(list, level, num_id, rasterize);
    }

    fn list_items(&mut self, list: &Value, level: usize, num_id: usize, rasterize: &mut Rasterize) {
        for item in children(list) {
            let mut first = true;
            for part in children(item) {
                match node_type(part) {
                    "paragraph" => {
                        let c = self.inline_of(part);
                        // Line spacing of the item (Home → line spacing) and
                        // the space between items (Layout → Lists).
                        let mut spacing = String::new();
                        let gap = self.layout.lists.item_spacing;
                        if gap > 0.0 {
                            let _ = write!(spacing, r#" w:after="{}""#, twips(gap));
                        }
                        if let Some(m) = part["attrs"]["lineHeight"]
                            .as_f64()
                            .filter(|v| v.is_finite())
                        {
                            let _ = write!(
                                spacing,
                                r#" w:line="{}" w:lineRule="auto""#,
                                (240.0 * m.clamp(0.8, 3.0) * 1.1).round() as i64
                            );
                        }
                        let spacing = if spacing.is_empty() {
                            String::new()
                        } else {
                            format!("<w:spacing{spacing}/>")
                        };
                        let ppr = if first {
                            format!(
                                r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{num_id}"/></w:numPr>{spacing}"#,
                                level.min(8)
                            )
                        } else {
                            format!(r#"{spacing}<w:ind w:left="{}"/>"#, 720 * (level + 1))
                        };
                        self.para(Some("ListParagraph"), &ppr, &c);
                    }
                    "bulletList" | "orderedList" => {
                        // A nested list of the same kind continues this
                        // list's numbering at a deeper level, as in Word.
                        let same = node_type(part) == node_type(list);
                        if same {
                            self.list_items(part, level + 1, num_id, rasterize);
                        } else {
                            self.list(part, level + 1, rasterize);
                        }
                    }
                    _ => self.block(part, rasterize),
                }
                first = false;
            }
        }
    }

    fn caption(&mut self, kind: Kind, content: &str, node: &Value) {
        let label = numbering::word(kind, self.lang());
        // One sequence for the whole document, whatever language a caption
        // is in, so the list of figures finds them all.
        let sequence = numbering::word(kind, lang_code(self.doc_da));
        let n = self.numbers.next(kind);
        let prefix = self.numbers.prefix();
        // The supplement and each appendix count from 1 again.
        let restart = if n == 1 && self.numbers.part != Part::Main {
            " \\r 1"
        } else {
            ""
        };
        let bold = RunStyle {
            bold: true,
            ..Default::default()
        };
        let number = format!(
            r#"{}<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> SEQ {sequence} \* ARABIC{restart} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            run(&prefix, bold),
            run(&n.to_string(), bold),
        );
        let number = match node["attrs"]["label"].as_str() {
            Some(l) if self.cross_language.contains(l) => {
                self.bookmark += 1;
                format!(
                    r#"<w:bookmarkStart w:id="{id}" w:name="{name}"/>{number}<w:bookmarkEnd w:id="{id}"/>"#,
                    id = self.bookmark,
                    name = number_bookmark(l),
                )
            }
            _ => number,
        };
        let seq = format!("{}{number}", run(&format!("{label} "), bold));
        // Word's own captions bookmark "Figure 1", so a cross-reference
        // to it reads "Figure 1".
        let marked = self.bookmarked(node, seq);
        let body = format!("{marked}{}{content}", run(". ", bold));
        self.para(Some("Caption"), "", &body);
    }

    fn figure(&mut self, block: &Value, rasterize: &mut Rasterize) {
        let attrs = &block["attrs"];
        // Panels go to the picture maker as Typst code, drawn as one picture.
        let panels = crate::convert::panels_of(attrs).and_then(|_| {
            let mut a = attrs.clone();
            a["width"] = "100%".into();
            crate::convert::figure_export_body(&a, self.text_width() / CM)
        });
        // A drawing goes to the picture maker as its Typst code.
        let drawing = crate::convert::drawing_of(attrs)
            .and_then(|d| crate::drawing::to_typst(&d))
            .or_else(|| {
                panels.as_ref().map(|code| {
                    format!("{{ set text(size: {}pt); {code} }}", self.layout.font_size)
                })
            });
        let src = match &drawing {
            Some(code) => format!(
                "drawing:{{ set text(font: {}); {code} }}",
                crate::convert::string_literal(&self.layout.body_font)
            ),
            None => match attrs["src"].as_str().filter(|s| !s.is_empty()) {
                // A cropped picture is drawn cropped (see Engine::rasterize).
                Some(s) => match crate::convert::crop_of(attrs) {
                    Some([l, t, r, b]) => format!("crop:{l},{t},{r},{b}:{s}"),
                    None => s.to_string(),
                },
                None => return,
            },
        };
        let src = src.as_str();
        let fraction = crate::convert::width_share(
            attrs["width"].as_str().unwrap_or("100%"),
            self.text_width() / CM,
        );
        let mut width_twips = self.text_width() * fraction;
        // As in the PDF, a drawing keeps its own size unless it is enlarged.
        if panels.is_none()
            && !crate::convert::enlarged(attrs)
            && let Some(d) = crate::convert::drawing_of(attrs)
        {
            width_twips = width_twips.min(crate::drawing::size(&d).0 * 20.0);
        }
        let width_cm = width_twips / CM;
        match rasterize(src, width_cm) {
            Ok((png, px_w, px_h)) => {
                self.image_count += 1;
                let n = self.image_count;
                let target = format!("media/figure{n}.png");
                self.media.push((format!("word/{target}"), png));
                let rid = self.rel(
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
                    &target,
                );
                let cx = (width_twips * 635.0) as i64;
                let cy = (cx as f64 * px_h as f64 / px_w.max(1) as f64) as i64;
                let name = if drawing.is_some() {
                    "Drawing".to_string()
                } else {
                    xml(src.rsplit('/').next().unwrap_or(src))
                };
                let drawing = drawing_xml(n, &rid, cx, cy, &name);
                self.para(Some("Figure"), "", &drawing);
            }
            Err(e) => {
                let c = run(
                    &format!(
                        "[Figure {} could not be converted: {e}]",
                        if drawing.is_some() { "drawing" } else { src }
                    ),
                    RunStyle {
                        italic: true,
                        ..Default::default()
                    },
                );
                self.para(None, "", &c);
            }
        }
        let caption = self.inline(children(block));
        if caption.is_empty() {
            // Counted all the same, as in the PDF.
            self.numbers.next(Kind::Figure);
        } else {
            self.caption(Kind::Figure, &caption, block);
        }
    }

    /// A text box as a table of one cell with the box's frame and fill,
    /// with its caption above it ("Box 1"), as Word copies keep boxes in
    /// the text.
    fn text_box(&mut self, block: &Value, rasterize: &mut Rasterize) {
        let a = &block["attrs"];
        let caption = a["caption"].as_str().unwrap_or("").trim().to_string();
        if !caption.is_empty() {
            let c = run(&caption, RunStyle::default());
            self.caption(Kind::Box, &c, block);
        }
        let outer = std::mem::take(&mut self.body);
        for c in children(block) {
            self.block(c, rasterize);
        }
        let mut inner = std::mem::replace(&mut self.body, outer);
        if !inner.ends_with("</w:p>") {
            inner.push_str("<w:p/>");
        }
        let hex = |k: &str| {
            a[k].as_str()
                .filter(|c| crate::convert::css_color(c).is_some() && c.trim().len() == 7)
                .map(|c| c.trim().trim_start_matches('#').to_uppercase())
        };
        let border = a["borderWidth"].as_f64().unwrap_or(0.75).clamp(0.0, 6.0);
        let line = if border > 0.0 {
            format!(
                r#"w:val="single" w:sz="{}" w:space="0" w:color="{}""#,
                (border * 8.0).round().max(2.0) as i64,
                hex("border").unwrap_or_else(|| "595959".into())
            )
        } else {
            r#"w:val="nil""#.to_string()
        };
        let fill = hex("fill")
            .map(|f| format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{f}"/>"#))
            .unwrap_or_default();
        let inset = twips(a["inset"].as_f64().unwrap_or(8.0).clamp(0.0, 40.0));
        let full = self.text_width();
        let width = match a["layout"].as_str() {
            Some("half-left" | "half-right") => full / 2.0,
            Some("free") => (a["width"].as_f64().unwrap_or(6.0).clamp(1.0, 30.0) * CM).min(full),
            _ => full,
        } as i64;
        let jc = if a["layout"].as_str() == Some("half-right") {
            "right"
        } else {
            "left"
        };
        let _ = write!(
            self.body,
            r#"<w:tbl><w:tblPr><w:tblW w:w="{width}" w:type="dxa"/><w:jc w:val="{jc}"/><w:tblBorders><w:top {line}/><w:left {line}/><w:bottom {line}/><w:right {line}/></w:tblBorders><w:tblCellMar><w:top w:w="{inset}" w:type="dxa"/><w:left w:w="{inset}" w:type="dxa"/><w:bottom w:w="{inset}" w:type="dxa"/><w:right w:w="{inset}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="{width}"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{fill}</w:tcPr>{inner}</w:tc></w:tr></w:tbl><w:p/>"#
        );
    }

    /// A signature: the picture, a line, and the name, place and date.
    fn signature(&mut self, block: &Value, rasterize: &mut Rasterize) {
        let a = &block["attrs"];
        let width_cm = a["width"].as_f64().unwrap_or(5.0).clamp(2.0, 12.0);
        let jc = match a["align"].as_str() {
            Some("center") => "center",
            Some("right") => "right",
            _ => "left",
        };
        let ppr = format!(
            r#"<w:keepNext/><w:spacing w:before="240" w:after="0"/><w:ind w:firstLine="0"/><w:jc w:val="{jc}"/>"#
        );
        let pic = a["src"]
            .as_str()
            .filter(|s| s.starts_with("assets/") && !s.contains(".."))
            .and_then(|src| rasterize(src, width_cm).ok());
        match pic {
            Some((png, px_w, px_h)) => {
                self.image_count += 1;
                let n = self.image_count;
                let target = format!("media/signature{n}.png");
                self.media.push((format!("word/{target}"), png));
                let rid = self.rel(
                    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
                    &target,
                );
                // At most 40% as tall as it is wide, as in the PDF.
                let mut cx = (width_cm * CM * 635.0) as i64;
                let mut cy = (cx as f64 * px_h as f64 / px_w.max(1) as f64) as i64;
                let max_h = (cx as f64 * 0.4) as i64;
                if cy > max_h {
                    cx = (cx as f64 * max_h as f64 / cy as f64) as i64;
                    cy = max_h;
                }
                let d = drawing_xml(n, &rid, cx, cy, "Signature");
                self.para(None, &ppr, &d);
            }
            None => self.para(None, &ppr, ""),
        }
        let text = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
        let line_w = twips(width_cm * 28.3465);
        let rule = if a["line"].as_bool() != Some(false) {
            r#"<w:pBdr><w:top w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:pBdr>"#
        } else {
            ""
        };
        // The paragraph is as wide as the line, so its top border is the line.
        let free = (self.text_width() as i64 - line_w).max(0);
        let left = match jc {
            "right" => free,
            "center" => free / 2,
            _ => 0,
        };
        let name_ppr = format!(
            r#"<w:keepNext/>{rule}<w:spacing w:before="0" w:after="0"/><w:ind w:left="{left}" w:right="{}" w:firstLine="0"/><w:jc w:val="left"/>"#,
            free - left
        );
        let mut lines = vec![text("name")];
        let role = text("role");
        if !role.is_empty() {
            lines.push(role);
        }
        let when: Vec<String> = [text("place"), text("date")]
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect();
        if !when.is_empty() {
            lines.push(when.join(", "));
        }
        let content = lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let r = run(l, RunStyle::default());
                if i > 0 {
                    format!("<w:r><w:br/></w:r>{r}")
                } else {
                    r
                }
            })
            .collect::<String>();
        self.para(None, &name_ppr, &content);
    }

    /// A front page as ordinary text, so it can be changed in Word, then a
    /// page break (the journal article template keeps the text on the page).
    fn front_page(&mut self, block: &Value, rasterize: &mut Rasterize) {
        use crate::frontpage::{Fields, THESIS_RED, colors, own_page, template_of};
        let f = Fields::of(&block["attrs"]);
        let template = template_of(&block["attrs"]);
        let default = if template.starts_with("thesis") {
            THESIS_RED
        } else {
            colors(template).0
        };
        let color = crate::convert::css_color(&f.color)
            .filter(|_| f.color.trim().len() == 7)
            .map(|_| f.color.trim_start_matches('#').to_uppercase())
            .unwrap_or_else(|| default.trim_start_matches('#').to_uppercase());
        let centre = matches!(template, "plain" | "article" | "frame" | "notebook");
        let jc = if centre {
            r#"<w:jc w:val="center"/>"#
        } else {
            ""
        };
        let base = self.layout.font_size;
        // Lines of a field, as runs with the given size (× body) and extras.
        let runs = |text: &str, size: f64, extra: &str| -> String {
            let props = format!(
                r#"<w:sz w:val="{0}"/><w:szCs w:val="{0}"/>{extra}"#,
                (base * size * 2.0).round() as i64
            );
            text.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(|l| with_props(run(l, RunStyle::default()), &props))
                .collect::<Vec<_>>()
                .join("<w:r><w:br/></w:r>")
        };
        let space = |before_pt: f64| {
            format!(
                r#"<w:spacing w:before="{}" w:after="0"/>{jc}"#,
                (before_pt * 20.0) as i64
            )
        };
        let colour = format!(r#"<w:color w:val="{color}"/>"#);

        if template != "article"
            && let Some(pic) = self.front_picture(&f.logo, 4.0, Some(2.0), "Logo", rasterize)
        {
            let jc = match f.logo_place.as_str() {
                "right" => r#"<w:jc w:val="right"/>"#,
                "center" => r#"<w:jc w:val="center"/>"#,
                "left" => "",
                _ if centre => r#"<w:jc w:val="center"/>"#,
                _ => "",
            };
            self.para(
                None,
                &format!(r#"<w:spacing w:before="0" w:after="0"/>{jc}"#),
                &pic,
            );
        }
        let gap = if !own_page(template) { 0.0 } else { 120.0 };
        if !f.institution.is_empty() && template.starts_with("thesis") {
            let c = runs(&f.institution, 0.8, &format!("<w:caps/>{colour}"));
            self.para(None, &space(6.0), &c);
        }
        if !f.kind.is_empty() {
            let caps = if template == "plain" {
                "<w:smallCaps/>"
            } else {
                "<w:caps/>"
            };
            let c = runs(&f.kind, 0.9, &format!("{caps}{colour}"));
            self.para(None, &space(gap), &c);
        }
        if !f.title.is_empty() {
            let c = runs(
                &f.title,
                if !own_page(template) { 1.9 } else { 2.4 },
                if template.starts_with("thesis") {
                    &colour
                } else {
                    "<w:b/>"
                },
            );
            self.para(
                Some("Title"),
                &space(if f.kind.is_empty() { gap } else { 6.0 }),
                &c,
            );
        }
        if !f.subtitle.is_empty() {
            let c = runs(&f.subtitle, 1.3, "");
            self.para(None, &space(8.0), &c);
        }
        if !f.authors.is_empty() {
            let c = runs(&f.authors, 1.15, if centre { "" } else { "<w:b/>" });
            self.para(
                None,
                &space(if !own_page(template) { 12.0 } else { 28.0 }),
                &c,
            );
        }
        if !f.institution.is_empty() && !template.starts_with("thesis") {
            let c = runs(
                &f.institution,
                1.0,
                if template == "article" { "<w:i/>" } else { "" },
            );
            self.para(None, &space(6.0), &c);
        }
        let image_cm = match f.image_size.as_str() {
            "small" => 5.5,
            "large" => 13.5,
            _ => 9.5,
        };
        if let Some(pic) = self.front_picture(&f.image, image_cm, None, "Picture", rasterize) {
            self.para(
                None,
                r#"<w:spacing w:before="480" w:after="0"/><w:jc w:val="center"/>"#,
                &pic,
            );
        }
        if f.show_supervisors {
            let mut first = true;
            for (names, one, many) in [
                (
                    &f.supervisor,
                    self.word_sup(false, false),
                    self.word_sup(false, true),
                ),
                (
                    &f.cosupervisor,
                    self.word_sup(true, false),
                    self.word_sup(true, true),
                ),
            ] {
                let list: Vec<&str> = names
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect();
                if list.is_empty() {
                    continue;
                }
                let label = if list.len() > 1 { many } else { one };
                let c = runs(&format!("{label}: {}", list.join(", ")), 1.0, "");
                let before = if !first {
                    2.0
                } else if !own_page(template) {
                    6.0
                } else {
                    60.0
                };
                self.para(None, &space(before), &c);
                first = false;
            }
        }
        for (text, size) in [(&f.date, 1.0), (&f.note, 0.9)] {
            if !text.is_empty() {
                let c = runs(text, size, "");
                self.para(None, &space(6.0), &c);
            }
        }
        if !own_page(template) {
            self.para(None, r#"<w:pBdr><w:bottom w:val="single" w:sz="4" w:space="6" w:color="auto"/></w:pBdr>"#, "");
        } else {
            let _ = write!(self.body, r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p>"#);
            self.skip_break = true;
        }
    }

    /// "Supervisor", "Co-supervisors" and so on, in the document's language.
    fn word_sup(&self, co: bool, many: bool) -> &'static str {
        match (self.da, co, many) {
            (true, false, false) => "Vejleder",
            (true, false, true) => "Vejledere",
            (true, true, false) => "Medvejleder",
            (true, true, true) => "Medvejledere",
            (false, false, false) => "Supervisor",
            (false, false, true) => "Supervisors",
            (false, true, false) => "Co-supervisor",
            (false, true, true) => "Co-supervisors",
        }
    }

    /// A picture for the front page: `height_cm` high (a logo), or else
    /// `width_cm` wide and at most 8 cm high. None if there is none.
    fn front_picture(
        &mut self,
        src: &str,
        width_cm: f64,
        height_cm: Option<f64>,
        name: &str,
        rasterize: &mut Rasterize,
    ) -> Option<String> {
        let src = src.trim();
        if src.is_empty() || src.contains("..") || src.starts_with('/') || src.contains(':') {
            return None;
        }
        let (png, px_w, px_h) = rasterize(src, width_cm).ok()?;
        self.image_count += 1;
        let n = self.image_count;
        let target = format!("media/figure{n}.png");
        self.media.push((format!("word/{target}"), png));
        let rid = self.rel(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
            &target,
        );
        let ratio = px_h.max(1) as f64 / px_w.max(1) as f64;
        // EMU: 360 000 per cm.
        let (cx, cy) = match height_cm {
            Some(h) => (((h / ratio) * 360_000.0) as i64, (h * 360_000.0) as i64),
            None => {
                let mut w = width_cm;
                if w * ratio > 8.0 {
                    w = 8.0 / ratio;
                }
                ((w * 360_000.0) as i64, (w * ratio * 360_000.0) as i64)
            }
        };
        Some(drawing_xml(n, &rid, cx, cy, name))
    }

    fn prerender_math(&mut self, node: &Value, rasterize: &mut Rasterize) {
        if node_type(node) == "mathInline" {
            let math = node["attrs"]["math"].as_str().unwrap_or("").to_string();
            if !math.trim().is_empty() && !self.inline_math.contains_key(&math) {
                let r = rasterize(&format!("math-inline:{math}"), 0.0).ok();
                self.inline_math.insert(math, r);
            }
        }
        for c in children(node) {
            self.prerender_math(c, rasterize);
        }
    }

    fn picture_of(&mut self, png: Vec<u8>, px_w: u32, px_h: u32, stem: &str) -> String {
        self.image_count += 1;
        let n = self.image_count;
        let target = format!("media/{stem}{n}.png");
        self.media.push((format!("word/{target}"), png));
        let rid = self.rel(
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image",
            &target,
        );
        // Rendered at 220 dpi: 914400 EMU per inch.
        let cx = (px_w as f64 / 220.0 * 914400.0) as i64;
        let cy = (px_h as f64 / 220.0 * 914400.0) as i64;
        drawing_xml(n, &rid, cx, cy, "Equation")
    }

    /// An equation as a picture (Word's own equation format cannot be
    /// produced from Typst math). Returns the run, or a text fallback.
    fn equation_run(&mut self, math: &str, display: bool, rasterize: &mut Rasterize) -> String {
        let kind = if display {
            "math-display:"
        } else {
            "math-inline:"
        };
        match rasterize(&format!("{kind}{math}"), 0.0) {
            Ok((png, px_w, px_h)) => self.picture_of(png, px_w, px_h, "equation"),
            Err(_) => run(
                math,
                RunStyle {
                    italic: true,
                    ..Default::default()
                },
            ),
        }
    }

    fn table_figure(&mut self, block: &Value) {
        let parts = children(block);
        let caption = parts.iter().find(|p| node_type(p) == "tableCaption");
        let caption_text = caption.map(|c| self.inline_of(c)).unwrap_or_default();
        let has_caption = caption.is_some_and(|c| !plain_text(c).trim().is_empty());
        let below = block["attrs"]["captionPosition"].as_str() == Some("below");
        let style = block["attrs"]["style"]
            .as_str()
            .unwrap_or("booktabs")
            .to_string();
        if has_caption && !below {
            self.caption(Kind::Table, &caption_text, block);
        }
        if let Some(table) = parts.iter().find(|p| node_type(p) == "table") {
            self.table(table, &style, &block["attrs"]);
        }
        if has_caption && below {
            self.caption(Kind::Table, &caption_text, block);
        }
    }

    fn table(&mut self, table: &Value, style: &str, attrs: &Value) {
        let color = |k: &str| {
            attrs[k]
                .as_str()
                .filter(|c| crate::convert::css_color(c).is_some())
                .map(|c| c.trim_start_matches('#').to_uppercase())
        };
        let ink = color("borderColor").unwrap_or_else(|| "000000".into());
        let header_fill = color("headerFill");
        let stripe_fill = color("stripeFill").unwrap_or_else(|| "F2F2F2".into());
        let size = match attrs["fontSize"].as_str() {
            Some("small") => Some(((self.layout.style("table").size * 0.85) * 2.0).round() as i64),
            Some(v) => v
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| (v.clamp(4.0, 30.0) * 2.0).round() as i64),
            None => None,
        };
        let para_style = match size {
            Some(hp) => {
                self.table_sizes.insert(hp);
                format!("TableText{hp}")
            }
            None => "TableText".to_string(),
        };
        // Header text size, as its own paragraph style.
        let header_style = match attrs["headerSize"]
            .as_str()
            .and_then(|v| v.parse::<f64>().ok())
            .filter(|v| v.is_finite())
        {
            Some(v) => {
                let hp = (v.clamp(4.0, 30.0) * 2.0).round() as i64;
                self.table_sizes.insert(hp);
                format!("TableText{hp}")
            }
            None => para_style.clone(),
        };
        let lines = crate::convert::TableLines::from_attrs(attrs, style);
        // Cell padding in twentieths of a point (Word adds a little itself).
        let (inset_x, inset_y) =
            crate::convert::table_inset(attrs["padding"].as_str().unwrap_or("normal"));
        let margin = ((inset_y - 2.0).max(0.0) * 20.0).round() as i64;
        let side = (inset_x * 20.0).round() as i64;
        let yes = |k: &str| attrs[k].as_str() == Some("yes");
        let (header_bold, header_italic, first_bold) =
            (yes("headerBold"), yes("headerItalic"), yes("firstColBold"));
        let jc = |a: Option<&str>| match a {
            Some("center") => r#"<w:jc w:val="center"/>"#,
            Some("right") => r#"<w:jc w:val="right"/>"#,
            _ => "",
        };
        let header_align = attrs["headerAlign"].as_str();
        let numbers = attrs["numbers"]
            .as_str()
            .filter(|a| ["left", "center", "right"].contains(a));
        let valign = match attrs["valign"].as_str() {
            Some("top") => "top",
            Some("bottom") => "bottom",
            _ => "center",
        };
        let font = attrs["font"]
            .as_str()
            .map(str::trim)
            .filter(|f| !f.is_empty() && f.len() < 80)
            .map(|f| {
                format!(
                    r#"<w:rFonts w:ascii="{0}" w:hAnsi="{0}" w:cs="{0}"/>"#,
                    xml(f)
                )
            })
            .unwrap_or_default();
        let repeat_header = attrs["repeatHeader"].as_str() != Some("no");
        let rows = children(table);
        // Lay the cells out on a grid, so merged cells (row spans) can be
        // written as Word's vertical merges.
        let mut grid: Vec<Vec<Option<(usize, bool)>>> = vec![]; // (row, col of origin cell index), continued?
        let mut origin: Vec<Vec<(usize, usize, usize, usize)>> = vec![]; // per row: (col, colspan, rowspan, cell idx)
        let mut width = 0;
        for (r, row) in rows.iter().enumerate() {
            if grid.len() <= r {
                grid.resize(r + 1, vec![]);
            }
            let mut c = 0;
            let mut cells = vec![];
            for (idx, cell) in children(row).iter().enumerate() {
                while grid[r].get(c).is_some_and(Option::is_some) {
                    c += 1;
                }
                let colspan = cell["attrs"]["colspan"].as_u64().unwrap_or(1).max(1) as usize;
                let rowspan = cell["attrs"]["rowspan"].as_u64().unwrap_or(1).max(1) as usize;
                for dr in 0..rowspan {
                    let rr = r + dr;
                    if grid.len() <= rr {
                        grid.resize(rr + 1, vec![]);
                    }
                    if grid[rr].len() < c + colspan {
                        grid[rr].resize(c + colspan, None);
                    }
                    for dc in 0..colspan {
                        grid[rr][c + dc] = Some((idx, dr > 0));
                    }
                }
                cells.push((c, colspan, rowspan, idx));
                c += colspan;
            }
            width = width.max(grid[r].len());
            origin.push(cells);
        }
        let width = width.max(1);
        // Table width: a share of the text width, or the whole of it.
        let total = self.text_width()
            * crate::convert::width_share(
                attrs["width"].as_str().unwrap_or("full"),
                self.text_width() / CM,
            );
        let grid_info = crate::convert::TableGrid::new(table);
        // Dragged column widths, as shares of the table.
        let mut drag: Vec<Option<f64>> = vec![None; width];
        for (r, row) in rows.iter().enumerate() {
            for &(c, colspan, _, idx) in &origin[r] {
                if let Some(ws) = children(row)[idx]["attrs"]["colwidth"].as_array() {
                    for (i, w) in ws.iter().enumerate().take(colspan) {
                        if c + i < width && drag[c + i].is_none() {
                            drag[c + i] = w.as_f64().filter(|w| *w > 0.0);
                        }
                    }
                }
            }
        }
        // Widths from Table → Design…, else dragged widths, else shares
        // that follow how much text each column holds.
        let custom = crate::convert::custom_widths(attrs, &drag);
        let widths: Vec<i64> = if let Some(custom) = custom {
            use crate::convert::ColWidth;
            let fixed: Vec<Option<f64>> = custom
                .iter()
                .map(|w| match w {
                    ColWidth::Cm(cm) => Some(cm * 567.0),
                    ColWidth::Percent(p) => Some(total * p / 100.0),
                    _ => None,
                })
                .collect();
            let used: f64 = fixed.iter().flatten().sum();
            let shares: Vec<f64> = custom
                .iter()
                .map(|w| match w {
                    ColWidth::Fr(f) => *f,
                    ColWidth::Auto => 1.0,
                    _ => 0.0,
                })
                .collect();
            let share_sum: f64 = shares.iter().sum::<f64>().max(1e-9);
            let rest = (total - used).max(567.0);
            fixed
                .iter()
                .zip(&shares)
                .map(|(f, s)| f.unwrap_or(rest * s / share_sum).max(200.0) as i64)
                .collect()
        } else if drag.iter().all(Option::is_some) {
            let sum: f64 = drag.iter().map(|w| w.unwrap()).sum();
            drag.iter()
                .map(|w| (total * w.unwrap() / sum) as i64)
                .collect()
        } else {
            let mut weights = grid_info.content_weights(table);
            weights.resize(width, 3.0);
            let sum: f64 = weights.iter().sum::<f64>().max(1e-9);
            weights.iter().map(|w| (total * w / sum) as i64).collect()
        };
        let span_w = |c: usize, n: usize| {
            widths[c.min(width - 1)..(c + n).min(width)]
                .iter()
                .sum::<i64>()
        };
        // Line thickness in points to Word's eighths of a point.
        let line = |pt: f64| {
            if pt <= 0.0 {
                r#"w:val="nil""#.to_string()
            } else {
                let sz = ((pt * 8.0).round() as i64).max(2);
                format!(r#"w:val="single" w:sz="{sz}" w:space="0" w:color="{ink}""#)
            }
        };
        let borders = format!(
            "<w:tblBorders><w:top {}/><w:left {}/><w:bottom {}/><w:right {}/><w:insideH {}/><w:insideV {}/></w:tblBorders>",
            line(lines.top),
            line(lines.frame),
            line(lines.bottom),
            line(lines.frame),
            line(lines.rows),
            line(lines.cols),
        );
        let mut x = format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:jc w:val="center"/>{borders}<w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="{margin}" w:type="dxa"/><w:left w:w="{side}" w:type="dxa"/><w:bottom w:w="{margin}" w:type="dxa"/><w:right w:w="{side}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>"#,
            widths.iter().sum::<i64>()
        );
        for w in &widths {
            let _ = write!(x, r#"<w:gridCol w:w="{w}"/>"#);
        }
        x.push_str("</w:tblGrid>");
        let header_rows = rows
            .iter()
            .take_while(|r| children(r).iter().all(|c| node_type(c) == "tableHeader"))
            .count();
        for (r, row) in rows.iter().enumerate() {
            let cells = children(row);
            x.push_str("<w:tr>");
            if r < header_rows && repeat_header {
                x.push_str("<w:trPr><w:tblHeader/></w:trPr>");
            }
            let mut c = 0;
            while c < width {
                match grid.get(r).and_then(|g| g.get(c)).copied().flatten() {
                    Some((_, true)) => {
                        // Continuation of a cell merged from a row above.
                        let span = grid[r][c..]
                            .iter()
                            .take_while(|g| g.is_some_and(|(_, cont)| cont))
                            .count()
                            .max(1);
                        let span = span.min(width - c);
                        let _ = write!(
                            x,
                            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}<w:vMerge/></w:tcPr><w:p/></w:tc>"#,
                            span_w(c, span),
                            if span > 1 {
                                format!(r#"<w:gridSpan w:val="{span}"/>"#)
                            } else {
                                String::new()
                            }
                        );
                        c += span;
                    }
                    Some((idx, false)) => {
                        let (_, colspan, rowspan, _) = origin[r]
                            .iter()
                            .find(|o| o.3 == idx)
                            .copied()
                            .unwrap_or((c, 1, 1, idx));
                        let cell = &cells[idx];
                        let mut tcpr =
                            format!(r#"<w:tcW w:w="{}" w:type="dxa"/>"#, span_w(c, colspan));
                        if colspan > 1 {
                            let _ = write!(tcpr, r#"<w:gridSpan w:val="{colspan}"/>"#);
                        }
                        if rowspan > 1 {
                            tcpr.push_str(r#"<w:vMerge w:val="restart"/>"#);
                        }
                        let is_last_header =
                            r + 1 == header_rows || (rowspan > 1 && r + rowspan == header_rows);
                        // The rule under the header, or a line set under this row.
                        let below = rows
                            .get(r + rowspan - 1)
                            .and_then(|row| crate::convert::line_width(&row["attrs"]["lineBelow"]))
                            .filter(|w| *w > 0.0 && r + rowspan < rows.len());
                        let bottom = if is_last_header && lines.head > 0.0 {
                            Some(lines.head)
                        } else {
                            below
                        };
                        if let Some(w) = bottom {
                            let _ =
                                write!(tcpr, "<w:tcBorders><w:bottom {}/></w:tcBorders>", line(w));
                        }
                        // Fill: the cell's own, else the header colour or a stripe.
                        let own = cell["attrs"]["background"]
                            .as_str()
                            .filter(|c| crate::convert::css_color(c).is_some())
                            .map(|c| c.trim_start_matches('#').to_uppercase());
                        let fill = own
                            .or_else(|| {
                                if r < header_rows {
                                    header_fill.clone()
                                } else {
                                    None
                                }
                            })
                            .or_else(|| {
                                (style == "striped"
                                    && r >= header_rows
                                    && (r - header_rows) % 2 == 1)
                                    .then(|| stripe_fill.clone())
                            });
                        if let Some(f) = &fill {
                            let _ = write!(
                                tcpr,
                                r#"<w:shd w:val="clear" w:color="auto" w:fill="{f}"/>"#
                            );
                        }
                        let white = fill
                            .as_deref()
                            .is_some_and(|f| crate::convert::is_dark(&format!("#{f}")));
                        let _ = write!(tcpr, r#"<w:vAlign w:val="{valign}"/>"#);
                        let is_header = r < header_rows;
                        let align = jc(cell["attrs"]["align"].as_str().or(if is_header {
                            header_align
                        } else if numbers.is_some()
                            && crate::convert::looks_numeric(&plain_text(cell))
                        {
                            numbers
                        } else {
                            None
                        }));
                        let cell_style = if is_header {
                            &header_style
                        } else {
                            &para_style
                        };
                        let _ = write!(x, "<w:tc><w:tcPr>{tcpr}</w:tcPr>");
                        let paragraphs: Vec<&Value> = children(cell).iter().collect();
                        if paragraphs.is_empty() {
                            x.push_str("<w:p/>");
                        }
                        for p in paragraphs {
                            let own = language::own(p);
                            let (mut content, foreign) =
                                self.in_language_of(p, own, |w, p| w.inline(children(p)));
                            let bold = if (is_header && header_bold)
                                || (!is_header && c == 0 && first_bold)
                            {
                                "<w:b/>"
                            } else {
                                ""
                            };
                            let italic = if is_header && header_italic {
                                "<w:i/>"
                            } else {
                                ""
                            };
                            let colour = if white {
                                r#"<w:color w:val="FFFFFF"/>"#
                            } else {
                                ""
                            };
                            let rpr = format!("{font}{bold}{italic}{colour}");
                            if !content.is_empty() && !rpr.is_empty() {
                                content = content.replace(
                                    "<w:r><w:t",
                                    &format!("<w:r><w:rPr>{rpr}</w:rPr><w:t"),
                                );
                            }
                            if foreign {
                                content = with_language(&content, !self.da);
                            }
                            let _ = write!(
                                x,
                                r#"<w:p><w:pPr><w:pStyle w:val="{cell_style}"/>{align}</w:pPr>{content}</w:p>"#
                            );
                        }
                        x.push_str("</w:tc>");
                        c += colspan;
                    }
                    None => {
                        let _ = write!(
                            x,
                            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr><w:p/></w:tc>"#,
                            span_w(c, 1)
                        );
                        c += 1;
                    }
                }
            }
            x.push_str("</w:tr>");
        }
        x.push_str("</w:tbl>");
        self.body.push_str(&x);
        // Notes under the table, in the table's text size.
        let notes = attrs["notes"].as_str().map(str::trim).unwrap_or("");
        for line in notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let run = format!(
                r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
                xml(line)
            );
            self.para(Some(&para_style), "", &run);
        }
        // Word needs a paragraph between two tables.
        self.para(None, r#"<w:spacing w:after="0"/>"#, "");
    }

    // ---- Inline content ----

    fn inline(&mut self, nodes: &[Value]) -> String {
        let mut out = String::new();
        // Comment ranges open in this paragraph (Word ids).
        let mut open: Vec<(String, usize)> = vec![];
        for node in nodes {
            let ids: Vec<String> = node["marks"]
                .as_array()
                .map(|m| {
                    m.iter()
                        .filter(|m| node_type(m) == "comment")
                        .filter_map(|m| m["attrs"]["id"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            open.retain(|(id, n)| {
                if ids.contains(id) {
                    true
                } else {
                    out.push_str(&comment_end(*n));
                    false
                }
            });
            for id in &ids {
                if self.comment_data.contains_key(id) && !self.comment_ids.contains(id) {
                    let n = self.comment_ids.len();
                    self.comment_ids.push(id.clone());
                    let _ = write!(out, r#"<w:commentRangeStart w:id="{n}"/>"#);
                    open.push((id.clone(), n));
                }
            }
            // A tracked change: the runs of this node go inside <w:ins> or <w:del>.
            let change = node["marks"].as_array().and_then(|m| {
                m.iter()
                    .find(|m| matches!(node_type(m), "insertion" | "deletion"))
                    .cloned()
            });
            let start = out.len();
            match node_type(node) {
                "text" => {
                    let text = node["text"].as_str().unwrap_or("");
                    let mut style = RunStyle::default();
                    let mut href = None;
                    // Font, size, colour and highlight of selected text.
                    let mut extra = String::new();
                    for m in node["marks"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                        match node_type(m) {
                            "textStyle" => {
                                let a = &m["attrs"];
                                if let Some(f) =
                                    a["font"].as_str().map(str::trim).filter(|f| !f.is_empty())
                                {
                                    let f = xml(&word_font(f));
                                    let _ = write!(
                                        extra,
                                        r#"<w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:cs="{f}"/>"#
                                    );
                                }
                                if let Some(c) = a["color"].as_str().and_then(hex6) {
                                    let _ = write!(extra, r#"<w:color w:val="{c}"/>"#);
                                }
                                if let Some(size) = a["size"].as_f64().filter(|v| v.is_finite()) {
                                    let half = (size.clamp(4.0, 96.0) * 2.0).round() as i64;
                                    let _ = write!(
                                        extra,
                                        r#"<w:sz w:val="{half}"/><w:szCs w:val="{half}"/>"#
                                    );
                                }
                            }
                            "highlight" => {
                                let c = m["attrs"]["color"]
                                    .as_str()
                                    .and_then(hex6)
                                    .unwrap_or_else(|| "FFF1A8".into());
                                let _ = write!(
                                    extra,
                                    r#"<w:shd w:val="clear" w:color="auto" w:fill="{c}"/>"#
                                );
                            }
                            "bold" => style.bold = true,
                            "italic" => style.italic = true,
                            "underline" => style.underline = true,
                            "strike" => style.strike = true,
                            "subscript" => style.sub = true,
                            "superscript" => style.sup = true,
                            "code" => style.code = true,
                            "link" => href = m["attrs"]["href"].as_str().map(str::to_string),
                            _ => {}
                        }
                    }
                    let styled = |style: RunStyle| with_props(run(text, style), &extra);
                    // A link to a place in the document goes to its bookmark.
                    if let Some(target) = href.as_deref().and_then(|h| h.strip_prefix('#'))
                        && self.targets.contains_key(target)
                    {
                        style.underline = true;
                        let _ = write!(
                            out,
                            r#"<w:hyperlink w:anchor="{}">{}</w:hyperlink>"#,
                            bookmark_name(target),
                            styled(style)
                                .replace("<w:rPr>", r#"<w:rPr><w:rStyle w:val="Hyperlink"/>"#)
                        );
                    } else {
                        match href.filter(|h| {
                            h.starts_with("http://")
                                || h.starts_with("https://")
                                || h.starts_with("mailto:")
                        }) {
                            Some(h) => {
                                let id = self.rel("http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink|external", &h);
                                style.underline = true;
                                let _ = write!(
                                    out,
                                    r#"<w:hyperlink r:id="{id}">{}</w:hyperlink>"#,
                                    styled(style).replace(
                                        "<w:rPr>",
                                        r#"<w:rPr><w:rStyle w:val="Hyperlink"/>"#
                                    )
                                );
                            }
                            None => out.push_str(&styled(style)),
                        }
                    }
                }
                "hardBreak" => out.push_str("<w:r><w:br/></w:r>"),
                "citation" => {
                    let runs = self.citations.get(self.cite_index).cloned();
                    self.cite_index += 1;
                    match runs {
                        Some(r) => r.iter().for_each(|(t, s)| out.push_str(&run(t, *s))),
                        None => {
                            // No bibliography linked: the keys, as in the editor.
                            let keys = node["attrs"]["keys"]
                                .as_array()
                                .map(|k| {
                                    k.iter()
                                        .filter_map(Value::as_str)
                                        .collect::<Vec<_>>()
                                        .join("; ")
                                })
                                .unwrap_or_default();
                            out.push_str(&run(&format!("[{keys}]"), RunStyle::default()));
                        }
                    }
                }
                "mathInline" => {
                    let math = node["attrs"]["math"].as_str().unwrap_or("").to_string();
                    match self.inline_math.get(&math).cloned().flatten() {
                        Some((png, w, h)) => {
                            let pic = self.picture_of(png, w, h, "equation");
                            // Lower the picture so the formula sits on the line.
                            out.push_str(&pic.replacen(
                                "<w:r>",
                                r#"<w:r><w:rPr><w:position w:val="-6"/></w:rPr>"#,
                                1,
                            ));
                        }
                        None => out.push_str(&run(
                            &math,
                            RunStyle {
                                italic: true,
                                ..Default::default()
                            },
                        )),
                    }
                }
                "footnote" => {
                    let text = node["attrs"]["text"]
                        .as_str()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    if !text.is_empty() {
                        self.footnotes.push((text, self.da));
                        // Ids 0 and -1 are Word's separators.
                        let _ = write!(
                            out,
                            r#"<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteReference w:id="{}"/></w:r>"#,
                            self.footnotes.len()
                        );
                    }
                }
                "crossRef" => {
                    let target = node["attrs"]["target"].as_str().unwrap_or("");
                    match self.targets.get(target).cloned() {
                        // A real Word cross-reference, so Word can update it.
                        Some(t) => {
                            let bm = bookmark_name(target);
                            let word = format!("{} ", t.word(self.lang()));
                            let appendix =
                                t.kind == Kind::Heading && t.part == Part::Appendix && t.level == 1;
                            let plain = RunStyle::default();
                            if t.number.is_empty() {
                                out.push_str(&run("“", plain));
                                out.push_str(&ref_field(&bm, &t.text));
                                out.push_str(&run("”", plain));
                            } else if appendix && t.lang != self.lang() {
                                // The bookmark holds "Appendix A", in the
                                // other language: plain text instead.
                                out.push_str(&run(&t.name(self.lang()), plain));
                            } else if appendix {
                                out.push_str(&ref_field(&bm, &t.name(self.lang())));
                            } else if matches!(t.kind, Kind::Heading | Kind::Equation) {
                                // The bookmark holds the number only.
                                out.push_str(&run(&word, plain));
                                out.push_str(&ref_field(&bm, &t.number));
                            } else if t.lang != self.lang() {
                                out.push_str(&run(&word, plain));
                                out.push_str(&ref_field(&number_bookmark(target), &t.number));
                            } else {
                                out.push_str(&ref_field(&bm, &t.name(self.lang())));
                            }
                            // A panel of a figure: "Figure 2B".
                            if let Some(p) = node["attrs"]["panel"].as_str().filter(|p| {
                                !p.is_empty()
                                    && p.len() <= 3
                                    && p.chars().all(|c| c.is_ascii_alphabetic())
                            }) {
                                out.push_str(&run(p, RunStyle::default()));
                            }
                        }
                        None => out.push_str(&run("??", RunStyle::default())),
                    }
                }
                _ => out.push_str(&run(&plain_text(node), RunStyle::default())),
            }
            if let Some(change) = change {
                let piece = out.split_off(start);
                out.push_str(&self.tracked(&change, piece));
            }
        }
        for (_, n) in open {
            out.push_str(&comment_end(n));
        }
        out
    }

    /// Runs inside a Word tracked change: `<w:ins>` keeps them as they are;
    /// `<w:del>` needs its text as `w:delText`.
    fn tracked(&mut self, change: &Value, runs: String) -> String {
        // Word wants the change inside a hyperlink, not around it.
        if runs.starts_with("<w:hyperlink")
            && let (Some(open), Some(close)) = (runs.find('>'), runs.rfind("</w:hyperlink>"))
            && open < close
        {
            let inner = self.tracked(change, runs[open + 1..close].to_string());
            return format!("{}{inner}</w:hyperlink>", &runs[..=open]);
        }
        self.change_id += 1;
        let id = self.change_id;
        let author = xml(change["attrs"]["author"]
            .as_str()
            .filter(|a| !a.trim().is_empty())
            .unwrap_or("Scrift"));
        let date = change["attrs"]["date"]
            .as_str()
            .filter(|d| {
                d.len() >= 10
                    && d.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "-:.TZ+".contains(c))
            })
            .map(|d| format!(r#" w:date="{d}""#))
            .unwrap_or_default();
        if node_type(change) == "deletion" {
            let runs = runs
                .replace("<w:t>", "<w:delText>")
                .replace(
                    "<w:t xml:space=\"preserve\">",
                    "<w:delText xml:space=\"preserve\">",
                )
                .replace("</w:t>", "</w:delText>")
                .replace("<w:instrText", "<w:delInstrText")
                .replace("</w:instrText>", "</w:delInstrText>");
            format!(r#"<w:del w:id="{id}" w:author="{author}"{date}>{runs}</w:del>"#)
        } else {
            format!(r#"<w:ins w:id="{id}" w:author="{author}"{date}>{runs}</w:ins>"#)
        }
    }

    // ---- The package ----

    /// The page setup of the section written last: paper, margins, header and
    /// footer, columns.
    fn section_setup(&self) -> String {
        let l = self.layout;
        let (w_cm, h_cm) = crate::layout::paper_cm(&l.paper);
        let (page_w, page_h) = (
            (w_cm * 566.93).round() as i64,
            (h_cm * 566.93).round() as i64,
        );
        let (ml, mr) = self.margins_lr();
        let (mt, mb) = match l.margins.as_str() {
            "narrow" => (2.0 * CM, 2.0 * CM),
            "wide" => (3.0 * CM, 3.0 * CM),
            _ => (2.5 * CM, 2.5 * CM),
        };
        let (header_slots, footer_slots) = l.page_slots();
        let has = |slots: &Vec<Vec<crate::layout::Part>>| slots.iter().any(|s| !s.is_empty());
        let header_rel = has(&header_slots).then(|| "rIdHeader1".to_string());
        let footer_rel = has(&footer_slots).then(|| "rIdFooter1".to_string());
        let mirror = l.mirror_even && (header_rel.is_some() || footer_rel.is_some());
        let mut cols = if self.columns > 1 {
            format!(r#"<w:cols w:num="{}" w:space="340"/>"#, self.columns)
        } else {
            String::new()
        };
        // Layout → Line numbers, as Word's own line numbering.
        if l.line_numbers.on {
            cols = format!(
                r#"<w:lnNumType w:countBy="{}" w:distance="340" w:restart="{}"/>{cols}"#,
                l.line_numbers.every,
                if l.line_numbers.restart == "document" {
                    "continuous"
                } else {
                    "newPage"
                }
            );
        }
        format!(
            r#"<w:sectPr>{}{}<w:pgSz w:w="{page_w}" w:h="{page_h}"/><w:pgMar w:top="{:.0}" w:right="{:.0}" w:bottom="{:.0}" w:left="{:.0}" w:header="709" w:footer="709" w:gutter="0"/>{cols}{}</w:sectPr>"#,
            header_rel
                .as_ref()
                .map(|r| {
                    let even = if mirror {
                        r#"<w:headerReference w:type="even" r:id="rIdHeader2"/>"#
                    } else {
                        ""
                    };
                    format!(r#"{even}<w:headerReference w:type="default" r:id="{r}"/>"#)
                })
                .unwrap_or_default(),
            footer_rel
                .as_ref()
                .map(|r| {
                    let even = if mirror {
                        r#"<w:footerReference w:type="even" r:id="rIdFooter2"/>"#
                    } else {
                        ""
                    };
                    format!(r#"{even}<w:footerReference w:type="default" r:id="{r}"/>"#)
                })
                .unwrap_or_default(),
            mt,
            mr,
            mb,
            ml,
            if l.plain_first_page && !self.any_section {
                "<w:titlePg/>"
            } else {
                ""
            },
        )
    }

    /// From here on the pages have `n` columns: a section break, which in
    /// Word starts a new page and holds the setup of what is before it.
    fn set_columns(&mut self, n: u8) {
        if self.columns == n {
            return;
        }
        if !self.body.is_empty() {
            let sect = self.section_setup();
            let _ = write!(
                self.body,
                r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/>{sect}</w:pPr></w:p>"#
            );
            self.any_section = true;
            self.skip_break = true;
        }
        self.columns = n;
    }

    fn finish(self, title: &str) -> Result<Vec<u8>, String> {
        let l = self.layout;
        let sect = self.section_setup();
        let mut rels = self.rels.clone();
        let (header_slots, footer_slots) = l.page_slots();
        let has = |slots: &Vec<Vec<crate::layout::Part>>| slots.iter().any(|s| !s.is_empty());
        let header_rel = has(&header_slots).then(|| "rIdHeader1".to_string());
        let footer_rel = has(&footer_slots).then(|| "rIdFooter1".to_string());
        let mirror = l.mirror_even && (header_rel.is_some() || footer_rel.is_some());
        let document = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><w:body>{}{sect}</w:body></w:document>"#,
            self.body
        );

        let field = |instr: &str, shown: &str| {
            format!(
                r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> {} </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
                xml(instr),
                run(shown, RunStyle::default())
            )
        };
        let da = self.da;
        let page_number = || -> String {
            match l.page_number_format.as_str() {
                "page" => format!(
                    "{}{}",
                    run(if da { "Side " } else { "Page " }, RunStyle::default()),
                    field("PAGE", "1")
                ),
                "page-of" => format!(
                    "{}{}{}{}",
                    run(if da { "Side " } else { "Page " }, RunStyle::default()),
                    field("PAGE", "1"),
                    run(if da { " af " } else { " of " }, RunStyle::default()),
                    field("NUMPAGES", "1")
                ),
                "dash" => format!(
                    "{}{}{}",
                    run("– ", RunStyle::default()),
                    field("PAGE", "1"),
                    run(" –", RunStyle::default())
                ),
                _ => field("PAGE", "1"),
            }
        };
        let slot = |parts: &[crate::layout::Part]| -> String {
            use crate::layout::Part;
            parts
                .iter()
                .map(|p| match p {
                    Part::Text(t) => run(t, RunStyle::default()),
                    Part::Number => page_number(),
                    Part::Page => field("PAGE", "1"),
                    Part::Pages => field("NUMPAGES", "1"),
                    Part::Title => field("TITLE", ""),
                    Part::Authors => field("AUTHOR", ""),
                    Part::Section => field(r#"STYLEREF "heading 1""#, ""),
                    Part::Date => field(
                        if da {
                            r#"DATE \@ "d.M.yyyy""#
                        } else {
                            r#"DATE \@ "d MMMM yyyy""#
                        },
                        "",
                    ),
                })
                .collect()
        };
        // Left, centre and right on one line, with a centre and a right tab stop.
        let width = self.text_width().round() as i64;
        let line = |style: &str, slots: &[Vec<crate::layout::Part>], swap: bool| -> String {
            let (a, b) = if swap { (2, 0) } else { (0, 2) };
            format!(
                r#"<w:p><w:pPr><w:pStyle w:val="{style}"/><w:tabs><w:tab w:val="center" w:pos="{}"/><w:tab w:val="right" w:pos="{width}"/></w:tabs><w:jc w:val="left"/></w:pPr>{}{}{}{}{}</w:p>"#,
                width / 2,
                slot(&slots[a]),
                run("\t", RunStyle::default()),
                slot(&slots[1]),
                run("\t", RunStyle::default()),
                slot(&slots[b]),
            )
        };
        let hf = |tag: &str, inner: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:{tag} xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">{inner}</w:{tag}>"#
            )
        };
        let mut extra_files: Vec<(String, Vec<u8>)> = vec![];
        let rel = |kind: &str| {
            format!("http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}")
        };
        for (slots, tag, style, kind, present) in [
            (
                &header_slots,
                "hdr",
                "Header",
                "header",
                header_rel.is_some(),
            ),
            (
                &footer_slots,
                "ftr",
                "Footer",
                "footer",
                footer_rel.is_some(),
            ),
        ] {
            if !present {
                continue;
            }
            let cap = if kind == "header" { "Header" } else { "Footer" };
            extra_files.push((
                format!("word/{kind}1.xml"),
                hf(tag, &line(style, slots, false)).into_bytes(),
            ));
            rels.push((format!("rId{cap}1"), rel(kind), format!("{kind}1.xml")));
            if mirror {
                extra_files.push((
                    format!("word/{kind}2.xml"),
                    hf(tag, &line(style, slots, true)).into_bytes(),
                ));
                rels.push((format!("rId{cap}2"), rel(kind), format!("{kind}2.xml")));
            }
        }

        if !self.footnotes.is_empty() {
            let mut f = String::from(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:footnotes xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:footnote w:type="separator" w:id="-1"><w:p><w:r><w:separator/></w:r></w:p></w:footnote><w:footnote w:type="continuationSeparator" w:id="0"><w:p><w:r><w:continuationSeparator/></w:r></w:p></w:footnote>"#,
            );
            for (i, (text, da)) in self.footnotes.iter().enumerate() {
                let mut content = run(&format!(" {text}"), RunStyle::default());
                if *da != self.doc_da {
                    content = with_language(&content, *da);
                }
                let _ = write!(
                    f,
                    r#"<w:footnote w:id="{}"><w:p><w:pPr><w:pStyle w:val="FootnoteText"/></w:pPr><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r>{}</w:p></w:footnote>"#,
                    i + 1,
                    content
                );
            }
            f.push_str("</w:footnotes>");
            extra_files.push(("word/footnotes.xml".into(), f.into_bytes()));
            rels.push((
                "rIdFootnotes".into(),
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes"
                    .into(),
                "footnotes.xml".into(),
            ));
        }
        if !self.comment_ids.is_empty() {
            let mut c = String::from(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:comments xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
            );
            for (n, id) in self.comment_ids.iter().enumerate() {
                let data = &self.comment_data[id];
                let author = data["author"].as_str().unwrap_or("Scrift");
                let initials: String = author
                    .split_whitespace()
                    .filter_map(|w| w.chars().next())
                    .take(2)
                    .collect();
                // Word wants whole seconds: 2026-12-02T10:00:00Z
                let date = data["created"].as_str().unwrap_or("");
                let date = match date.split_once('.') {
                    Some((whole, _)) if date.ends_with('Z') => format!("{whole}Z"),
                    _ => date.to_string(),
                };
                let _ = write!(
                    c,
                    r#"<w:comment w:id="{n}" w:author="{}" w:date="{}" w:initials="{}">"#,
                    xml(author),
                    xml(&date),
                    xml(&initials)
                );
                let mut paras = vec![data["text"].as_str().unwrap_or("").to_string()];
                for r in data["replies"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
                    paras.push(format!(
                        "{}: {}",
                        r["author"].as_str().unwrap_or(""),
                        r["text"].as_str().unwrap_or("")
                    ));
                }
                for (i, p) in paras.iter().enumerate() {
                    let marker = if i == 0 {
                        r#"<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:annotationRef/></w:r>"#
                    } else {
                        ""
                    };
                    let _ = write!(
                        c,
                        r#"<w:p><w:pPr><w:pStyle w:val="CommentText"/></w:pPr>{marker}{}</w:p>"#,
                        run(p, RunStyle::default())
                    );
                }
                c.push_str("</w:comment>");
            }
            c.push_str("</w:comments>");
            extra_files.push(("word/comments.xml".into(), c.into_bytes()));
            rels.push((
                "rIdComments".into(),
                "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments"
                    .into(),
                "comments.xml".into(),
            ));
        }
        let mut doc_rels = String::from(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering" Target="numbering.xml"/><Relationship Id="rId3" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/>"#,
        );
        for (id, kind, target) in &rels {
            match kind.strip_suffix("|external") {
                Some(k) => {
                    let _ = write!(
                        doc_rels,
                        r#"<Relationship Id="{id}" Type="{k}" Target="{}" TargetMode="External"/>"#,
                        xml(target)
                    );
                }
                None => {
                    let _ = write!(
                        doc_rels,
                        r#"<Relationship Id="{id}" Type="{kind}" Target="{}"/>"#,
                        xml(target)
                    );
                }
            }
        }
        doc_rels.push_str("</Relationships>");

        let mut files: Vec<(String, Vec<u8>)> = vec![
            (
                "[Content_Types].xml".into(),
                CONTENT_TYPES.as_bytes().to_vec(),
            ),
            ("_rels/.rels".into(), ROOT_RELS.as_bytes().to_vec()),
            (
                "docProps/core.xml".into(),
                core_props(title, &l.info, if self.da { "da" } else { "en" }).into_bytes(),
            ),
            ("word/document.xml".into(), document.into_bytes()),
            (
                "word/styles.xml".into(),
                with_table_sizes(styles(l, self.da), &self.table_sizes).into_bytes(),
            ),
            (
                "word/numbering.xml".into(),
                numbering(&self.abstract_lists, &self.nums).into_bytes(),
            ),
            (
                "word/settings.xml".into(),
                // Different headers on even pages need Word's odd/even setting.
                if l.mirror_even {
                    SETTINGS.replacen(
                        r#"<w:defaultTabStop w:val="709"/>"#,
                        r#"<w:defaultTabStop w:val="709"/><w:evenAndOddHeaders/>"#,
                        1,
                    )
                } else {
                    SETTINGS.to_string()
                }
                .into_bytes(),
            ),
            ("word/_rels/document.xml.rels".into(), doc_rels.into_bytes()),
        ];
        files.extend(extra_files);
        files.extend(self.media);

        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let deflate = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let stored = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, data) in files {
                let opts = if name.ends_with(".png") {
                    stored
                } else {
                    deflate
                };
                zip.start_file(name, opts).map_err(|e| e.to_string())?;
                zip.write_all(&data).map_err(|e| e.to_string())?;
            }
            zip.finish().map_err(|e| e.to_string())?;
        }
        Ok(buf.into_inner())
    }
}

/// Ends a comment range and places the comment's marker.
fn comment_end(n: usize) -> String {
    format!(
        r#"<w:commentRangeEnd w:id="{n}"/><w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="{n}"/></w:r>"#
    )
}

/// An inline picture in a run.
fn drawing_xml(n: usize, rid: &str, cx: i64, cy: i64, name: &str) -> String {
    format!(
        r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{n}" name="{name}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{n}" name="{name}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
    )
}

/// Word bookmark names: letters, digits and _, at most 40 characters.
fn bookmark_name(label: &str) -> String {
    let name = format!(
        "_td_{}",
        label
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
    );
    name.chars().take(40).collect()
}

/// A Word cross-reference field (REF) to a bookmark, showing `shown`.
/// The bookmark around a caption's number only, without "Figure".
fn number_bookmark(label: &str) -> String {
    let mut name: String = bookmark_name(label).chars().take(38).collect();
    name.push_str("_n");
    name
}

fn ref_field(bookmark: &str, shown: &str) -> String {
    format!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> REF {bookmark} \h </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>{}<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        run(shown, RunStyle::default())
    )
}

fn collect_citations<'v>(node: &'v Value, out: &mut Vec<&'v Value>) {
    if node_type(node) == "citation" {
        out.push(node);
    }
    for c in children(node) {
        collect_citations(c, out);
    }
}

/// Rendered citation text as runs with italics/bold, as the style asks.
fn runs_of(children: &ElemChildren) -> Vec<(String, RunStyle)> {
    let mut out = vec![];
    for c in &children.0 {
        child_runs(c, &mut out, Formatting::default());
    }
    out
}

fn child_runs(child: &ElemChild, out: &mut Vec<(String, RunStyle)>, _parent: Formatting) {
    let style_of = |f: &Formatting| RunStyle {
        italic: f.font_style == FontStyle::Italic,
        bold: f.font_weight == FontWeight::Bold,
        sup: f.vertical_align == VerticalAlign::Sup,
        sub: f.vertical_align == VerticalAlign::Sub,
        ..Default::default()
    };
    match child {
        ElemChild::Text(t) => out.push((t.text.clone(), style_of(&t.formatting))),
        ElemChild::Elem(e) => {
            for c in &e.children.0 {
                child_runs(c, out, Formatting::default());
            }
        }
        ElemChild::Markup(m) => out.push((m.clone(), RunStyle::default())),
        ElemChild::Link { text, .. } => out.push((text.text.clone(), style_of(&text.formatting))),
        ElemChild::Transparent { .. } => {}
    }
}

// ---- Fixed parts of the package ----

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/><Override PartName="/word/comments.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml"/><Override PartName="/word/footnotes.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/header2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/footer2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;

/// Word refreshes the table of contents and other fields when the file is
/// opened (it asks first).
const SETTINGS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:updateFields w:val="true"/><w:defaultTabStop w:val="709"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#;

/// The Word file's properties (File → Info in Word): from the document's
/// own (File → Info in Scrift), with the title as a fallback.
fn core_props(title: &str, info: &crate::layout::DocumentInfo, lang: &str) -> String {
    let info = info.sanitized();
    let title = if info.title.is_empty() {
        title
    } else {
        &info.title
    };
    let creator = if info.authors.is_empty() {
        "Scrift".to_string()
    } else {
        info.authors.join("; ")
    };
    let mut extra = String::new();
    if !info.subject.is_empty() {
        let _ = write!(extra, "<dc:subject>{}</dc:subject>", xml(&info.subject));
    }
    if !info.description.is_empty() {
        let _ = write!(
            extra,
            "<dc:description>{}</dc:description>",
            xml(&info.description)
        );
    }
    if !info.keywords.is_empty() {
        let _ = write!(
            extra,
            "<cp:keywords>{}</cp:keywords>",
            xml(&info.keywords.join(", "))
        );
    }
    let _ = write!(
        extra,
        "<dc:language>{}</dc:language>",
        if lang == "da" { "da-DK" } else { "en-GB" }
    );
    let created = info
        .created
        .get(..19)
        .filter(|d| d.chars().all(|c| c.is_ascii_digit() || "-:T".contains(c)));
    if let Some(d) = created {
        let _ = write!(
            extra,
            r#"<dcterms:created xsi:type="dcterms:W3CDTF">{d}Z</dcterms:created>"#
        );
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:title>{}</dc:title><dc:creator>{}</dc:creator>{extra}</cp:coreProperties>"#,
        xml(title),
        xml(&creator)
    )
}

/// Run properties (font, weight, style, colour, size) of a resolved style.
fn style_rpr(r: &ResolvedStyle) -> String {
    let f = word_font(&r.font);
    let sz = (r.size * 2.0).round() as i64;
    format!(
        r#"<w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>{}{}{}<w:color w:val="{}"/><w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr>"#,
        if r.bold {
            "<w:b/>"
        } else {
            r#"<w:b w:val="0"/>"#
        },
        if r.italic {
            "<w:i/>"
        } else {
            r#"<w:i w:val="0"/>"#
        },
        if r.small_caps { "<w:smallCaps/>" } else { "" },
        r.color.trim_start_matches('#').to_uppercase(),
    )
}

/// Home → Paragraph settings of one paragraph as Word paragraph properties
/// (in the order Word requires: spacing, indent, alignment).
fn paragraph_ppr(attrs: &Value) -> String {
    let num = |k: &str| attrs[k].as_f64().filter(|v| v.is_finite());
    let mut spacing = String::new();
    if let Some(v) = num("spaceBefore") {
        let _ = write!(spacing, r#" w:before="{}""#, twips(v.clamp(0.0, 200.0)));
    }
    if let Some(v) = num("spaceAfter") {
        let _ = write!(spacing, r#" w:after="{}""#, twips(v.clamp(0.0, 200.0)));
    }
    if let Some(m) = num("lineHeight") {
        let _ = write!(
            spacing,
            r#" w:line="{}" w:lineRule="auto""#,
            (240.0 * m.clamp(0.8, 3.0) * 1.1).round() as i64
        );
    }
    let mut out = String::new();
    if !spacing.is_empty() {
        let _ = write!(out, "<w:spacing{spacing}/>");
    }
    match attrs["indent"].as_bool() {
        Some(false) => out.push_str(r#"<w:ind w:firstLine="0"/>"#),
        // Tab on the paragraph: 1.27 cm, Word's own tab.
        Some(true) => out.push_str(r#"<w:ind w:firstLine="720"/>"#),
        None => {}
    }
    if let Some(a) = attrs["textAlign"]
        .as_str()
        .filter(|a| ["left", "center", "right", "justify"].contains(a))
    {
        out.push_str(word_jc(a));
    }
    out
}

fn word_jc(align: &str) -> &'static str {
    match align {
        "justify" => r#"<w:jc w:val="both"/>"#,
        "center" => r#"<w:jc w:val="center"/>"#,
        "right" => r#"<w:jc w:val="right"/>"#,
        _ => r#"<w:jc w:val="left"/>"#,
    }
}

fn twips(pt: f64) -> i64 {
    (pt * 20.0).round() as i64
}

/// Adds a "Table Text 9pt"-style paragraph style for each table size used.
fn with_table_sizes(styles: String, sizes: &std::collections::BTreeSet<i64>) -> String {
    let mut extra = String::new();
    for hp in sizes {
        let pt = *hp as f64 / 2.0;
        let _ = write!(
            extra,
            r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="TableText{hp}"><w:name w:val="Table Text {pt}pt"/><w:basedOn w:val="TableText"/><w:rPr><w:sz w:val="{hp}"/><w:szCs w:val="{hp}"/></w:rPr></w:style>"#
        );
    }
    styles.replacen("</w:styles>", &format!("{extra}</w:styles>"), 1)
}

fn styles(l: &Layout, da: bool) -> String {
    let resolved = l.resolved_styles();
    let get = |k: &str| {
        resolved
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    let body = get("body");
    let line = (240.0 * body.leading * 1.1).round() as i64;
    let after = twips(body.below);
    let indent = (body.indent * 567.0).round() as i64;
    let jc = word_jc(&body.align);
    let title = get("title");
    let mut s = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault>{}</w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after="{after}" w:line="{line}" w:lineRule="auto"/></w:pPr></w:pPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/><w:pPr><w:ind w:firstLine="{indent}"/>{jc}</w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Title"><w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:before="{}" w:after="{}"/><w:ind w:firstLine="0"/>{}</w:pPr>{}</w:style>
"#,
        style_rpr(&body).replace(
            "</w:rPr>",
            &format!(
                r#"<w:lang w:val="{}"/></w:rPr>"#,
                language::word_tag(lang_code(da))
            )
        ),
        twips(title.above),
        twips(title.below),
        word_jc(&title.align),
        style_rpr(&title),
    );
    for i in 0..4 {
        let n = i + 1;
        let h = get(&format!("heading{n}"));
        let _ = writeln!(
            s,
            r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/><w:spacing w:before="{}" w:after="{}"/><w:ind w:firstLine="0"/>{}<w:outlineLvl w:val="{i}"/></w:pPr>{}</w:style>"#,
            twips(h.above),
            twips(h.below),
            word_jc(if h.align == "justify" {
                "left"
            } else {
                &h.align
            }),
            style_rpr(&h),
        );
    }
    let hanging = if l.references.hanging_indent {
        r#"<w:ind w:left="567" w:hanging="567"/>"#
    } else {
        r#"<w:ind w:left="567" w:hanging="567" w:firstLine="0"/>"#
    };
    let (caption, quote, table, refs, foot) = (
        get("caption"),
        get("quote"),
        get("table"),
        get("references"),
        get("footnote"),
    );
    let caption_style = format!(
        r#"<w:pPr><w:spacing w:before="120" w:after="240"/><w:ind w:firstLine="0"/>{}</w:pPr>{}"#,
        word_jc(&caption.align),
        style_rpr(&caption)
    );
    let quote_style = format!(
        r#"<w:pPr><w:spacing w:before="{}" w:after="{}"/><w:ind w:left="567" w:right="567" w:firstLine="0"/>{}</w:pPr>{}"#,
        twips(quote.above),
        twips(quote.below),
        word_jc(&quote.align),
        style_rpr(&quote)
    );
    let table_style = format!(
        r#"<w:pPr><w:spacing w:before="20" w:after="20" w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/>{}</w:pPr>{}"#,
        word_jc(&table.align),
        style_rpr(&table)
    );
    let bib_style = format!(
        r#"<w:pPr><w:spacing w:after="{}"/>{hanging}{}</w:pPr>{}"#,
        twips(refs.below),
        word_jc(&refs.align),
        style_rpr(&refs)
    );
    let foot_style = format!(
        r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/><w:ind w:firstLine="0"/>{}</w:pPr>{}"#,
        word_jc(&foot.align),
        style_rpr(&foot)
    );
    let _ = write!(
        s,
        r#"<w:style w:type="paragraph" w:styleId="TOCHeading"><w:name w:val="TOC Heading"/><w:basedOn w:val="Heading1"/><w:next w:val="Normal"/><w:pPr><w:outlineLvl w:val="9"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Caption"><w:name w:val="caption"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/>{caption_style}</w:style>
<w:style w:type="paragraph" w:styleId="Figure"><w:name w:val="Figure"/><w:basedOn w:val="Normal"/><w:next w:val="Caption"/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="0"/><w:ind w:firstLine="0"/><w:jc w:val="center"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="Quote"><w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/>{quote_style}</w:style>
<w:style w:type="paragraph" w:styleId="ListParagraph"><w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/><w:qFormat/><w:pPr><w:spacing w:after="60"/><w:ind w:left="720" w:firstLine="0"/><w:contextualSpacing/><w:jc w:val="left"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="TableText"><w:name w:val="Table Text"/><w:basedOn w:val="Normal"/>{table_style}</w:style>
<w:style w:type="paragraph" w:styleId="Bibliography"><w:name w:val="Bibliography"/><w:basedOn w:val="Normal"/>{bib_style}</w:style>
<w:style w:type="paragraph" w:styleId="Code"><w:name w:val="Code"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/><w:ind w:firstLine="0"/><w:jc w:val="left"/></w:pPr><w:rPr><w:rFonts w:ascii="Consolas" w:hAnsi="Consolas"/><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Header"><w:name w:val="header"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:firstLine="0"/></w:pPr><w:rPr><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Footer"><w:name w:val="footer"/><w:basedOn w:val="Normal"/><w:pPr><w:ind w:firstLine="0"/></w:pPr><w:rPr><w:sz w:val="18"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TOC1"><w:name w:val="toc 1"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="60"/><w:ind w:firstLine="0"/></w:pPr><w:rPr><w:b/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="TOC2"><w:name w:val="toc 2"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="40"/><w:ind w:left="240" w:firstLine="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="TOC3"><w:name w:val="toc 3"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:pPr><w:spacing w:after="40"/><w:ind w:left="480" w:firstLine="0"/></w:pPr></w:style>
<w:style w:type="paragraph" w:styleId="FootnoteText"><w:name w:val="footnote text"/><w:basedOn w:val="Normal"/>{foot_style}</w:style>
<w:style w:type="paragraph" w:styleId="CommentText"><w:name w:val="annotation text"/><w:basedOn w:val="Normal"/><w:pPr><w:spacing w:after="0"/><w:ind w:firstLine="0"/><w:jc w:val="left"/></w:pPr><w:rPr><w:sz w:val="20"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="CommentReference"><w:name w:val="annotation reference"/><w:rPr><w:sz w:val="16"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="FootnoteReference"><w:name w:val="footnote reference"/><w:rPr><w:vertAlign w:val="superscript"/></w:rPr></w:style>
<w:style w:type="character" w:styleId="Hyperlink"><w:name w:val="Hyperlink"/><w:rPr><w:color w:val="0563C1"/><w:u w:val="single"/></w:rPr></w:style>
</w:styles>"#
    );
    s
}

fn numbering(lists: &[ListKind], nums: &[(usize, u64)]) -> String {
    let mut s = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    );
    for (i, kind) in lists.iter().enumerate() {
        let _ = write!(
            s,
            r#"<w:abstractNum w:abstractNumId="{i}"><w:multiLevelType w:val="hybridMultilevel"/>"#
        );
        for lvl in 0..9 {
            let left = 720 + lvl * 360;
            let (fmt, text) = match kind {
                ListKind::Bullet(m) => {
                    let ch = match (m.as_str(), lvl % 3) {
                        ("dash", _) => "–",
                        ("circle", _) => "◦",
                        ("square", _) => "▪",
                        ("arrow", _) => "‣",
                        (_, 0) => "•",
                        (_, 1) => "–",
                        _ => "◦",
                    };
                    ("bullet", ch.to_string())
                }
                ListKind::Ordered(n) => {
                    let (fmt, suffix) = match n.as_str() {
                        "1)" => ("decimal", ")"),
                        "a)" => ("lowerLetter", ")"),
                        "a." => ("lowerLetter", "."),
                        "i." => ("lowerRoman", "."),
                        "A." => ("upperLetter", "."),
                        "I." => ("upperRoman", "."),
                        _ => ("decimal", "."),
                    };
                    (fmt, format!("%{}{suffix}", lvl + 1))
                }
            };
            let _ = write!(
                s,
                r#"<w:lvl w:ilvl="{lvl}"><w:start w:val="1"/><w:numFmt w:val="{fmt}"/><w:lvlText w:val="{}"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="{left}" w:hanging="360"/></w:pPr></w:lvl>"#,
                xml(&text)
            );
        }
        s.push_str("</w:abstractNum>");
    }
    for (n, (abs, start)) in nums.iter().enumerate() {
        let id = n + 1;
        // Each list starts again, at 1 or its own first number.
        let _ = write!(
            s,
            r#"<w:num w:numId="{id}"><w:abstractNumId w:val="{abs}"/><w:lvlOverride w:ilvl="0"><w:startOverride w:val="{start}"/></w:lvlOverride></w:num>"#
        );
    }
    s.push_str("</w:numbering>");
    s
}
