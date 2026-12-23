//! The look of a document: the design (Paper, Journal, Thesis, Report) and
//! every setting on the Layout tab. Picking a design fills in all settings
//! at once; each can then be changed by hand. Saved in the document's
//! settings and turned into Typst set and show rules by [`setup`].

use std::fmt::Write;

use serde::{Deserialize, Serialize};

use crate::convert::string_literal;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    /// `paper`, `journal`, `thesis` or `report`.
    pub design: String,
    /// `a4` or `us-letter`.
    pub paper: String,
    /// `normal`, `narrow` or `wide`.
    pub margins: String,
    pub body_font: String,
    /// Empty: the body font.
    pub heading_font: String,
    /// Body text size in pt (9–14).
    pub font_size: f64,
    /// `single`, `onehalf` or `double`.
    pub line_spacing: String,
    pub justify: bool,
    /// `indent` (first line, LaTeX style) or `space` (blank space between).
    pub paragraphs: String,
    /// Settings version: older documents are brought up to date once.
    /// 1: paragraphs are no longer indented by default.
    #[serde(default)]
    pub version: u32,
    /// 1–3. A section can have its own number (see `columns`).
    pub columns: u8,
    /// `1.1`, `1.1.`, `I.A.1`, `A.1` or `none`.
    pub numbering: String,
    /// Levels that get numbers (1–4); deeper headings are unnumbered.
    pub numbered_depth: u8,
    /// Heading 1 to Heading 4.
    pub headings: Vec<HeadingStyle>,
    /// Each Heading 1 starts on a new page.
    pub chapter_new_page: bool,
    /// The title and what follows it (up to the first heading or contents)
    /// get a page of their own.
    pub title_page: bool,
    /// `bottom-center`, `bottom-right`, `top-right` or `none`.
    pub page_numbers: String,
    /// `1`, `page` ("Page 3"), `page-of` ("Page 3 of 12") or `dash` ("– 3 –").
    pub page_number_format: String,
    /// No header or page number on the first page.
    pub plain_first_page: bool,
    /// Older single header text; moved into `header` when loaded.
    pub header_text: String,
    /// `left`, `center` or `right`.
    pub header_align: String,
    /// Left, centre and right of the header: text with the fields {page},
    /// {pages}, {title}, {section} and {date}.
    pub header: Vec<String>,
    /// Left, centre and right of the footer.
    pub footer: Vec<String>,
    /// Left and right swap on even pages (printing on both sides).
    pub mirror_even: bool,
    pub contents: ContentsStyle,
    pub references: ReferencesStyle,
    /// Bullet and numbered lists (Layout → Lists).
    pub lists: ListsStyle,
    /// Changes made in the style editor, on top of the design.
    pub styles: Styles,
    /// Layout → Line numbers.
    pub line_numbers: LineNumbers,
    /// File → Info: the document's properties, written into the PDF's and
    /// the Word copy's metadata. Kept with the layout so that editing
    /// together shares them and a design change keeps them.
    pub info: DocumentInfo,
    /// R blocks show their code as well as their results, unless a block
    /// says otherwise. Off: most reports leave the code out.
    pub r_show_code: bool,
    /// References → Abbreviations: explanations, and whether to point out
    /// abbreviations that are not explained.
    pub abbreviations: crate::abbreviations::Settings,
}

/// Numbers in the margin beside the lines, as journals ask of manuscripts
/// under review. Typst numbers the lines itself (`par.line`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LineNumbers {
    pub on: bool,
    /// 1: every line; 5: every fifth line.
    pub every: u32,
    /// `page` (start again on each page) or `document` (run on).
    pub restart: String,
    /// Left out: no numbers on the front page, the reference list or tables.
    pub skip_front: bool,
    pub skip_references: bool,
    pub skip_tables: bool,
}

impl Default for LineNumbers {
    fn default() -> Self {
        Self {
            on: false,
            every: 1,
            restart: "page".into(),
            skip_front: true,
            skip_references: true,
            skip_tables: true,
        }
    }
}

/// The document's properties (File → Info). Empty fields are left out of
/// the metadata; an empty title falls back to the front page or the Title
/// paragraph, as before.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct DocumentInfo {
    pub title: String,
    /// One name per entry.
    pub authors: Vec<String>,
    pub subject: String,
    pub keywords: Vec<String>,
    pub description: String,
    /// When the document was first made (ISO 8601), set by the app.
    pub created: String,
}

impl DocumentInfo {
    /// Trimmed, without empty entries, and of a sensible length.
    pub fn sanitized(&self) -> DocumentInfo {
        let line = |s: &str, max: usize| -> String {
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(max)
                .collect::<String>()
                .trim()
                .to_string()
        };
        let list = |v: &[String]| -> Vec<String> {
            v.iter()
                .map(|x| line(x, 200))
                .filter(|x| !x.is_empty())
                .take(50)
                .collect()
        };
        DocumentInfo {
            title: line(&self.title, 500),
            authors: list(&self.authors),
            subject: line(&self.subject, 500),
            keywords: list(&self.keywords),
            description: self
                .description
                .chars()
                .take(4000)
                .collect::<String>()
                .trim()
                .to_string(),
            created: line(&self.created, 40),
        }
    }
}

/// How one kind of text looks. A setting left empty keeps what the design
/// gives it, so changing the design still changes everything not set here.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// pt
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    /// `#rrggbb`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub small_caps: Option<bool>,
    /// `left`, `center`, `right` or `justify`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub align: Option<String>,
    /// Space above and below in pt (for body text: extra space between paragraphs).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<f64>,
    /// First-line indent in cm (body text); 0 turns it off.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indent: Option<f64>,
    /// Line spacing as a multiple: 1 single, 1.5, 2 double.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leading: Option<f64>,
}

/// The style editor's changes, one [`Look`] per kind of text.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Styles {
    pub body: Look,
    pub title: Look,
    /// Heading 1 to Heading 4.
    pub headings: Vec<Look>,
    pub quote: Look,
    pub caption: Look,
    pub footnote: Look,
    pub references: Look,
    pub table: Look,
}

impl Default for Styles {
    fn default() -> Self {
        let n = Look::default;
        Styles {
            body: n(),
            title: n(),
            headings: vec![n(), n(), n(), n()],
            quote: n(),
            caption: n(),
            footnote: n(),
            references: n(),
            table: n(),
        }
    }
}

/// Every style with all its values filled in, as the style editor shows them.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedStyle {
    pub font: String,
    pub size: f64,
    pub color: String,
    pub bold: bool,
    pub italic: bool,
    pub small_caps: bool,
    pub align: String,
    pub above: f64,
    pub below: f64,
    pub indent: f64,
    pub leading: f64,
}

impl Look {
    fn sanitized(&self) -> Look {
        let clean_color = |c: &Option<String>| {
            c.as_deref()
                .and_then(crate::convert::css_color)
                .and(c.clone())
        };
        Look {
            font: self
                .font
                .as_deref()
                .map(|f| clean_font(f, ""))
                .filter(|f| !f.is_empty()),
            size: self
                .size
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(4.0, 96.0)),
            color: clean_color(&self.color),
            bold: self.bold,
            italic: self.italic,
            small_caps: self.small_caps,
            align: self
                .align
                .clone()
                .filter(|a| ["left", "center", "right", "justify"].contains(&a.as_str())),
            above: self
                .above
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 200.0)),
            below: self
                .below
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 200.0)),
            indent: self
                .indent
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 5.0)),
            leading: self
                .leading
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.8, 3.0)),
        }
    }

    /// `look` with `base` underneath: values not set in `self` come from `base`.
    fn over(&self, base: &ResolvedStyle) -> ResolvedStyle {
        ResolvedStyle {
            font: self.font.clone().unwrap_or_else(|| base.font.clone()),
            size: self.size.unwrap_or(base.size),
            color: self.color.clone().unwrap_or_else(|| base.color.clone()),
            bold: self.bold.unwrap_or(base.bold),
            italic: self.italic.unwrap_or(base.italic),
            small_caps: self.small_caps.unwrap_or(base.small_caps),
            align: self.align.clone().unwrap_or_else(|| base.align.clone()),
            above: self.above.unwrap_or(base.above),
            below: self.below.unwrap_or(base.below),
            indent: self.indent.unwrap_or(base.indent),
            leading: self.leading.unwrap_or(base.leading),
        }
    }
}

/// Typst's gap between lines (em) for a line spacing multiple.
pub fn leading_em(multiple: f64) -> f64 {
    0.65 + (multiple - 1.0) * 0.95
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct HeadingStyle {
    /// Size in pt.
    pub size: f64,
    pub bold: bool,
    pub italic: bool,
    pub small_caps: bool,
    /// Space above and below, in em.
    pub above: f64,
    pub below: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ContentsStyle {
    /// Empty: "Contents" / "Indhold".
    pub title: String,
    /// Dot leaders between the text and the page number.
    pub dots: bool,
    /// `right`, `inline` (next to the text) or `none`.
    pub page_numbers: String,
    /// Indent per level, in em.
    pub indent: f64,
    pub bold_top_level: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct ReferencesStyle {
    /// Empty: "References" / "Litteratur".
    pub title: String,
    /// Size in pt; 0 means the body size.
    pub font_size: f64,
    /// `compact`, `normal` or `spacious`.
    pub spacing: String,
    pub hanging_indent: bool,
    /// The title is a numbered Heading 1, like the document's own headings.
    pub numbered: bool,
}

/// Bullet and numbered lists. Lines inside items follow the body text's
/// line spacing; these settings add to it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct ListsStyle {
    /// Extra space between items, in pt (0: items as close as lines).
    pub item_spacing: f64,
    /// Extra space before and after a list, in pt.
    pub around: f64,
    /// Indent of the bullet or number from the margin, in em.
    pub indent: f64,
    /// Gap between the bullet or number and the text, in em (0: Typst's
    /// own, 0.5 em).
    pub gap: f64,
}

impl Default for HeadingStyle {
    fn default() -> Self {
        Self {
            size: 12.0,
            bold: true,
            italic: false,
            small_caps: false,
            above: 1.4,
            below: 0.8,
        }
    }
}

impl Default for ContentsStyle {
    fn default() -> Self {
        Self {
            title: String::new(),
            dots: true,
            page_numbers: "right".into(),
            indent: 1.5,
            bold_top_level: true,
        }
    }
}

impl Default for ReferencesStyle {
    fn default() -> Self {
        Self {
            title: String::new(),
            font_size: 0.0,
            spacing: "normal".into(),
            hanging_indent: false,
            numbered: true,
        }
    }
}

impl Default for Layout {
    fn default() -> Self {
        Layout::preset("paper")
    }
}

pub const DESIGNS: [&str; 4] = ["paper", "journal", "thesis", "report"];

/// The current settings version (see `Layout::version`).
pub const LAYOUT_VERSION: u32 = 1;

/// Where the page number can go.
pub const PAGE_NUMBER_PLACES: [&str; 7] = [
    "top-left",
    "top-center",
    "top-right",
    "bottom-left",
    "bottom-center",
    "bottom-right",
    "none",
];

/// A piece of a header or footer slot.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Text(String),
    /// The page number, written as the page number format says.
    Number,
    Page,
    Pages,
    Title,
    /// The authors from File → Info.
    Authors,
    /// The current Heading 1.
    Section,
    Date,
}

/// Splits slot text into text and fields ({page} {pages} {title} {section} {date}).
pub fn parse_slot(text: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        let field = rest[i..]
            .find('}')
            .map(|j| (&rest[i + 1..i + j], i + j + 1));
        let part = field.and_then(|(name, end)| {
            let p = match name.trim().to_lowercase().as_str() {
                "page" | "side" => Part::Page,
                "pages" | "sider" => Part::Pages,
                "title" | "titel" => Part::Title,
                "author" | "authors" | "forfatter" | "forfattere" => Part::Authors,
                "section" | "chapter" | "afsnit" | "kapitel" => Part::Section,
                "date" | "dato" => Part::Date,
                _ => return None,
            };
            Some((p, end))
        });
        match part {
            Some((p, end)) => {
                if i > 0 {
                    out.push(Part::Text(rest[..i].to_string()));
                }
                out.push(p);
                rest = &rest[end..];
            }
            None => {
                out.push(Part::Text(rest[..=i].to_string()));
                rest = &rest[i + 1..];
            }
        }
    }
    if !rest.is_empty() {
        out.push(Part::Text(rest.to_string()));
    }
    // Neighbouring text pieces belong together.
    let mut merged: Vec<Part> = Vec::new();
    for p in out {
        match (merged.last_mut(), p) {
            (Some(Part::Text(a)), Part::Text(b)) => a.push_str(&b),
            (_, p) => merged.push(p),
        }
    }
    merged
}

impl Layout {
    /// The header's and footer's three slots (left, centre, right) as parts,
    /// with the page number added where the Layout tab puts it.
    pub fn page_slots(&self) -> (Vec<Vec<Part>>, Vec<Vec<Part>>) {
        let l = self.sanitized();
        let mut header: Vec<Vec<Part>> = l.header.iter().map(|t| parse_slot(t)).collect();
        let mut footer: Vec<Vec<Part>> = l.footer.iter().map(|t| parse_slot(t)).collect();
        if let Some((top, side)) = l.page_numbers.split_once('-') {
            let i = match side {
                "left" => 0,
                "center" => 1,
                _ => 2,
            };
            let slot = if top == "top" {
                &mut header[i]
            } else {
                &mut footer[i]
            };
            if !slot.is_empty() {
                slot.push(Part::Text("\u{2003}".into()));
            }
            slot.push(Part::Number);
        }
        (header, footer)
    }
}

fn h(size: f64, bold: bool, italic: bool, above: f64, below: f64) -> HeadingStyle {
    HeadingStyle {
        size,
        bold,
        italic,
        small_caps: false,
        above,
        below,
    }
}

impl Layout {
    /// The settings of a built-in design. Unknown names give Paper.
    pub fn preset(design: &str) -> Layout {
        let paper = Layout {
            design: "paper".into(),
            paper: "a4".into(),
            margins: "normal".into(),
            body_font: "New Computer Modern".into(),
            heading_font: String::new(),
            font_size: 11.0,
            line_spacing: "single".into(),
            justify: true,
            // Spaced paragraphs, no first-line indent, as in Word. A first-line
            // indent is a setting (Styles…) or Tab on the paragraph itself.
            paragraphs: "space".into(),
            version: LAYOUT_VERSION,
            columns: 1,
            numbering: "1.1".into(),
            numbered_depth: 3,
            headings: vec![
                h(14.0, true, false, 1.4, 0.8),
                h(12.0, true, false, 1.3, 0.7),
                h(11.0, true, false, 1.2, 0.6),
                h(11.0, false, true, 1.1, 0.5),
            ],
            chapter_new_page: false,
            title_page: false,
            page_numbers: "bottom-center".into(),
            page_number_format: "1".into(),
            plain_first_page: false,
            header_text: String::new(),
            header_align: "right".into(),
            header: vec![String::new(), String::new(), String::new()],
            footer: vec![String::new(), String::new(), String::new()],
            mirror_even: false,
            contents: ContentsStyle::default(),
            references: ReferencesStyle::default(),
            lists: ListsStyle::default(),
            styles: Styles::default(),
            line_numbers: LineNumbers::default(),
            info: DocumentInfo::default(),
            r_show_code: false,
            abbreviations: Default::default(),
        };
        match design {
            "journal" => Layout {
                design: "journal".into(),
                margins: "narrow".into(),
                body_font: "Libertinus Serif".into(),
                font_size: 10.0,
                columns: 2,
                headings: vec![
                    HeadingStyle {
                        small_caps: true,
                        ..h(11.0, true, false, 1.2, 0.6)
                    },
                    h(10.0, true, false, 1.1, 0.5),
                    h(10.0, false, true, 1.0, 0.4),
                    h(10.0, false, true, 0.9, 0.4),
                ],
                page_numbers: "bottom-center".into(),
                references: ReferencesStyle {
                    font_size: 9.0,
                    spacing: "compact".into(),
                    ..Default::default()
                },
                ..paper
            },
            "thesis" => Layout {
                design: "thesis".into(),
                margins: "wide".into(),
                font_size: 12.0,
                line_spacing: "onehalf".into(),
                numbered_depth: 3,
                headings: vec![
                    h(20.0, true, false, 0.0, 1.6),
                    h(14.0, true, false, 1.6, 0.8),
                    h(12.0, true, false, 1.4, 0.6),
                    h(12.0, false, true, 1.2, 0.5),
                ],
                chapter_new_page: true,
                title_page: true,
                page_numbers: "bottom-center".into(),
                plain_first_page: true,
                references: ReferencesStyle {
                    hanging_indent: true,
                    ..Default::default()
                },
                ..paper
            },
            "report" => Layout {
                design: "report".into(),
                body_font: "Source Serif 4".into(),
                heading_font: "Source Sans 3".into(),
                font_size: 11.0,
                justify: false,
                numbering: "1.1.".into(),
                headings: vec![
                    h(16.0, true, false, 1.6, 0.8),
                    h(13.0, true, false, 1.4, 0.6),
                    h(11.0, true, false, 1.2, 0.5),
                    h(11.0, true, true, 1.0, 0.4),
                ],
                title_page: true,
                page_numbers: "bottom-right".into(),
                page_number_format: "page-of".into(),
                plain_first_page: true,
                contents: ContentsStyle {
                    dots: false,
                    ..Default::default()
                },
                ..paper
            },
            _ => paper,
        }
    }

    /// The same settings with every value brought into its allowed range, so
    /// a hand-edited or newer settings file can never break the document.
    pub fn sanitized(&self) -> Layout {
        let mut l = self.clone();
        let pick = |v: &str, allowed: &[&str], default: &str| -> String {
            if allowed.contains(&v) {
                v.to_string()
            } else {
                default.to_string()
            }
        };
        l.design = pick(&l.design, &DESIGNS, "paper");
        l.paper = pick(&l.paper, &["a4", "us-letter", "iso-b5"], "a4");
        l.margins = pick(&l.margins, &["normal", "narrow", "wide"], "normal");
        l.body_font = clean_font(&l.body_font, "New Computer Modern");
        l.heading_font = clean_font(&l.heading_font, "");
        l.font_size = clamp(l.font_size, 8.0, 16.0, 11.0);
        l.line_spacing = pick(&l.line_spacing, &["single", "onehalf", "double"], "single");
        l.paragraphs = pick(&l.paragraphs, &["indent", "space"], "space");
        if l.version < 1 {
            // Indented paragraphs were the default before; now they are not.
            l.paragraphs = "space".into();
        }
        l.version = LAYOUT_VERSION;
        l.columns = l.columns.clamp(1, 3);
        l.numbering = pick(
            &l.numbering,
            &["1.1", "1.1.", "I.A.1", "A.1", "none"],
            "1.1",
        );
        l.numbered_depth = l.numbered_depth.clamp(1, 4);
        l.headings.resize(4, HeadingStyle::default());
        l.headings.truncate(4);
        for hs in &mut l.headings {
            hs.size = clamp(hs.size, 6.0, 40.0, 12.0);
            hs.above = clamp(hs.above, 0.0, 6.0, 1.2);
            hs.below = clamp(hs.below, 0.0, 6.0, 0.6);
        }
        l.page_numbers = pick(&l.page_numbers, &PAGE_NUMBER_PLACES, "bottom-center");
        let slots = |v: &mut Vec<String>| {
            v.resize(3, String::new());
            v.truncate(3);
            for t in v.iter_mut() {
                *t = t
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(200)
                    .collect::<String>()
                    .trim()
                    .to_string();
            }
        };
        slots(&mut l.header);
        slots(&mut l.footer);
        // The older single header text goes into its place.
        if !l.header_text.trim().is_empty() {
            let i = match l.header_align.as_str() {
                "left" => 0,
                "center" => 1,
                _ => 2,
            };
            if l.header[i].is_empty() {
                l.header[i] = l.header_text.trim().chars().take(200).collect();
            }
            l.header_text.clear();
        }
        l.page_number_format = pick(
            &l.page_number_format,
            &["1", "page", "page-of", "dash"],
            "1",
        );
        l.header_align = pick(&l.header_align, &["left", "center", "right"], "right");
        l.contents.page_numbers = pick(
            &l.contents.page_numbers,
            &["right", "inline", "none"],
            "right",
        );
        l.contents.indent = clamp(l.contents.indent, 0.0, 5.0, 1.5);
        l.lists.item_spacing = clamp(l.lists.item_spacing, 0.0, 30.0, 0.0);
        l.lists.around = clamp(l.lists.around, 0.0, 40.0, 0.0);
        l.lists.indent = clamp(l.lists.indent, 0.0, 6.0, 0.0);
        l.lists.gap = clamp(l.lists.gap, 0.0, 4.0, 0.0);
        l.references.font_size = if l.references.font_size == 0.0 {
            0.0
        } else {
            clamp(l.references.font_size, 6.0, 16.0, 0.0)
        };
        l.references.spacing = pick(
            &l.references.spacing,
            &["compact", "normal", "spacious"],
            "normal",
        );
        let st = &mut l.styles;
        for look in [
            &mut st.body,
            &mut st.title,
            &mut st.quote,
            &mut st.caption,
            &mut st.footnote,
            &mut st.references,
            &mut st.table,
        ] {
            *look = look.sanitized();
        }
        st.headings.resize(4, Look::default());
        st.headings.truncate(4);
        for look in &mut st.headings {
            *look = look.sanitized();
        }
        l.line_numbers.every = if l.line_numbers.every == 5 { 5 } else { 1 };
        l.line_numbers.restart = pick(&l.line_numbers.restart, &["page", "document"], "page");
        l.info = l.info.sanitized();
        l.abbreviations = l.abbreviations.sanitized();
        l
    }

    /// Every style with its values filled in from the design and the style
    /// editor's changes. Keys: body, title, heading1–heading4, quote,
    /// caption, footnote, references, table.
    pub fn resolved_styles(&self) -> Vec<(&'static str, ResolvedStyle)> {
        let l = self.sanitized();
        let st = &l.styles;
        let fs = l.font_size;
        let line = match l.line_spacing.as_str() {
            "onehalf" => 1.5,
            "double" => 2.0,
            _ => 1.0,
        };
        let design_body = ResolvedStyle {
            font: l.body_font.clone(),
            size: fs,
            color: "#000000".into(),
            bold: false,
            italic: false,
            small_caps: false,
            align: if l.justify { "justify" } else { "left" }.into(),
            above: 0.0,
            below: if l.paragraphs == "space" {
                round1(fs * 0.6)
            } else {
                0.0
            },
            indent: if l.paragraphs == "space" {
                0.0
            } else {
                round1(fs * 1.5 / 28.35)
            },
            leading: line,
        };
        let body = st.body.over(&design_body);
        let heading_font = if l.heading_font.is_empty() {
            body.font.clone()
        } else {
            l.heading_font.clone()
        };
        let plain = |size: f64| ResolvedStyle {
            size,
            above: 0.0,
            below: 0.0,
            indent: 0.0,
            bold: false,
            italic: false,
            small_caps: false,
            ..body.clone()
        };
        let mut out = vec![("body", body.clone())];
        let title_size = round1(fs * if l.title_page { 2.2 } else { 1.6 });
        out.push((
            "title",
            st.title.over(&ResolvedStyle {
                font: heading_font.clone(),
                bold: true,
                align: "center".into(),
                below: round1(title_size * 1.6),
                ..plain(title_size)
            }),
        ));
        for (i, hs) in l.headings.iter().enumerate() {
            let base = ResolvedStyle {
                font: heading_font.clone(),
                bold: hs.bold,
                italic: hs.italic,
                small_caps: hs.small_caps,
                align: "left".into(),
                above: round1(hs.above * hs.size),
                below: round1(hs.below * hs.size),
                ..plain(hs.size)
            };
            const KEYS: [&str; 4] = ["heading1", "heading2", "heading3", "heading4"];
            out.push((KEYS[i], st.headings[i].over(&base)));
        }
        out.push((
            "quote",
            st.quote.over(&ResolvedStyle {
                align: body.align.clone(),
                above: round1(fs * 1.2),
                below: round1(fs * 1.2),
                ..plain(fs)
            }),
        ));
        out.push((
            "caption",
            st.caption.over(&ResolvedStyle {
                align: "center".into(),
                ..plain(round1(fs * 0.9))
            }),
        ));
        out.push((
            "footnote",
            st.footnote.over(&ResolvedStyle {
                align: body.align.clone(),
                ..plain(round1(fs * 0.85))
            }),
        ));
        let rs = if l.references.font_size > 0.0 {
            l.references.font_size
        } else {
            fs
        };
        let gap = match l.references.spacing.as_str() {
            "compact" => 0.45,
            "spacious" => 1.1,
            _ => 0.75,
        };
        out.push((
            "references",
            st.references.over(&ResolvedStyle {
                align: "left".into(),
                below: round1(gap * rs),
                ..plain(rs)
            }),
        ));
        out.push((
            "table",
            st.table.over(&ResolvedStyle {
                align: "left".into(),
                ..plain(fs)
            }),
        ));
        out
    }

    /// One resolved style by key (see [`Layout::resolved_styles`]).
    pub fn style(&self, key: &str) -> ResolvedStyle {
        self.resolved_styles()
            .into_iter()
            .find(|(k, _)| *k == key)
            .map(|(_, s)| s)
            .unwrap_or_else(|| self.style("body"))
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// `set text(...)` arguments for what a look changes (empty if nothing).
fn text_args(look: &Look) -> String {
    let mut a = Vec::new();
    if let Some(f) = &look.font {
        a.push(format!(
            "font: ({}, \"New Computer Modern\")",
            string_literal(f)
        ));
    }
    if let Some(v) = look.size {
        a.push(format!("size: {}pt", num(v)));
    }
    if let Some(c) = look.color.as_deref().and_then(crate::convert::css_color) {
        a.push(format!("fill: {c}"));
    }
    if let Some(b) = look.bold {
        a.push(format!(
            "weight: \"{}\"",
            if b { "bold" } else { "regular" }
        ));
    }
    if let Some(i) = look.italic {
        a.push(format!(
            "style: \"{}\"",
            if i { "italic" } else { "normal" }
        ));
    }
    a.join(", ")
}

/// Show rules applying a look to the elements `sel` matches.
fn look_rules(s: &mut String, sel: &str, look: &Look, spacing: bool) {
    let args = text_args(look);
    if !args.is_empty() {
        let _ = writeln!(s, "#show {sel}: set text({args})");
    }
    match look.small_caps {
        Some(true) => {
            let _ = writeln!(s, "#show {sel}: smallcaps");
        }
        Some(false) => {}
        None => {}
    }
    if let Some(a) = &look.align {
        if a == "justify" {
            let _ = writeln!(s, "#show {sel}: set par(justify: true)");
        } else {
            let _ = writeln!(s, "#show {sel}: set par(justify: false)");
            let _ = writeln!(s, "#show {sel}: set align({a})");
        }
    }
    if spacing && (look.above.is_some() || look.below.is_some()) {
        let mut a = Vec::new();
        if let Some(v) = look.above {
            a.push(format!("above: {}pt", num(v)));
        }
        if let Some(v) = look.below {
            a.push(format!("below: {}pt", num(v)));
        }
        let _ = writeln!(s, "#show {sel}: set block({})", a.join(", "));
    }
    if let Some(m) = look.leading {
        let _ = writeln!(s, "#show {sel}: set par(leading: {}em)", num(leading_em(m)));
    }
}

impl Layout {
    /// A heading's number as the PDF prints it ("2.1", "I.A", "1.1."), or
    /// empty when the heading has no number. `counters` holds the counts
    /// of headings per level so far, including this one.
    pub fn heading_number(&self, counters: &[usize], level: usize) -> String {
        if self.numbering == "none" || level > self.numbered_depth as usize {
            return String::new();
        }
        let trailing = self.numbering.ends_with('.');
        let symbols: Vec<&str> = self.numbering.trim_end_matches('.').split('.').collect();
        let parts: Vec<String> = counters
            .iter()
            .take(level)
            .enumerate()
            .map(|(i, &n)| {
                let n = n.max(1);
                match symbols[i.min(symbols.len() - 1)] {
                    "I" => roman(n),
                    "A" => letters(n),
                    _ => n.to_string(),
                }
            })
            .collect();
        let mut s = parts.join(".");
        if trailing {
            s.push('.');
        }
        s
    }
}

fn roman(mut n: usize) -> String {
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (v, r) in table {
        while n >= v {
            out.push_str(r);
            n -= v;
        }
    }
    out
}

pub(crate) fn letters(mut n: usize) -> String {
    let mut out = String::new();
    while n > 0 {
        out.insert(0, (b'A' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
    }
    out
}

fn clamp(v: f64, lo: f64, hi: f64, default: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        default
    }
}

/// Font names are passed to Typst as string literals, so any name is safe;
/// this only trims it and limits its length.
fn clean_font(name: &str, default: &str) -> String {
    let n: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(80)
        .collect();
    if n.is_empty() { default.to_string() } else { n }
}

fn num(v: f64) -> String {
    // Typst wants plain decimals: 1.5, 12, 0.8
    let s = format!("{:.2}", v);
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The gap between text columns.
pub const COLUMN_GAP: &str = "1.6em";

/// Width and height of a paper size in cm.
pub fn paper_cm(paper: &str) -> (f64, f64) {
    match paper {
        "us-letter" => (21.59, 27.94),
        "iso-b5" => (17.6, 25.0),
        _ => (21.0, 29.7),
    }
}

/// A page for previewing one table (Table → Design…): as wide as the
/// document's text (or one of its columns), as tall as the table, without
/// header and footer. `wide`: the table spans all columns or is on a page
/// turned sideways. Put at the start of the body.
pub fn preview_page(layout: &Layout, wide: bool, landscape: bool) -> String {
    let l = layout.sanitized();
    let (w, h) = paper_cm(&l.paper);
    let margin = match l.margins.as_str() {
        "narrow" => 1.8,
        "wide" => 2.9,
        _ => 2.5,
    };
    let paper = if landscape { h } else { w };
    let mut text = paper - 2.0 * margin;
    if !wide && !landscape && l.columns > 1 {
        // The column gap is 1.6em of body text (about 0.55 cm).
        let n = l.columns as f64;
        text = (text - (n - 1.0) * 0.55) / n;
    }
    format!(
        "#set page(width: {}cm, height: auto, margin: (x: {margin}cm, y: 0.4cm), columns: 1, header: none, footer: none, numbering: none)\n",
        num(text + 2.0 * margin)
    )
}

/// The Typst set and show rules for a layout, put before the document body.
pub fn setup(layout: &Layout, lang: &str) -> String {
    let l = layout.sanitized();
    let da = lang == "da";
    let mut s = String::new();
    let fonts = |first: &str| format!("({}, \"New Computer Modern\")", string_literal(first));

    let margin = match l.margins.as_str() {
        "narrow" => "(x: 1.8cm, y: 2cm)",
        "wide" => "(inside: 3.2cm, outside: 2.6cm, y: 3cm)",
        _ => "(x: 2.5cm, y: 2.5cm)",
    };
    let _ = writeln!(
        s,
        "#set page(paper: {}, margin: {margin}, columns: {}, numbering: \"1\", header: {}, footer: {})",
        string_literal(&l.paper),
        l.columns,
        header_code(&l, da),
        footer_code(&l, da),
    );
    if l.columns > 1 {
        let _ = writeln!(s, "#set columns(gutter: {COLUMN_GAP})");
    }

    // Text and paragraphs
    let styles = l.resolved_styles();
    let get = |k: &str| {
        styles
            .iter()
            .find(|(key, _)| *key == k)
            .map(|(_, v)| v.clone())
            .unwrap()
    };
    let body = get("body");
    let color = crate::convert::css_color(&body.color).unwrap_or_else(|| "black".into());
    let _ = writeln!(
        s,
        "#set text(font: {}, size: {}pt, fill: {color}, hyphenate: true)",
        fonts(&body.font),
        num(body.size)
    );
    let leading = leading_em(body.leading);
    // Space between paragraphs: the line gap plus any extra space.
    let _ = writeln!(
        s,
        "#set par(justify: {}, leading: {}em, spacing: {}, first-line-indent: (amount: {}cm, all: false))",
        body.align == "justify",
        num(leading),
        if body.below > 0.0 {
            format!("{}em + {}pt", num(leading), num(body.below))
        } else {
            format!("{}em", num(leading))
        },
        num(body.indent)
    );
    if body.align == "center" || body.align == "right" {
        let _ = writeln!(s, "#set align({})", body.align);
    }

    // Lists: lines follow the body's line spacing (Typst's default for tight
    // lists); Layout → Lists adds space between items and around the list.
    let ls = &l.lists;
    let mut list_args = vec![];
    if ls.indent > 0.0 {
        list_args.push(format!("indent: {}em", num(ls.indent)));
    }
    if ls.gap > 0.0 {
        list_args.push(format!("body-indent: {}em", num(ls.gap)));
    }
    if ls.item_spacing > 0.0 {
        list_args.push(format!(
            "spacing: {}em + {}pt",
            num(leading),
            num(ls.item_spacing)
        ));
    }
    if !list_args.is_empty() {
        for kind in ["list", "enum"] {
            let _ = writeln!(s, "#set {kind}({})", list_args.join(", "));
        }
    }
    if ls.around > 0.0 {
        let gap = format!("{}em + {}pt", num(leading), num(body.below + ls.around));
        for kind in ["list", "enum"] {
            let _ = writeln!(s, "#show {kind}: set block(above: {gap}, below: {gap})");
        }
    }

    // Headings
    let numbering = match l.numbering.as_str() {
        "none" => "none".to_string(),
        n => string_literal(n),
    };
    let _ = writeln!(s, "#set heading(numbering: {numbering})");
    for level in (l.numbered_depth as usize + 1)..=4 {
        let _ = writeln!(
            s,
            "#show heading.where(level: {level}): set heading(numbering: none)"
        );
    }
    for level in 1..=4 {
        let hs = get(["heading1", "heading2", "heading3", "heading4"][level - 1]);
        let fill = crate::convert::css_color(&hs.color).unwrap_or_else(|| "black".into());
        let _ = writeln!(
            s,
            "#show heading.where(level: {level}): set text(font: ({}, {}, \"New Computer Modern\"), size: {}pt, weight: \"{}\", style: \"{}\", fill: {fill})",
            string_literal(&hs.font),
            string_literal(&body.font),
            num(hs.size),
            if hs.bold { "bold" } else { "regular" },
            if hs.italic { "italic" } else { "normal" },
        );
        let _ = writeln!(
            s,
            "#show heading.where(level: {level}): set block(above: {}pt, below: {}pt)",
            num(hs.above),
            num(hs.below)
        );
        if hs.align == "center" || hs.align == "right" {
            let _ = writeln!(
                s,
                "#show heading.where(level: {level}): set align({})",
                hs.align
            );
        } else if body.align == "center" || body.align == "right" {
            let _ = writeln!(s, "#show heading.where(level: {level}): set align(left)");
        }
        if hs.small_caps {
            let _ = writeln!(s, "#show heading.where(level: {level}): smallcaps");
        }
    }
    if l.chapter_new_page {
        let _ = writeln!(
            s,
            "#show heading.where(level: 1): it => {{ pagebreak(weak: true); it }}"
        );
    }

    // Figures, captions, equations
    s.push_str(FIGURES);
    let st = &l.styles;
    let caption_align = match st.caption.align.as_deref() {
        // LaTeX style: centred when it fits on one line, else a justified block.
        None | Some("center") => "layout(size => if measure(body).width <= size.width { align(center, body) } else { block(width: 100%, body) })".to_string(),
        Some("justify") => "block(width: 100%, { set par(justify: true); body })".to_string(),
        Some(a) => format!("block(width: 100%, {{ set par(justify: false); align({a}, body) }})"),
    };
    let _ = writeln!(
        s,
        "#show figure.caption: it => {{\n  let body = [#text(weight: \"bold\")[#it.supplement #context it.counter.display(it.numbering).] #it.body]\n  {caption_align}\n}}"
    );
    look_rules(
        &mut s,
        "figure.caption",
        &Look {
            align: None,
            ..st.caption.clone()
        },
        false,
    );
    look_rules(&mut s, "quote.where(block: true)", &st.quote, true);
    look_rules(&mut s, "footnote.entry", &st.footnote, false);
    let tl = &st.table;
    look_rules(
        &mut s,
        "table",
        &Look {
            align: None,
            ..tl.clone()
        },
        false,
    );
    if let Some(a) = tl.align.as_deref() {
        let a = if a == "justify" { "left" } else { a };
        let _ = writeln!(s, "#set table(align: {a})");
    }

    // Contents and lists of figures/tables
    let c = &l.contents;
    let _ = writeln!(s, "#set outline(indent: {}em)", num(c.indent));
    if !c.dots {
        let _ = writeln!(s, "#set outline.entry(fill: none)");
    }
    match c.page_numbers.as_str() {
        "inline" => {
            let _ = writeln!(
                s,
                "#show outline.entry: it => link(it.element.location(), it.indented(it.prefix(), [#it.body()#h(0.6em)#it.page()]))"
            );
        }
        "none" => {
            let _ = writeln!(
                s,
                "#show outline.entry: it => link(it.element.location(), it.indented(it.prefix(), it.body()))"
            );
        }
        _ => {}
    }
    if c.bold_top_level {
        let _ = writeln!(
            s,
            "#show outline.entry.where(level: 1): set text(weight: \"bold\")"
        );
        let _ = writeln!(
            s,
            "#show outline.entry.where(level: 1): set block(above: 0.9em)"
        );
    }
    let _ = writeln!(s, "#show outline: it => {{ it; v(1.2em) }}");

    // Reference list
    let r = &l.references;
    if r.font_size > 0.0 {
        let _ = writeln!(
            s,
            "#show bibliography: set text(size: {}pt)",
            num(r.font_size)
        );
    }
    let gap = match r.spacing.as_str() {
        "compact" => "0.45em",
        "spacious" => "1.1em",
        _ => "0.75em",
    };
    let _ = writeln!(
        s,
        "#show bibliography: set par(spacing: {gap}, first-line-indent: 0em)"
    );
    if r.hanging_indent {
        let _ = writeln!(s, "#show bibliography: set par(hanging-indent: 1.5em)");
    }
    look_rules(
        &mut s,
        "bibliography",
        &Look {
            above: None,
            below: None,
            ..st.references.clone()
        },
        false,
    );
    if let Some(v) = st.references.below {
        let _ = writeln!(s, "#show bibliography: set par(spacing: {}pt)", num(v));
    }

    let _ = writeln!(s, "#set text(lang: \"{}\")", if da { "da" } else { "en" });
    line_numbers_rules(&mut s, &l.line_numbers);
    s
}

const FIGURES: &str = r#"#set math.equation(numbering: "(1)")
#set figure(gap: 0.9em)
#show figure.caption: set text(size: 0.9em)
#show figure.where(kind: table): set figure.caption(position: top)
#show figure: set block(breakable: false, above: 1.4em, below: 1.4em)
"#;

/// The page number as Typst code that works inside `context`.
fn number_code(l: &Layout, da: bool) -> String {
    let n = "counter(page).display()";
    let total = "str(counter(page).final().first())";
    match l.page_number_format.as_str() {
        "page" => format!("[{} #{n}]", if da { "Side" } else { "Page" }),
        "page-of" => format!(
            "[{} #{n} {} #{total}]",
            if da { "Side" } else { "Page" },
            if da { "af" } else { "of" }
        ),
        "dash" => format!("[– #{n} –]"),
        _ => format!("[#{n}]"),
    }
}

/// One slot's parts as Typst content (inside `context`).
fn slot_code(parts: &[Part], l: &Layout, da: bool) -> String {
    if parts.is_empty() {
        return "none".into();
    }
    let mut out = String::from("[");
    for p in parts {
        match p {
            Part::Text(t) => out.push_str(&crate::convert::escape(t)),
            Part::Number => {
                let _ = write!(out, "#{}", number_code(l, da));
            }
            Part::Page => out.push_str("#counter(page).display()"),
            Part::Pages => out.push_str("#str(counter(page).final().first())"),
            Part::Title => out.push_str("#if document.title != none { document.title }"),
            Part::Authors => out.push_str("#document.author.join(\", \")"),
            // The Heading 1 that starts on this page, else the one before it.
            Part::Section => out.push_str(
                "#{ let on = query(heading.where(level: 1)).filter(h => h.location().page() == here().page()); let before = query(heading.where(level: 1).before(here())); if on.len() > 0 { on.first().body } else if before.len() > 0 { before.last().body } }",
            ),
            Part::Date => {
                let _ = write!(out, "#datetime.today().display(\"{}\")", if da { "[day].[month].[year]" } else { "[day padding:none] [month repr:long] [year]" });
            }
        }
    }
    out.push(']');
    out
}

/// Puts up to three pieces of content left, centre and right on one line.
fn row(left: &str, center: &str, right: &str) -> String {
    format!(
        "grid(columns: (1fr, auto, 1fr), align(left, {left}), align(center, {center}), align(right, {right}))"
    )
}

/// A header or footer: its three slots, left and right swapped on even pages
/// when mirrored.
fn page_line(slots: &[Vec<Part>], l: &Layout, da: bool) -> String {
    if slots.iter().all(Vec::is_empty) {
        return "none".into();
    }
    let code: Vec<String> = slots.iter().map(|p| slot_code(p, l, da)).collect();
    let line = row(&code[0], &code[1], &code[2]);
    let body = if l.mirror_even {
        format!(
            "if calc.even(here().page()) {{ {} }} else {{ {line} }}",
            row(&code[2], &code[1], &code[0])
        )
    } else {
        line
    };
    page_part(l, &body)
}

/// Layout → Line numbers: Typst numbers the lines in the margin. The
/// reference list and tables can be left out (the front page is left out
/// where it is written, see `convert`).
fn line_numbers_rules(s: &mut String, n: &LineNumbers) {
    if !n.on {
        return;
    }
    let numbering = if n.every == 5 {
        "n => if calc.rem(n, 5) == 0 { str(n) }"
    } else {
        "\"1\""
    };
    let _ = writeln!(
        s,
        "#set par.line(numbering: {numbering}, numbering-scope: \"{}\")",
        if n.restart == "document" {
            "document"
        } else {
            "page"
        }
    );
    if n.skip_references {
        let _ = writeln!(s, "#show bibliography: set par.line(numbering: none)");
    }
    if n.skip_tables {
        let _ = writeln!(s, "#show table: set par.line(numbering: none)");
    }
}

fn header_code(l: &Layout, da: bool) -> String {
    page_line(&l.page_slots().0, l, da)
}

fn footer_code(l: &Layout, da: bool) -> String {
    page_line(&l.page_slots().1, l, da)
}

fn page_part(l: &Layout, body: &str) -> String {
    let skip = if l.plain_first_page {
        "here().page() == 1"
    } else {
        "false"
    };
    format!("context {{ if not ({skip}) {{ set text(size: 0.85em); {body} }} }}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_round_trip_through_json() {
        for d in DESIGNS {
            let l = Layout::preset(d);
            let json = serde_json::to_string(&l).unwrap();
            let back: Layout = serde_json::from_str(&json).unwrap();
            assert_eq!(l, back);
            assert_eq!(l.sanitized(), l, "{d} preset is already valid");
        }
    }

    #[test]
    fn missing_or_bad_values_are_repaired() {
        let l: Layout = serde_json::from_str(
            r#"{"columns": 9, "numbering": "x", "headings": [], "fontSize": -3}"#,
        )
        .unwrap();
        let s = l.sanitized();
        assert_eq!(s.columns, 3);
        assert_eq!(s.numbering, "1.1");
        assert_eq!(s.headings.len(), 4);
        assert_eq!(s.font_size, 8.0);
    }

    #[test]
    fn heading_numbers_follow_the_pattern() {
        let mut l = Layout::default();
        assert_eq!(l.heading_number(&[2, 3], 2), "2.3");
        l.numbering = "I.A.1".into();
        assert_eq!(l.heading_number(&[4, 2, 1], 3), "IV.B.1");
        l.numbering = "1.1.".into();
        assert_eq!(l.heading_number(&[1], 1), "1.");
        assert_eq!(
            l.heading_number(&[1, 1, 1, 1], 4),
            "",
            "deeper than numbered depth"
        );
        l.numbering = "none".into();
        assert_eq!(l.heading_number(&[1], 1), "");
    }

    #[test]
    fn older_documents_stop_indenting() {
        let old: Layout =
            serde_json::from_str(r#"{"design":"paper","paragraphs":"indent"}"#).unwrap();
        let l = old.sanitized();
        assert_eq!(
            (l.paragraphs.as_str(), l.version),
            ("space", LAYOUT_VERSION)
        );
        assert_eq!(l.style("body").indent, 0.0);
        // A document saved now keeps a chosen indent.
        let now = Layout {
            paragraphs: "indent".into(),
            ..Layout::default()
        }
        .sanitized();
        assert_eq!(now.paragraphs, "indent");
        for d in DESIGNS {
            assert_eq!(Layout::preset(d).style("body").indent, 0.0, "{d}");
        }
    }

    #[test]
    fn slot_fields_are_found() {
        assert_eq!(
            parse_slot("Page {page} of {pages} – {Section} {x} {"),
            vec![
                Part::Text("Page ".into()),
                Part::Page,
                Part::Text(" of ".into()),
                Part::Pages,
                Part::Text(" – ".into()),
                Part::Section,
                Part::Text(" {x} {".into())
            ]
        );
        let l = Layout {
            header: vec!["{title}".into(), String::new(), "Draft".into()],
            page_numbers: "top-right".into(),
            header_text: "old".into(),
            header_align: "left".into(),
            ..Layout::default()
        };
        let (h, f) = l.page_slots();
        assert_eq!(
            h[0],
            vec![Part::Title],
            "a slot already in use keeps its text"
        );
        assert_eq!(h[2].last(), Some(&Part::Number));
        assert!(f.iter().all(Vec::is_empty));
        let old = Layout {
            header_text: "Old header".into(),
            header_align: "center".into(),
            ..Layout::default()
        }
        .sanitized();
        assert_eq!(old.header[1], "Old header");
    }

    #[test]
    fn header_text_is_escaped() {
        let l = Layout {
            header_text: "#evil() [x]".into(),
            ..Layout::default()
        };
        let code = setup(&l, "en");
        assert!(code.contains("\\#evil"));
    }
}
