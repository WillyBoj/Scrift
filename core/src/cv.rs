//! CVs (File → New → CV): a CV is a document whose only block is a `cv`
//! block. The block holds the content once (header, sections, entries) and
//! one or more versions, each with its own layout and its own choice of
//! what is shown. Changing a version's layout never touches the content.
//!
//! Stored on the block as a JSON string, like a front page's fields:
//!
//! ```json
//! { "type": "cv", "attrs": { "data": "{\"content\": {…}, \"versions\": [{…}], \"active\": 0}" } }
//! ```
//!
//! Everything typed is escaped, so a CV cannot inject Typst code. Pictures
//! must be in the document's own folder.

use std::collections::HashSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::convert::{css_color, escape, string_literal};
use crate::refs::Reference;

/// The whole CV: content, versions and the version shown.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Cv {
    pub content: Content,
    pub versions: Vec<Version>,
    /// Index into `versions` of the one shown and exported.
    pub active: usize,
}

/// What the CV says, shared by every version.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Content {
    pub name: String,
    /// A line under the name: a title, degree or role.
    pub headline: String,
    /// A picture in the document's assets (`assets/me.jpg`).
    pub photo: String,
    pub contacts: Vec<Contact>,
    pub sections: Vec<Section>,
}

/// One contact line, shown with a small icon.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Contact {
    /// `email`, `phone`, `place`, `web`, `linkedin`, `github`, `orcid` or `other`.
    pub kind: String,
    pub value: String,
}

/// A section of the CV.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Section {
    /// Stable id, used by versions to place or hide the section.
    pub id: String,
    /// `entries`, `text`, `skills`, `languages`, `list` or `publications`.
    pub kind: String,
    pub title: String,
    /// The text of a `text` section.
    pub text: String,
    pub items: Vec<Item>,
    /// Publications: the reference keys to show; empty shows all.
    pub keys: Vec<String>,
    /// Publications: your name as it appears in author lists ("Hansen, A"),
    /// shown in bold.
    pub own_name: String,
    /// Publications: a year heading over each year's works.
    pub by_year: bool,
}

/// One item of a section. Each kind of section uses some of the fields:
/// entries use them all; skills use `title` and `years`; languages use
/// `title` and `level`; lists use `from` (a year) and `title`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    /// Role, degree, skill, language or the text of a list line.
    pub title: String,
    /// Organisation or school.
    pub organisation: String,
    pub place: String,
    pub from: String,
    /// Empty: only `from` is shown. `present` (any case) reads "present".
    pub to: String,
    /// Lines. A line starting with `- ` is a bullet. `**bold**` and
    /// `*italic*` work inside a line.
    pub details: String,
    /// Skills: years of experience, as typed ("8").
    pub years: String,
    /// Languages: level ("Native", "C1").
    pub level: String,
}

/// A version: a layout and what it leaves out.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Version {
    pub name: String,
    pub layout: CvLayout,
    /// Ids of sections and items this version leaves out.
    pub hidden: Vec<String>,
}

impl Default for Version {
    fn default() -> Self {
        Version {
            name: "Main".into(),
            layout: CvLayout::preset("contrast"),
            hidden: vec![],
        }
    }
}

/// Section id of the contact details when they are placed as a section of
/// their own instead of in the header.
pub const CONTACT: &str = "contact";

/// How one version looks. Every value is checked by [`CvLayout::sanitized`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct CvLayout {
    /// The design it started from (see [`DESIGNS`]).
    /// Older CVs name designs that are no longer offered; they keep their
    /// look, because every setting is stored.
    pub design: String,
    /// `one`, `side-left`, `side-right` or `two` (two equal columns).
    pub arrangement: String,
    /// Sidebar width in percent of the text width (20–45).
    pub sidebar_width: f64,
    /// `full` (a coloured band down the page), `card` (a rounded box),
    /// `raised` (a box with a thick edge right and below; the photo stands
    /// half above it) or `none`.
    pub sidebar_style: String,
    pub sidebar_color: String,
    pub accent: String,
    /// A second colour, for the parts of a design that stand out. Empty (as
    /// in older CVs): the accent colour.
    #[serde(default)]
    pub highlight: String,
    /// Section ids in the main column, in order ([`CONTACT`] included when
    /// the contact details are a section).
    pub main: Vec<String>,
    /// Section ids in the sidebar (or the second column), in order.
    pub side: Vec<String>,
    /// `top` (across the page), `side` (at the top of the sidebar) or
    /// `ribbon` (name on a band across the page that crosses the sidebar).
    pub header: String,
    /// The header stands on a band in the accent colour, out to the edges
    /// of the paper (only with the header across the top).
    #[serde(default)]
    pub header_fill: bool,
    /// `left` or `center` (only with the header across the top).
    #[serde(default = "left")]
    pub header_align: String,
    /// `plain`, `caps`, `spaced`, `block`, `duo` (first name on a label),
    /// `monogram` (initials, or the photo, in a square) or `giant`.
    pub name_style: String,
    /// `none`, `round`, `rounded` or `square`.
    pub photo: String,
    /// `header` or `side`.
    pub photo_place: String,
    /// `icons`, `labels` or `text` (the values only).
    pub contact_style: String,
    /// `label` (filled), `rule` (line under), `bigrule` (big, thick line),
    /// `margin` (label in a left margin), `plain` (coloured), `centred` (in
    /// the middle, a line on each side), `tab` (a label at the start of a
    /// line), `over` (under a thick line) or `numbered` (01, 02 …, in the
    /// left margin where there is one).
    pub heading_style: String,
    /// `right` or `left`.
    pub dates: String,
    /// With the dates on the left: a line with a dot at every entry.
    #[serde(default)]
    pub timeline: bool,
    /// `list`, `lines`, `tags`, `bars`, `sliders` (a dot on a
    /// line) or `inline` (one after the other).
    pub skills: String,
    /// Show the years after each skill (bars always show them).
    pub skill_years: bool,
    pub heading_font: String,
    pub body_font: String,
    /// Points, 8–12.
    pub font_size: f64,
    /// `compact`, `normal` or `airy`.
    pub spacing: String,
    /// `a4` or `us-letter`.
    pub paper: String,
}

fn left() -> String {
    "left".into()
}

impl Default for CvLayout {
    fn default() -> Self {
        CvLayout::preset("contrast")
    }
}

/// The designs: id, name and what they look like.
pub const DESIGNS: [(&str, &str, &str); 6] = [
    (
        "contrast",
        "Contrast",
        "Dark labels with a splash of amber, and a raised box on the right with the photo standing on it",
    ),
    (
        "monogram",
        "Monogram",
        "Your initials (or photo) in a square, and numbered section names in a wide left margin",
    ),
    (
        "poster",
        "Poster",
        "A very large name on a block of colour with the photo out to the edge, and two columns below",
    ),
    (
        "ribbon",
        "Ribbon",
        "A dark column down the left, crossed by a ribbon with your name, and a timeline of jobs",
    ),
    (
        "margin",
        "Margin",
        "Section names in a left margin with thin rules, no photo; calm and roomy",
    ),
    (
        "bold",
        "Bold",
        "A large name in black, two columns and big headings with a thick rule, no photo",
    ),
];

impl CvLayout {
    /// The settings of a design. Unknown names give Contrast.
    pub fn preset(design: &str) -> CvLayout {
        let contrast = CvLayout {
            design: "contrast".into(),
            arrangement: "side-right".into(),
            sidebar_width: 34.0,
            sidebar_style: "raised".into(),
            sidebar_color: "#f7f0df".into(),
            accent: "#1b2333".into(),
            highlight: "#f0a51c".into(),
            main: vec![],
            side: vec![],
            header: "top".into(),
            header_fill: false,
            header_align: "left".into(),
            name_style: "duo".into(),
            photo: "round".into(),
            photo_place: "side".into(),
            contact_style: "icons".into(),
            heading_style: "tab".into(),
            dates: "right".into(),
            timeline: false,
            skills: "sliders".into(),
            skill_years: true,
            heading_font: "Source Sans 3".into(),
            body_font: "Source Sans 3".into(),
            font_size: 10.0,
            spacing: "normal".into(),
            paper: "a4".into(),
        };
        match design {
            "monogram" => CvLayout {
                design: "monogram".into(),
                arrangement: "one".into(),
                sidebar_style: "none".into(),
                accent: "#17656b".into(),
                highlight: "#c8553d".into(),
                name_style: "monogram".into(),
                photo: "square".into(),
                photo_place: "header".into(),
                heading_style: "numbered".into(),
                skills: "inline".into(),
                heading_font: "Source Serif 4".into(),
                ..contrast
            },
            "poster" => CvLayout {
                design: "poster".into(),
                arrangement: "two".into(),
                sidebar_width: 40.0,
                sidebar_style: "none".into(),
                accent: "#2b3fc4".into(),
                highlight: "#ffd23f".into(),
                header_fill: true,
                name_style: "giant".into(),
                photo: "square".into(),
                photo_place: "header".into(),
                heading_style: "over".into(),
                skills: "tags".into(),
                ..contrast
            },
            "ribbon" => CvLayout {
                design: "ribbon".into(),
                arrangement: "side-left".into(),
                sidebar_width: 32.0,
                sidebar_style: "full".into(),
                sidebar_color: "#3b2747".into(),
                accent: "#3b2747".into(),
                highlight: "#ee8363".into(),
                header: "ribbon".into(),
                name_style: "plain".into(),
                heading_style: "plain".into(),
                dates: "left".into(),
                timeline: true,
                skills: "sliders".into(),
                heading_font: "Source Serif 4".into(),
                ..contrast
            },
            "margin" => CvLayout {
                design: "margin".into(),
                arrangement: "one".into(),
                sidebar_style: "none".into(),
                accent: "#5d6d7e".into(),
                highlight: "#5d6d7e".into(),
                name_style: "spaced".into(),
                photo: "none".into(),
                photo_place: "header".into(),
                contact_style: "labels".into(),
                heading_style: "margin".into(),
                skills: "lines".into(),
                ..contrast
            },
            "bold" => CvLayout {
                design: "bold".into(),
                arrangement: "two".into(),
                sidebar_width: 42.0,
                sidebar_style: "none".into(),
                accent: "#111111".into(),
                highlight: "#111111".into(),
                name_style: "caps".into(),
                photo: "none".into(),
                photo_place: "header".into(),
                heading_style: "bigrule".into(),
                skills: "list".into(),
                font_size: 10.5,
                ..contrast
            },
            _ => contrast,
        }
    }

    /// The same settings with every value in its allowed range, so a
    /// hand-edited or newer file can never break the CV.
    pub fn sanitized(&self) -> CvLayout {
        let mut l = self.clone();
        let pick = |v: &str, allowed: &[&str], default: &str| -> String {
            if allowed.contains(&v) {
                v.to_string()
            } else {
                default.to_string()
            }
        };
        l.arrangement = pick(
            &l.arrangement,
            &["one", "side-left", "side-right", "two"],
            "one",
        );
        l.sidebar_width = if l.sidebar_width.is_finite() {
            l.sidebar_width.clamp(20.0, 50.0)
        } else {
            33.0
        };
        l.sidebar_style = pick(
            &l.sidebar_style,
            &["full", "card", "raised", "none"],
            "none",
        );
        l.header = pick(&l.header, &["top", "side", "ribbon"], "top");
        l.header_align = pick(&l.header_align, &["left", "center"], "left");
        l.name_style = pick(
            &l.name_style,
            &[
                "plain", "caps", "spaced", "block", "duo", "monogram", "giant",
            ],
            "plain",
        );
        l.photo = pick(&l.photo, &["none", "round", "rounded", "square"], "none");
        l.photo_place = pick(&l.photo_place, &["header", "side"], "header");
        l.contact_style = pick(&l.contact_style, &["icons", "labels", "text"], "icons");
        l.heading_style = pick(
            &l.heading_style,
            &[
                "label", "rule", "bigrule", "margin", "plain", "centred", "tab", "over", "numbered",
            ],
            "rule",
        );
        l.dates = pick(&l.dates, &["right", "left"], "right");
        l.skills = pick(
            &l.skills,
            &["list", "lines", "tags", "bars", "sliders", "inline"],
            "lines",
        );
        l.font_size = if l.font_size.is_finite() {
            l.font_size.clamp(7.5, 12.0)
        } else {
            10.0
        };
        l.spacing = pick(&l.spacing, &["compact", "normal", "airy"], "normal");
        l.paper = pick(&l.paper, &["a4", "us-letter"], "a4");
        if css_color(&l.accent).is_none() {
            l.accent = "#16181d".into();
        }
        if css_color(&l.highlight).is_none() {
            l.highlight = l.accent.clone();
        }
        if css_color(&l.sidebar_color).is_none() {
            l.sidebar_color = "#dcdcdc".into();
        }
        let font = |f: &str, default: &str| {
            let f = f.trim();
            if f.is_empty() || f.len() > 80 {
                default.to_string()
            } else {
                f.to_string()
            }
        };
        l.heading_font = font(&l.heading_font, "Source Sans 3");
        l.body_font = font(&l.body_font, "Source Sans 3");
        // Without a sidebar there is nowhere for the header or photo to go
        // but the top.
        if !l.has_side_column() {
            l.header = "top".into();
            l.photo_place = "header".into();
        }
        if l.header != "top" {
            l.header_fill = false;
        }
        l
    }

    fn has_side_column(&self) -> bool {
        matches!(self.arrangement.as_str(), "side-left" | "side-right")
    }

    fn has_columns(&self) -> bool {
        self.arrangement != "one"
    }
}

impl Cv {
    /// The CV on a `cv` block. Missing or broken data gives an empty CV
    /// with one version.
    pub fn of(attrs: &Value) -> Cv {
        let mut cv: Cv = match &attrs["data"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
            v @ Value::Object(_) => serde_json::from_value(v.clone()).unwrap_or_default(),
            _ => Cv::default(),
        };
        if cv.versions.is_empty() {
            cv.versions.push(Version::default());
        }
        if cv.active >= cv.versions.len() {
            cv.active = 0;
        }
        cv
    }

    /// The version shown and exported.
    pub fn version(&self) -> &Version {
        &self.versions[self.active.min(self.versions.len() - 1)]
    }
}

/// The `cv` block of a document, if the document is a CV.
pub fn block_of(doc: &Value) -> Option<&Value> {
    doc["content"]
        .as_array()?
        .iter()
        .find(|b| b["type"].as_str() == Some("cv"))
}

/// Paper size in cm.
fn paper_cm(paper: &str) -> (f64, f64) {
    if paper == "us-letter" {
        (21.59, 27.94)
    } else {
        (21.0, 29.7)
    }
}

/// `#rrggbb` (or `#rgb`) to 0–1 components.
fn rgb(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim().trim_start_matches('#');
    let full: String = if h.len() == 3 {
        h.chars().flat_map(|c| [c, c]).collect()
    } else {
        h.to_string()
    };
    let p = |i: usize| {
        u8::from_str_radix(full.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f64 / 255.0
    };
    (p(0), p(2), p(4))
}

/// Whether text on this colour should be light.
fn is_dark(hex: &str) -> bool {
    let (r, g, b) = rgb(hex);
    let lin = |c: f64| {
        if c <= 0.03928 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b) < 0.3
}

/// A picture path, if it is one in the document's own folder.
fn safe_src(src: &str) -> Option<&str> {
    let src = src.trim();
    (!src.is_empty() && !src.contains("..") && !src.starts_with('/') && !src.contains(':'))
        .then_some(src)
}

/// A line of text with `**bold**` and `*italic*`, as Typst markup. All
/// other characters are escaped.
pub fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("**")
            && let Some(end) = after.find("**")
            && end > 0
        {
            let _ = write!(out, "#strong[{}]", escape(&after[..end]));
            rest = &after[end + 2..];
            continue;
        }
        if let Some(after) = rest.strip_prefix('*')
            && !after.starts_with('*')
            && let Some(end) = after.find('*')
            && end > 0
        {
            let _ = write!(out, "#emph[{}]", escape(&after[..end]));
            rest = &after[end + 1..];
            continue;
        }
        let first = rest.chars().next().map(char::len_utf8).unwrap_or(1);
        let next = rest[first..]
            .find('*')
            .map(|i| i + first)
            .unwrap_or(rest.len());
        out.push_str(&escape(&rest[..next]));
        rest = &rest[next..];
    }
    out
}

/// "2019 – 2023", "2019 – present" or "2019".
fn dates(item: &Item) -> String {
    let from = item.from.trim();
    let to = item.to.trim();
    let to = if to.eq_ignore_ascii_case("present") || to.eq_ignore_ascii_case("now") {
        "present"
    } else {
        to
    };
    match (from.is_empty(), to.is_empty()) {
        (true, true) => String::new(),
        (false, true) => escape(from),
        (true, false) => escape(to),
        (false, false) => format!("{} – {}", escape(from), escape(to)),
    }
}

/// Icons for the contact lines, drawn for Scrift (24 × 24, filled with
/// `{c}`, on `{b}`).
fn icon_svg(kind: &str, color: &str, behind: &str) -> Option<String> {
    let body = match kind {
        "email" => {
            "<rect x='2' y='5' width='20' height='14' rx='2' fill='none' stroke='{c}' stroke-width='2'/><path d='M3 6.5l9 6.5 9-6.5' fill='none' stroke='{c}' stroke-width='2' stroke-linejoin='round'/>"
        }
        "phone" => {
            "<rect x='6' y='2' width='12' height='20' rx='2.5' fill='none' stroke='{c}' stroke-width='2'/><circle cx='12' cy='18' r='1.3' fill='{c}'/>"
        }
        "place" => {
            "<path d='M12 22s-7-7.2-7-12.5a7 7 0 0 1 14 0C19 14.8 12 22 12 22z' fill='{c}'/><circle cx='12' cy='9.5' r='2.6' fill='{b}'/>"
        }
        "web" => {
            "<circle cx='12' cy='12' r='9.5' fill='none' stroke='{c}' stroke-width='2'/><path d='M2.5 12h19M12 2.5c3 3 3 16 0 19M12 2.5c-3 3-3 16 0 19' fill='none' stroke='{c}' stroke-width='1.6'/>"
        }
        "linkedin" => {
            "<rect x='2' y='2' width='20' height='20' rx='3.5' fill='{c}'/><rect x='6' y='10' width='2.8' height='8' fill='{b}'/><circle cx='7.4' cy='6.9' r='1.6' fill='{b}'/><path d='M11 10h2.6v1.3c.6-1 1.7-1.6 3-1.6 2.2 0 3.2 1.4 3.2 3.9V18H17v-4c0-1.2-.4-1.9-1.4-1.9s-1.8.7-1.8 2V18H11z' fill='{b}'/>"
        }
        "github" => {
            "<path d='M8.5 6L3 12l5.5 6M15.5 6L21 12l-5.5 6' fill='none' stroke='{c}' stroke-width='2.2' stroke-linecap='round' stroke-linejoin='round'/>"
        }
        "orcid" => {
            "<circle cx='12' cy='12' r='10' fill='{c}'/><rect x='7' y='10' width='2' height='7.5' fill='{b}'/><circle cx='8' cy='7.3' r='1.3' fill='{b}'/><path d='M11 7h2.8a5 5 0 0 1 0 10.5H11zM12.9 8.8v6.9h.9a3.45 3.45 0 0 0 0-6.9z' fill='{b}' fill-rule='evenodd'/>"
        }
        _ => return None,
    };
    Some(format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>{}</svg>",
        body.replace("{c}", color).replace("{b}", behind)
    ))
}

/// Label used for a contact line in label style.
fn contact_label(kind: &str) -> &'static str {
    match kind {
        "email" => "Email",
        "phone" => "Phone",
        "place" => "Address",
        "web" => "Website",
        "linkedin" => "LinkedIn",
        "github" => "GitHub",
        "orcid" => "ORCID",
        _ => "",
    }
}

/// The contact value, linked where it is an address one can follow.
fn contact_value(c: &Contact) -> String {
    let v = c.value.trim();
    let shown = escape(v);
    let url = match c.kind.as_str() {
        "email" if v.contains('@') && !v.contains(char::is_whitespace) => format!("mailto:{v}"),
        "web" | "linkedin" | "github" | "orcid" if !v.contains(char::is_whitespace) => {
            if v.starts_with("http://") || v.starts_with("https://") {
                v.to_string()
            } else if c.kind == "orcid" && !v.contains('/') {
                format!("https://orcid.org/{v}")
            } else {
                format!("https://{v}")
            }
        }
        _ => return shown,
    };
    format!("#link({})[{shown}]", string_literal(&url))
}

/// Colours and sizes used while writing one version.
struct Style {
    l: CvLayout,
    accent: String,
    accent_hex: String,
    /// Text on the accent colour.
    on_accent: String,
    highlight: String,
    /// Text on the second colour.
    on_highlight: String,
    gap: f64,
}

/// Where a part is written: the main column, a sidebar with its own
/// colours, or the coloured band across the top.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Main,
    Side,
    Band,
}

/// The CV as a complete Typst document. `publications` are the reference
/// library's entries (only those a publications section asks for are
/// shown). `photo_crop` is the image library's crop of the photo, if any.
pub fn to_typst(cv: &Cv, publications: &[Reference], photo_crop: Option<[f64; 4]>) -> String {
    let version = cv.version();
    let l = version.layout.sanitized();
    let hidden: HashSet<&str> = version.hidden.iter().map(|s| s.as_str()).collect();
    let accent = css_color(&l.accent).unwrap_or_else(|| "black".into());
    let on_accent = if is_dark(&l.accent) { "white" } else { "black" }.to_string();
    let highlight = css_color(&l.highlight).unwrap_or_else(|| accent.clone());
    let on_highlight = if is_dark(&l.highlight) {
        "white"
    } else {
        "rgb(\"#1f2328\")"
    }
    .to_string();
    let gap = match l.spacing.as_str() {
        "compact" => 0.75,
        "airy" => 1.3,
        _ => 1.0,
    };
    let st = Style {
        accent_hex: l.accent.clone(),
        l,
        accent,
        on_accent,
        highlight,
        on_highlight,
        gap,
    };
    let l = &st.l;
    let c = &cv.content;

    let mut out = String::new();
    // Document settings.
    let title = if c.name.trim().is_empty() {
        "CV".to_string()
    } else {
        format!("{} – CV", c.name.trim())
    };
    let _ = writeln!(out, "#set document(title: {})", string_literal(&title));
    let (pw, _) = paper_cm(&l.paper);
    let margin = 1.5;
    let col_gap = 0.9;
    let text_w = pw - 2.0 * margin;
    let side_w = text_w * l.sidebar_width / 100.0;
    // A coloured band behind the sidebar, on every page.
    let band = if l.has_side_column() && l.sidebar_style == "full" {
        let w = margin + side_w + col_gap / 2.0;
        let at = if l.arrangement == "side-left" {
            "left"
        } else {
            "right"
        };
        format!(
            ", background: place({at} + top, rect(width: {w:.2}cm, height: 100%, fill: {}))",
            css_color(&l.sidebar_color).unwrap_or_default()
        )
    } else {
        String::new()
    };
    let _ = writeln!(
        out,
        "#set page(paper: {}, margin: (x: {margin}cm, y: 1.4cm){band})",
        string_literal(&l.paper)
    );
    let _ = writeln!(
        out,
        "#set text(font: ({}, \"Source Sans 3\"), size: {:.1}pt, lang: \"en\", fill: rgb(\"#1f2328\"))",
        string_literal(&l.body_font),
        l.font_size
    );
    let _ = writeln!(
        out,
        "#set par(justify: false, leading: 0.55em, spacing: {:.2}em)",
        0.75 * st.gap
    );
    let _ = writeln!(
        out,
        "#set list(indent: 0.2em, body-indent: 0.5em, spacing: {:.2}em, marker: text(fill: {}, [•]))",
        0.5 * st.gap,
        st.accent
    );
    let _ = writeln!(out, "#show heading: set block(above: 0pt, below: 0pt)");

    // The contact details go in the header unless placed as a section.
    let contact_as_section = l.main.iter().chain(l.side.iter()).any(|id| id == CONTACT);
    let side_has_header = l.has_side_column() && l.header == "side";
    let photo_in_side = l.has_side_column() && l.photo_place == "side" && l.photo != "none";

    // Which sections go where.
    let (main_ids, side_ids) = arrange(cv, l);

    // The header across the top.
    let ribbon = l.header == "ribbon";
    if ribbon {
        out.push_str(&ribbon_header(c, &st, pw, margin, side_w, col_gap));
    } else if !side_has_header {
        let place = if l.header_fill {
            Place::Band
        } else {
            Place::Main
        };
        let head = header(
            cv,
            &st,
            place,
            !contact_as_section,
            !photo_in_side,
            photo_crop,
        );
        let edge_photo = if l.header_fill && l.photo == "square" && !photo_in_side {
            photo(c, l, photo_crop, "side", false)
        } else {
            None
        };
        if let Some(p) = edge_photo {
            // A square photo fills the end of the band, out to the edge.
            let head = header(cv, &st, place, !contact_as_section, false, None);
            let _ = writeln!(
                out,
                "#context {{\n  let text-part = block(width: {:.2}cm)[\n#set text(fill: {})\n{head}]\n  let high = calc.max(measure(text-part).height + 1.8cm, 5.2cm)\n  let side = calc.min(high, 6.4cm)\n  pad(x: -{margin}cm, top: -1.4cm, block(width: 100%, height: high, fill: {}, {{\n    place(top + right, {p})\n    place(left + horizon, dx: {margin}cm, text-part)\n  }}))\n}}",
                pw - margin - 6.8,
                st.on_accent,
                st.accent
            );
        } else if l.header_fill {
            // Out to the edges of the paper, over the page's margins.
            let _ = writeln!(
                out,
                "#pad(x: -{margin}cm, top: -1.4cm, block(width: 100%, fill: {}, inset: (x: {margin}cm, y: 0.9cm))[\n#set text(fill: {})\n{head}])",
                st.accent, st.on_accent
            );
        } else {
            out.push_str(&head);
        }
        let _ = writeln!(out, "#v({:.2}em)", 1.2 * st.gap);
    }

    let write_column = |ids: &[String], place: Place| -> String {
        let mut col = String::new();
        if place == Place::Side {
            if side_has_header {
                col.push_str(&header(
                    cv,
                    &st,
                    Place::Side,
                    !contact_as_section,
                    true,
                    photo_crop,
                ));
                let _ = writeln!(col, "#v({:.2}em)", 1.0 * st.gap);
            } else {
                if photo_in_side && let Some(p) = photo(c, l, photo_crop, "3.4cm", ribbon) {
                    if ribbon {
                        // Half on the ribbon, half on the sidebar.
                        let _ = writeln!(
                            col,
                            "#block(height: 2.1cm, width: 100%, below: 0pt, place(top + center, dy: -1.7cm, {p}))"
                        );
                    } else if l.sidebar_style == "raised" {
                        // Half above the box.
                        let _ = writeln!(
                            col,
                            "#block(height: 1.5cm, width: 100%, below: 0pt, place(top + center, dy: -2.2cm, {p}))"
                        );
                    } else {
                        let _ = writeln!(col, "#align(center, {p})\n#v({:.2}em)", 0.8 * st.gap);
                    }
                }
                if ribbon && !contact_as_section {
                    col.push_str(&contact_section(c, &st, place));
                }
            }
        }
        for id in ids {
            if id == CONTACT {
                col.push_str(&contact_section(c, &st, place));
                continue;
            }
            if let Some(s) = c.sections.iter().find(|s| &s.id == id)
                && !hidden.contains(s.id.as_str())
            {
                col.push_str(&section(s, &st, place, &hidden, publications));
            }
        }
        col
    };

    match l.arrangement.as_str() {
        "one" => {
            out.push_str(&write_column(&main_ids, Place::Main));
        }
        "two" => {
            let left = write_column(&main_ids, Place::Main);
            let right = write_column(&side_ids, Place::Main);
            let share = l.sidebar_width / 100.0;
            let _ = writeln!(
                out,
                "#grid(columns: ({:.3}fr, {:.3}fr), column-gutter: {col_gap}cm,\n[\n{left}\n],\n[\n{right}\n])",
                1.0 - share,
                share
            );
        }
        _ => {
            let main = write_column(&main_ids, Place::Main);
            let mut side = write_column(&side_ids, Place::Side);
            let (side_fill, side_text) = side_colours(l);
            if l.sidebar_style == "card" {
                side = format!(
                    "#block(width: 100%, fill: {side_fill}, radius: 10pt, inset: (x: 0.45cm, y: 0.5cm), breakable: true)[\n#set text(fill: {side_text})\n{side}\n]"
                );
            } else if l.sidebar_style == "raised" {
                let room = if photo_in_side && !side_has_header && !ribbon && has_photo(c) {
                    "#v(1.7cm)\n"
                } else {
                    ""
                };
                let edge = &st.highlight;
                side = format!(
                    "{room}#block(width: 100%, fill: {side_fill}, stroke: (right: 5pt + {edge}, bottom: 5pt + {edge}), inset: (left: 0.45cm, right: 0.55cm, y: 0.5cm), breakable: true)[\n#set text(fill: {side_text})\n{side}\n]"
                );
            } else if l.sidebar_style == "full" {
                side = format!("#set text(fill: {side_text})\n{side}");
            }
            let (cols, a, b) = if l.arrangement == "side-left" {
                (format!("({side_w:.2}cm, 1fr)"), side, main)
            } else {
                (format!("(1fr, {side_w:.2}cm)"), main, side)
            };
            let _ = writeln!(
                out,
                "#grid(columns: {cols}, column-gutter: {col_gap}cm,\n[\n{a}\n],\n[\n{b}\n])"
            );
        }
    }
    out
}

/// The sidebar's fill and its text colour, as Typst.
fn side_colours(l: &CvLayout) -> (String, String) {
    if l.sidebar_style == "none" {
        return ("none".into(), "rgb(\"#1f2328\")".into());
    }
    let fill = css_color(&l.sidebar_color).unwrap_or_else(|| "luma(220)".into());
    let text = if is_dark(&l.sidebar_color) {
        "white"
    } else {
        "rgb(\"#1f2328\")"
    };
    (fill, text.into())
}

/// Whether text in this place sits on a dark colour.
fn dark_here(st: &Style, place: Place) -> bool {
    if place == Place::Band {
        return is_dark(&st.l.accent);
    }
    place == Place::Side
        && st.l.has_side_column()
        && st.l.sidebar_style != "none"
        && is_dark(&st.l.sidebar_color)
}

/// The section ids of the main and side columns of a version. Sections
/// the version has not placed yet go at the end of the main column; with
/// one column everything is in the main column.
pub fn arrange(cv: &Cv, l: &CvLayout) -> (Vec<String>, Vec<String>) {
    let known: HashSet<&str> = cv
        .content
        .sections
        .iter()
        .map(|s| s.id.as_str())
        .chain([CONTACT])
        .collect();
    let mut seen = HashSet::new();
    let mut take = |ids: &[String]| -> Vec<String> {
        ids.iter()
            .filter(|id| known.contains(id.as_str()) && seen.insert(id.to_string()))
            .cloned()
            .collect()
    };
    let mut main = take(&l.main);
    let side = take(&l.side);
    for s in &cv.content.sections {
        if !seen.contains(&s.id) {
            main.push(s.id.clone());
        }
    }
    if l.has_columns() {
        (main, side)
    } else {
        main.extend(side);
        (main, vec![])
    }
}

/// Whether there is a photo that can be shown.
fn has_photo(c: &Content) -> bool {
    safe_src(&c.photo).is_some()
}

/// The photo, shaped and `size` wide and high (a Typst length), if there is
/// one. `ring`: with a white edge.
fn photo(
    c: &Content,
    l: &CvLayout,
    crop: Option<[f64; 4]>,
    size: &str,
    ring: bool,
) -> Option<String> {
    if l.photo == "none" {
        return None;
    }
    let src = string_literal(safe_src(&c.photo)?);
    let ring = if ring { "stroke: 3pt + white, " } else { "" };
    let radius = match l.photo.as_str() {
        "round" => "50%",
        "rounded" => "12%",
        _ => "0pt",
    };
    let inner = match crop.and_then(crate::assets::clean_crop) {
        Some(cr) => format!(
            "align(center + horizon, {})",
            crate::convert::cropped_image(&src, size, cr)
        ),
        None => format!("image({src}, width: {size}, height: {size}, fit: \"cover\")"),
    };
    Some(format!(
        "box(width: {size}, height: {size}, radius: {radius}, {ring}clip: true, {inner})"
    ))
}

/// The name, in the version's style.
fn name(c: &Content, st: &Style, place: Place) -> String {
    let l = &st.l;
    let raw = c.name.trim();
    if raw.is_empty() {
        return String::new();
    }
    let font = string_literal(&l.heading_font);
    let on_dark = dark_here(st, place);
    let fill = if place == Place::Band {
        st.on_accent.clone()
    } else if on_dark {
        "white".to_string()
    } else {
        st.accent.clone()
    };
    let small = place == Place::Side;
    match l.name_style.as_str() {
        "caps" => format!(
            "#text(font: {font}, size: {}em, weight: \"bold\", fill: {fill}, upper[{}])",
            if small { 2.0 } else { 3.1 },
            escape(raw)
        ),
        "spaced" => {
            // First name spaced out in the accent colour, the rest below.
            let (first, rest) = raw.split_once(' ').unwrap_or((raw, ""));
            let mut s = format!(
                "#text(font: {font}, size: {}em, tracking: 0.25em, fill: {fill}, upper[{}])",
                if small { 1.8 } else { 2.6 },
                escape(first)
            );
            if !rest.trim().is_empty() {
                let _ = write!(
                    s,
                    " \\\n#text(font: {font}, size: {}em, tracking: 0.12em, upper[{}])",
                    if small { 1.1 } else { 1.45 },
                    escape(rest.trim())
                );
            }
            format!("#block(stroke: (left: 1pt + {fill}), inset: (left: 0.5em, y: 0.3em))[{s}]")
        }
        "duo" => {
            // The first name on a label, the rest beside it.
            let (first, rest) = raw.split_once(' ').unwrap_or((raw, ""));
            let (bg, fg) = if place == Place::Band || on_dark {
                (st.highlight.clone(), st.on_highlight.clone())
            } else {
                (st.accent.clone(), st.on_accent.clone())
            };
            format!(
                "#text(font: {font}, size: {}em, weight: \"bold\", fill: {fill})[#box(fill: {bg}, inset: (x: 0.22em), outset: (y: 0.2em), text(fill: {fg})[{}])#h(0.22em){}]",
                if small { 1.8 } else { 2.9 },
                escape(first),
                escape(rest.trim())
            )
        }
        "giant" => {
            // One word over the other, very large.
            let (first, rest) = raw.split_once(' ').unwrap_or((raw, ""));
            format!(
                "#block(below: 0.9em)[#set par(leading: 0.22em)\n#text(font: {font}, size: {}em, weight: \"bold\", tracking: -0.02em, fill: {fill})[{} \\ {}]]",
                if small { 2.4 } else { 4.8 },
                escape(first),
                escape(rest.trim())
            )
        }
        "block" => {
            // Each word on a dark label of its own.
            let (bg, fg) = if on_dark {
                (
                    "white".to_string(),
                    css_color(&l.sidebar_color).unwrap_or_default(),
                )
            } else {
                (st.accent.clone(), st.on_accent.clone())
            };
            let words: Vec<String> = raw
                .split_whitespace()
                .map(|w| {
                    format!(
                        "#box(fill: {bg}, inset: (x: 0.12em, top: 0.08em, bottom: 0.14em), text(fill: {fg}, upper[{}]))",
                        escape(w)
                    )
                })
                .collect();
            format!(
                "#block(spacing: 0pt)[#set text(font: {font}, size: {}em, weight: \"bold\")\n#set par(leading: 0.08em)\n{}]",
                if small { 2.0 } else { 2.8 },
                words.join(" \\\n")
            )
        }
        _ => format!(
            "#text(font: {font}, size: {}em, weight: \"bold\", fill: {fill})[{}]",
            if small { 1.9 } else { 2.6 },
            escape(raw)
        ),
    }
}

/// The first letters of the first and the last name.
fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = |w: &&str| w.chars().find(|c| c.is_alphanumeric());
    let mut out: String = words.first().and_then(first).into_iter().collect();
    if words.len() > 1 {
        out.extend(words.last().and_then(first));
    }
    out.to_uppercase()
}

/// The header on a band across the page, crossing the sidebar: the name and
/// headline over the main column.
fn ribbon_header(
    c: &Content,
    st: &Style,
    paper: f64,
    margin: f64,
    side_w: f64,
    col_gap: f64,
) -> String {
    let l = &st.l;
    let name = match c.name.trim() {
        "" => String::new(),
        n => format!(
            "#text(font: {}, size: 2.9em, weight: \"bold\")[{}]",
            string_literal(&l.heading_font),
            escape(n)
        ),
    };
    let headline = headline(c, st, 1.3);
    let pad = if l.arrangement == "side-left" {
        "left"
    } else {
        "right"
    };
    format!(
        "#context {{\n  let text-part = block(width: {:.2}cm)[\n#set text(fill: {})\n{name}\n{headline}]\n  let high = calc.max(measure(text-part).height + 1.2cm, 3.2cm)\n  place(top + left, dx: -{margin}cm, rect(width: {paper:.2}cm, height: high, fill: {}))\n  block(width: 100%, height: high, below: 0.7cm, pad({pad}: {:.2}cm, align(left + horizon, text-part)))\n}}\n",
        paper - 2.0 * margin - side_w - col_gap,
        st.on_highlight,
        st.highlight,
        side_w + col_gap
    )
}

/// The headline under the name, `size` times the text size.
fn headline(c: &Content, st: &Style, size: f64) -> String {
    if c.headline.trim().is_empty() {
        return String::new();
    }
    let lines = c
        .headline
        .lines()
        .map(|x| escape(x.trim()))
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" \\ ");
    let text = format!(
        "#text(size: {size}em, font: {})[{lines}]",
        string_literal(&st.l.heading_font)
    );
    if st.l.name_style == "giant" {
        // On a label in the second colour.
        return format!(
            "#block(fill: {}, inset: (x: 0.6em, y: 0.45em))[#set text(fill: {}, weight: \"semibold\")\n{text}]\n",
            st.highlight, st.on_highlight
        );
    }
    format!("#v(0.35em)\n{text}\n")
}

/// The contact lines with icons, across (`row`) or down the page.
fn contact_icons(c: &Content, st: &Style, place: Place, row: bool) -> String {
    let (color, behind) = if place == Place::Band {
        let on = if dark_here(st, place) {
            "#ffffff"
        } else {
            "#000000"
        };
        (on.to_string(), st.accent_hex.clone())
    } else if dark_here(st, place) {
        ("#ffffff".to_string(), st.l.sidebar_color.clone())
    } else {
        (st.accent_hex.clone(), "#ffffff".to_string())
    };
    let items: Vec<String> = c
        .contacts
        .iter()
        .filter(|x| !x.value.trim().is_empty())
        .map(|x| {
            let icon = icon_svg(&x.kind, &color, &behind)
                .map(|svg| {
                    format!(
                        "box(baseline: 0.15em, image(bytes({}), format: \"svg\", height: 0.95em))",
                        string_literal(&svg)
                    )
                })
                .unwrap_or_else(|| "box(width: 0.95em)".into());
            format!("#{icon}#h(0.4em){}", contact_value(x))
        })
        .collect();
    if items.is_empty() {
        return String::new();
    }
    if row {
        format!(
            "#text(size: 0.92em)[{}]",
            items.join("#h(1.2em, weak: true) ")
        )
    } else {
        format!(
            "#text(size: 0.92em)[#stack(spacing: {:.2}em, {})]",
            0.55 * st.gap,
            items
                .iter()
                .map(|i| format!("[{i}]"))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

/// The contact values alone, with a thin bar between them (or below each
/// other in a sidebar).
fn contact_text(c: &Content, row: bool) -> String {
    let items: Vec<String> = c
        .contacts
        .iter()
        .filter(|x| !x.value.trim().is_empty())
        .map(contact_value)
        .collect();
    if items.is_empty() {
        return String::new();
    }
    let between = if row {
        "#h(0.6em)|#h(0.6em, weak: true) "
    } else {
        " \\\n"
    };
    format!("#text(size: 0.95em)[{}]", items.join(between))
}

/// The contact lines as label and value rows.
fn contact_labels(c: &Content, st: &Style) -> String {
    let rows: Vec<String> = c
        .contacts
        .iter()
        .filter(|x| !x.value.trim().is_empty())
        .map(|x| {
            format!(
                "[*{}*], [{}]",
                escape(contact_label(&x.kind)),
                contact_value(x)
            )
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "#grid(columns: (auto, 1fr), column-gutter: 1.6em, row-gutter: {:.2}em, {})",
        0.7 * st.gap,
        rows.join(", ")
    )
}

/// The header: name, headline, contact lines (unless they are a section)
/// and photo (unless it is in the sidebar).
fn header(
    cv: &Cv,
    st: &Style,
    place: Place,
    contacts: bool,
    with_photo: bool,
    crop: Option<[f64; 4]>,
) -> String {
    let c = &cv.content;
    let l = &st.l;
    let mut text = String::new();
    let name = name(c, st, place);
    if !name.is_empty() {
        let _ = writeln!(text, "{name}");
    }
    text.push_str(&headline(
        c,
        st,
        if place == Place::Side { 1.1 } else { 1.3 },
    ));
    let contact = if !contacts {
        String::new()
    } else if l.contact_style == "labels" {
        contact_labels(c, st)
    } else if l.contact_style == "text" {
        contact_text(c, place != Place::Side)
    } else {
        contact_icons(c, st, place, place != Place::Side)
    };
    let photo = if with_photo {
        photo(c, l, crop, "3.4cm", false)
    } else {
        None
    };
    if place == Place::Side {
        let mut s = String::new();
        if let Some(p) = photo {
            let _ = writeln!(s, "#align(center, {p})\n#v({:.2}em)", 0.8 * st.gap);
        }
        s.push_str(&text);
        if !contact.is_empty() {
            let _ = writeln!(s, "#v({:.2}em)\n{contact}", 0.9 * st.gap);
        }
        return s;
    }
    // Across the top: the name and headline left; the contact lines below
    // them (or to the right, when they are label rows); the photo right.
    let mut left = text;
    if !contact.is_empty() {
        let _ = writeln!(left, "#v({:.2}em)\n{contact}", 0.8 * st.gap);
    }
    if l.name_style == "monogram" {
        // A square with the photo, or else the initials, over the margin
        // where the section names are.
        let (bg, fg) = if place == Place::Band {
            (&st.highlight, &st.on_highlight)
        } else {
            (&st.accent, &st.on_accent)
        };
        let square = photo.unwrap_or_else(|| {
            format!(
                "box(width: 2.9cm, height: 2.9cm, fill: {bg}, align(center + horizon, text(font: {}, size: 4em, weight: \"bold\", fill: {fg})[{}]))",
                string_literal(&l.heading_font),
                escape(&initials(&c.name))
            )
        });
        return format!(
            "#grid(columns: (3.6cm, 1fr), column-gutter: 0.7cm, align: (left + horizon, left + horizon), {square}, [\n{left}\n])\n"
        );
    }
    if l.header_align == "center" {
        let above = photo
            .map(|p| format!("#{p}\n#v({:.2}em)\n", 0.6 * st.gap))
            .unwrap_or_default();
        return format!("#align(center)[\n{above}{left}\n]\n");
    }
    match photo {
        Some(p) => format!(
            "#grid(columns: (1fr, auto), column-gutter: 1cm, align: (left + horizon, right + horizon), [\n{left}\n], {p})\n"
        ),
        None => format!("#block[\n{left}\n]\n"),
    }
}

/// 01, 02 …: the next section's number.
fn section_number(color: &str) -> String {
    format!(
        "#counter(\"cv-section\").step()#text(fill: {color}, context counter(\"cv-section\").display(\"01\"))"
    )
}

/// A section heading in the version's style. `margin` style is written by
/// [`section`] itself; here it is a small rule heading.
fn heading(title: &str, st: &Style, place: Place) -> String {
    let l = &st.l;
    let font = string_literal(&l.heading_font);
    let t = escape(title.trim());
    let dark = dark_here(st, place);
    let fg = if dark {
        "white".to_string()
    } else {
        st.accent.clone()
    };
    let g = st.gap;
    match l.heading_style.as_str() {
        "label" => {
            let (bg, text) = if dark {
                (
                    "white".to_string(),
                    css_color(&l.sidebar_color).unwrap_or_default(),
                )
            } else {
                (st.accent.clone(), st.on_accent.clone())
            };
            format!(
                "#block(above: {:.2}em, below: {:.2}em, box(fill: {bg}, inset: (x: 0.3em, y: 0.2em), text(font: {font}, size: 1.3em, weight: \"semibold\", fill: {text}, upper[{t}])))\n",
                1.3 * g,
                0.7 * g
            )
        }
        "bigrule" => format!(
            "#block(above: {:.2}em, below: {:.2}em)[#text(font: {font}, size: 1.9em, weight: \"bold\", fill: {fg}, upper[{t}])#v(-0.35em)#line(length: 100%, stroke: 2pt + {fg})]\n",
            1.4 * g,
            0.8 * g
        ),
        "tab" => {
            let (bg, text) = if dark {
                (&st.highlight, &st.on_highlight)
            } else {
                (&st.accent, &st.on_accent)
            };
            format!(
                "#block(above: {:.2}em, below: {:.2}em, grid(columns: (auto, 1fr), align: bottom, box(fill: {bg}, inset: (x: 0.5em, y: 0.32em), text(font: {font}, size: 1.15em, weight: \"bold\", fill: {text})[{t}]), line(length: 100%, stroke: 2pt + {})))\n",
                1.7 * g,
                0.8 * g,
                st.highlight
            )
        }
        "over" => format!(
            "#block(above: {:.2}em, below: {:.2}em)[#line(length: 100%, stroke: 3pt + {fg})#v(-0.3em)#text(font: {font}, size: 1.6em, weight: \"bold\", fill: {fg})[{t}]]\n",
            1.9 * g,
            0.75 * g
        ),
        "numbered" => format!(
            "#block(above: {:.2}em, below: {:.2}em)[#text(font: {font}, size: 1.25em, weight: \"bold\")[{}#h(0.5em)#text(fill: {fg})[{t}]]]\n",
            1.6 * g,
            0.7 * g,
            section_number(&st.highlight)
        ),
        "centred" => format!(
            "#block(above: {:.2}em, below: {:.2}em, grid(columns: (1fr, auto, 1fr), column-gutter: 0.8em, align: horizon, line(length: 100%, stroke: 0.5pt + {fg}), text(font: {font}, size: 1.15em, weight: \"bold\", fill: {fg})[{t}], line(length: 100%, stroke: 0.5pt + {fg})))\n",
            1.8 * g,
            0.75 * g
        ),
        "plain" => format!(
            "#block(above: {:.2}em, below: {:.2}em, text(font: {font}, size: 1.35em, weight: \"semibold\", fill: {fg})[{t}])\n",
            1.5 * g,
            0.75 * g
        ),
        // `rule`, and `margin` where there is no margin (a sidebar).
        _ => format!(
            "#block(above: {:.2}em, below: {:.2}em)[#text(font: {font}, size: 1.2em, weight: \"bold\", tracking: 0.04em, fill: {fg}, upper[{t}])#v(-0.4em)#line(length: 100%, stroke: 0.7pt + {fg})]\n",
            1.3 * g,
            0.65 * g
        ),
    }
}

/// One section: heading and body. In `margin` style the heading sits in a
/// left margin beside a rule.
fn section(
    s: &Section,
    st: &Style,
    place: Place,
    hidden: &HashSet<&str>,
    publications: &[Reference],
) -> String {
    let body = section_body(s, st, place, hidden, publications);
    if body.trim().is_empty() && s.title.trim().is_empty() {
        return String::new();
    }
    with_heading(&s.title, &body, st, place)
}

fn with_heading(title: &str, body: &str, st: &Style, place: Place) -> String {
    let margin = matches!(st.l.heading_style.as_str(), "margin" | "numbered")
        && place == Place::Main
        && !st.l.has_side_column()
        && st.l.arrangement != "two";
    if margin {
        let font = string_literal(&st.l.heading_font);
        if st.l.heading_style == "numbered" {
            // A hairline across the page; number and name under it.
            return format!(
                "#block(above: {:.2}em, below: 0pt)[#block(sticky: true, below: {:.2}em, line(length: 100%, stroke: 0.6pt + {accent}))#grid(columns: (3.6cm, 1fr), column-gutter: 0.7cm,\n  text(font: {font}, size: 1.25em, weight: \"bold\")[{} \\ #text(fill: {accent})[{}]],\n  [\n{body}\n])]\n",
                1.5 * st.gap,
                0.6 * st.gap,
                section_number(&st.highlight),
                escape(title.trim()),
                accent = st.accent
            );
        }
        return format!(
            "#block(above: {:.2}em, below: 0pt, grid(columns: (3.6cm, 1fr), column-gutter: 0.7cm,\n  align(right, text(font: {font}, size: 1.08em, weight: \"semibold\", tracking: 0.08em, upper[{}])),\n  [#v(0.55em)#line(length: 100%, stroke: 0.8pt + rgb(\"#2b2f36\"))#v({:.2}em)\n{body}\n]))\n",
            1.2 * st.gap,
            escape(title.trim()),
            0.35 * st.gap
        );
    }
    format!("{}{body}\n", heading(title, st, place))
}

/// Muted text colour here.
fn muted(st: &Style, place: Place) -> &'static str {
    if dark_here(st, place) {
        "rgb(255, 255, 255, 190)"
    } else {
        "rgb(\"#646b75\")"
    }
}

/// Details lines: bullets for lines starting with `- ` or `• `, paragraphs
/// for the rest.
fn details(text: &str) -> String {
    let mut out = String::new();
    let mut bullets: Vec<String> = vec![];
    let flush = |out: &mut String, bullets: &mut Vec<String>| {
        if !bullets.is_empty() {
            let _ = writeln!(out, "#list(tight: true, {})", bullets.join(", "));
            bullets.clear();
        }
    };
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if let Some(b) = t
            .strip_prefix("- ")
            .or_else(|| t.strip_prefix("• "))
            .or_else(|| t.strip_prefix("* "))
        {
            bullets.push(format!("[{}]", inline(b.trim())));
        } else {
            flush(&mut out, &mut bullets);
            let _ = writeln!(out, "#par[{}]", inline(t));
        }
    }
    flush(&mut out, &mut bullets);
    out
}

fn section_body(
    s: &Section,
    st: &Style,
    place: Place,
    hidden: &HashSet<&str>,
    publications: &[Reference],
) -> String {
    let items: Vec<&Item> = s
        .items
        .iter()
        .filter(|i| !hidden.contains(i.id.as_str()))
        .collect();
    let g = st.gap;
    let muted = muted(st, place);
    let mut out = String::new();
    match s.kind.as_str() {
        "text" => out.push_str(&details(&s.text)),
        "skills" => out.push_str(&skills(&items, st, place)),
        "languages" => {
            let rows: Vec<String> = items
                .iter()
                .filter(|i| !i.title.trim().is_empty())
                .map(|i| {
                    let level = if i.level.trim().is_empty() {
                        String::new()
                    } else {
                        format!(" #text(fill: {muted})[· {}]", escape(i.level.trim()))
                    };
                    format!("[*{}*{level}]", escape(i.title.trim()))
                })
                .collect();
            if !rows.is_empty() {
                let _ = writeln!(
                    out,
                    "#stack(spacing: {:.2}em, {})",
                    0.5 * g,
                    rows.join(", ")
                );
            }
        }
        "list" => {
            let rows: Vec<String> = items
                .iter()
                .filter(|i| !i.title.trim().is_empty() || !i.from.trim().is_empty())
                .map(|i| {
                    format!(
                        "text(fill: {muted})[{}], [{}]",
                        escape(i.from.trim()),
                        inline(i.title.trim())
                    )
                })
                .collect();
            if !rows.is_empty() {
                let any_year = items.iter().any(|i| !i.from.trim().is_empty());
                let cols = if any_year {
                    "(auto, 1fr)"
                } else {
                    "(0pt, 1fr)"
                };
                let _ = writeln!(
                    out,
                    "#grid(columns: {cols}, column-gutter: {}, row-gutter: {:.2}em, {})",
                    if any_year { "1em" } else { "0pt" },
                    0.55 * g,
                    rows.join(", ")
                );
            }
        }
        "publications" => out.push_str(&publication_list(s, st, place, publications)),
        _ if st.l.timeline && st.l.dates == "left" && place == Place::Main => {
            out.push_str(&timeline(&items, st));
        }
        _ => {
            for (n, i) in items.iter().enumerate() {
                if n > 0 {
                    let _ = writeln!(out, "#v({:.2}em)", 0.7 * g);
                }
                out.push_str(&entry(i, st, place));
            }
        }
    }
    out
}

/// "Organisation | Place" under an entry's role.
fn organisation(i: &Item, muted: &str) -> String {
    let org_place = [i.organisation.trim(), i.place.trim()]
        .iter()
        .filter(|x| !x.is_empty())
        .map(|x| escape(x))
        .collect::<Vec<_>>();
    let mut sub = String::new();
    if let Some(org) = org_place.first() {
        let _ = write!(sub, "#text(style: \"italic\")[{org}]");
        if let Some(p) = org_place.get(1) {
            let _ = write!(sub, "#text(fill: {muted})[ | {p}]");
        }
    }
    sub
}

/// Role, organisation and details below each other, for entries with the
/// dates on the left.
fn beside_dates(i: &Item, muted: &str) -> String {
    let role = escape(i.title.trim());
    let sub = organisation(i, muted);
    let det = details(&i.details);
    let mut right = String::new();
    if !role.is_empty() {
        let _ = writeln!(right, "#strong[{role}]");
    }
    if !sub.is_empty() {
        let _ = writeln!(right, "\\ {sub}");
    }
    if !det.is_empty() {
        let _ = writeln!(right, "#v(0.3em)\n{det}");
    }
    right
}

/// The entries of a section along a line, with a dot at each. An entry is
/// never split across pages.
fn timeline(items: &[&Item], st: &Style) -> String {
    if items.is_empty() {
        return String::new();
    }
    let muted = muted(st, Place::Main);
    let accent = &st.highlight;
    let rows: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(n, i)| {
            let below = if n + 1 < items.len() { 1.1 * st.gap } else { 0.2 };
            format!(
                "grid.cell(align: right, inset: (right: 0.45cm), text(fill: {muted}, size: 0.92em)[{}]), grid.cell(breakable: false, stroke: (left: 0.8pt + {accent}), inset: (left: 0.5cm, bottom: {below:.2}em))[#place(dx: -0.6cm, dy: 0.1em, circle(radius: 0.1cm, fill: {accent}))\n{}]",
                dates(i),
                beside_dates(i, muted)
            )
        })
        .collect();
    format!(
        "#v(0.15em)\n#grid(columns: (2.9cm, 1fr), {})\n",
        rows.join(", ")
    )
}

/// One entry: role and dates, organisation and place, details. Never split
/// across pages.
fn entry(i: &Item, st: &Style, place: Place) -> String {
    let muted = muted(st, place);
    let role = escape(i.title.trim());
    let date = dates(i);
    let sub = organisation(i, muted);
    let det = details(&i.details);
    let narrow = place == Place::Side;
    let mut body = String::new();
    if st.l.dates == "left" && !narrow {
        let right = beside_dates(i, muted);
        let _ = writeln!(
            body,
            "#grid(columns: (2.7cm, 1fr), column-gutter: 0.5cm, text(fill: {muted}, size: 0.92em)[{date}], [\n{right}\n])"
        );
    } else if narrow {
        if !role.is_empty() {
            let _ = writeln!(body, "#strong[{role}]");
        }
        if !sub.is_empty() {
            let _ = writeln!(body, "\\ {sub}");
        }
        if !date.is_empty() {
            let _ = writeln!(body, "\\ #text(fill: {muted}, size: 0.9em)[{date}]");
        }
        if !det.is_empty() {
            let _ = writeln!(body, "#v(0.3em)\n{det}");
        }
    } else {
        let _ = writeln!(
            body,
            "#grid(columns: (1fr, auto), column-gutter: 0.8em, row-gutter: 0.35em, [#strong[{role}]], text(fill: {muted}, size: 0.92em, weight: \"semibold\")[{date}]{})",
            if sub.is_empty() {
                String::new()
            } else {
                format!(", [{sub}], []")
            }
        );
        if !det.is_empty() {
            let _ = writeln!(body, "#v(0.3em)\n{det}");
        }
    }
    format!("#block(breakable: false, width: 100%)[\n{body}]\n")
}

/// Years as typed, if they are a number above zero.
fn years_of(i: &Item) -> Option<f64> {
    i.years
        .trim()
        .trim_end_matches(|c: char| c.is_alphabetic() || c.is_whitespace() || c == '+')
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|y| y.is_finite() && *y > 0.0)
}

/// "8 years", "1 year", "0.5 years".
fn years_text(y: f64) -> String {
    let n = if (y - y.round()).abs() < 1e-9 {
        format!("{}", y.round() as i64)
    } else {
        format!("{y:.1}")
    };
    if n == "1" {
        "1 year".into()
    } else {
        format!("{n} years")
    }
}

fn skills(items: &[&Item], st: &Style, place: Place) -> String {
    let l = &st.l;
    let g = st.gap;
    let muted = muted(st, place);
    let items: Vec<&&Item> = items
        .iter()
        .filter(|i| !i.title.trim().is_empty())
        .collect();
    if items.is_empty() {
        return String::new();
    }
    let label = |i: &Item| -> String {
        let name = inline(i.title.trim());
        match years_of(i) {
            Some(y) if l.skill_years => {
                format!(
                    "{name} #text(fill: {muted}, size: 0.9em)[· {}]",
                    years_text(y)
                )
            }
            _ => name,
        }
    };
    match l.skills.as_str() {
        "bars" | "sliders" => {
            let max = items
                .iter()
                .filter_map(|i| years_of(i))
                .fold(0.0_f64, f64::max);
            if max <= 0.0 {
                // Nothing to measure: one per line.
                let rows: Vec<String> = items.iter().map(|i| format!("[{}]", label(i))).collect();
                return format!("#stack(spacing: {:.2}em, {})\n", 0.5 * g, rows.join(", "));
            }
            if l.skills == "sliders" {
                let track = if dark_here(st, place) {
                    "rgb(255, 255, 255, 90)"
                } else {
                    "luma(190)"
                };
                let dot = &st.highlight;
                let rows: Vec<String> = items
                    .iter()
                    .map(|i| {
                        let name = inline(i.title.trim());
                        match years_of(i) {
                            Some(y) => format!(
                                "[#grid(columns: (1fr, auto), [{name}], text(fill: {muted}, size: 0.85em)[{}])#v(-0.35em)#block(width: 100%, height: 0.6em, {{ place(left + horizon, line(length: 100%, stroke: 0.8pt + {track})); place(left + horizon, line(length: {at:.1}%, stroke: 2pt + {dot})); place(left + horizon, dx: {at:.1}% - 0.3em, circle(radius: 0.3em, fill: {dot})) }})]",
                                years_text(y),
                                at = (y / max * 96.0).clamp(4.0, 96.0)
                            ),
                            None => format!("[{name}]"),
                        }
                    })
                    .collect();
                return format!("#stack(spacing: {:.2}em, {})\n", 0.65 * g, rows.join(", "));
            }
            let dark = dark_here(st, place);
            let (track, bar) = if dark {
                ("rgb(255, 255, 255, 70)".to_string(), "white".to_string())
            } else if place == Place::Side && l.sidebar_style != "none" {
                ("white".to_string(), "rgb(\"#5a5f66\")".to_string())
            } else {
                ("luma(225)".to_string(), st.accent.clone())
            };
            let rows: Vec<String> = items
                .iter()
                .map(|i| {
                    let name = inline(i.title.trim());
                    match years_of(i) {
                        Some(y) => format!(
                            "[#grid(columns: (1fr, auto), [{name}], text(fill: {muted}, size: 0.85em)[{}])#v(-0.45em)#box(width: 100%, height: 0.5em, fill: {track}, place(left, box(width: {:.1}%, height: 100%, fill: {bar})))]",
                            years_text(y),
                            (y / max * 100.0).clamp(3.0, 100.0)
                        ),
                        None => format!("[{name}]"),
                    }
                })
                .collect();
            format!("#stack(spacing: {:.2}em, {})\n", 0.75 * g, rows.join(", "))
        }
        "tags" => {
            let stroke = if dark_here(st, place) {
                "white".to_string()
            } else {
                st.accent.clone()
            };
            let tags: Vec<String> = items
                .iter()
                .map(|i| {
                    format!(
                        "#box(stroke: 0.6pt + {stroke}, radius: 3pt, inset: (x: 0.4em, y: 0.25em), outset: (y: 0.1em))[{}]",
                        label(i)
                    )
                })
                .collect();
            format!("#par(leading: 0.95em)[{}]\n", tags.join("#h(0.35em) "))
        }
        "inline" => format!(
            "#par[{}]\n",
            items
                .iter()
                .map(|i| match years_of(i) {
                    Some(y) if l.skill_years => format!(
                        "{} ({})",
                        inline(i.title.trim()),
                        years_text(y).replace(' ', "~")
                    ),
                    _ => inline(i.title.trim()),
                })
                .collect::<Vec<_>>()
                .join(", ")
        ),
        "list" => format!(
            "#list(tight: true, {})\n",
            items
                .iter()
                .map(|i| format!("[{}]", label(i)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        _ => format!(
            "#stack(spacing: {:.2}em, {})\n",
            0.5 * g,
            items
                .iter()
                .map(|i| format!("[{}]", label(i)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Whether an author ("Last, First") is the CV's own name, given as
/// "Last, First", "Last, F" or "First Last".
fn is_own(author: &str, own: &str) -> bool {
    let own = own.trim();
    if own.is_empty() {
        return false;
    }
    let split = |s: &str| -> (String, String) {
        match s.split_once(',') {
            Some((last, first)) => (last.trim().to_lowercase(), first.trim().to_lowercase()),
            None => {
                let mut parts: Vec<&str> = s.split_whitespace().collect();
                let last = parts.pop().unwrap_or("").to_lowercase();
                (last, parts.join(" ").to_lowercase())
            }
        }
    };
    let (al, af) = split(author);
    let (ol, of) = split(own);
    if al != ol || al.is_empty() {
        return false;
    }
    match (af.chars().next(), of.chars().next()) {
        (Some(a), Some(o)) => a == o,
        _ => true,
    }
}

/// "Hansen A" from "Hansen, Anna Marie" → "Hansen AM".
fn short_author(a: &str) -> String {
    match a.split_once(',') {
        Some((last, first)) => {
            let initials: String = first
                .split(|c: char| c.is_whitespace() || c == '-' || c == '.')
                .filter_map(|p| p.chars().next())
                .filter(|c| c.is_alphabetic())
                .collect();
            if initials.is_empty() {
                last.trim().to_string()
            } else {
                format!("{} {initials}", last.trim())
            }
        }
        None => a.trim().to_string(),
    }
}

/// One publication: authors (own name bold), title, where, year, DOI.
fn publication(r: &Reference, own: &str) -> String {
    let mut s = String::new();
    let authors: Vec<String> = r
        .authors
        .iter()
        .map(|a| {
            let short = escape(&short_author(a));
            if is_own(a, own) {
                format!("#strong[{short}]")
            } else {
                short
            }
        })
        .collect();
    if !authors.is_empty() {
        let _ = write!(s, "{}. ", authors.join(", "));
    }
    let title = r.title.trim().trim_end_matches('.');
    if !title.is_empty() {
        let _ = write!(s, "{}. ", escape(title));
    }
    let container = r.container.trim();
    let mut where_ = String::new();
    if !container.is_empty() {
        let _ = write!(where_, "#emph[{}]", escape(container));
    } else if !r.publisher.trim().is_empty() {
        where_.push_str(&escape(r.publisher.trim()));
    }
    let mut detail = String::new();
    if !r.volume.trim().is_empty() {
        detail.push_str(&escape(r.volume.trim()));
        if !r.issue.trim().is_empty() {
            let _ = write!(detail, "({})", escape(r.issue.trim()));
        }
    }
    if !r.pages.trim().is_empty() {
        let _ = write!(
            detail,
            "{}{}",
            if detail.is_empty() { "" } else { ":" },
            escape(r.pages.trim())
        );
    }
    let year = r.year.trim();
    match (where_.is_empty(), year.is_empty()) {
        (false, false) => {
            let _ = write!(s, "{where_} {}", escape(year));
        }
        (false, true) => s.push_str(&where_),
        (true, false) => s.push_str(&escape(year)),
        _ => {}
    }
    if !detail.is_empty() {
        let _ = write!(s, ";{detail}");
    }
    if !where_.is_empty() || !year.is_empty() {
        s.push('.');
    }
    let doi = r.doi.trim();
    if !doi.is_empty() && !doi.contains(char::is_whitespace) {
        let url = format!("https://doi.org/{doi}");
        let _ = write!(s, " #link({})[doi:{}]", string_literal(&url), escape(doi));
    }
    s
}

/// Year as a number for sorting (unknown years last).
fn year_num(r: &Reference) -> i32 {
    r.year
        .trim()
        .get(..4)
        .and_then(|y| y.parse().ok())
        .unwrap_or(i32::MIN)
}

fn publication_list(s: &Section, st: &Style, place: Place, all: &[Reference]) -> String {
    let wanted: HashSet<&str> = s.keys.iter().map(|k| k.as_str()).collect();
    let mut list: Vec<&Reference> = all
        .iter()
        .filter(|r| wanted.is_empty() || wanted.contains(r.key.as_str()))
        .collect();
    if list.is_empty() {
        return String::new();
    }
    // Newest first; within a year, by title.
    list.sort_by(|a, b| {
        year_num(b)
            .cmp(&year_num(a))
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    let g = st.gap;
    let muted = muted(st, place);
    let mut out = String::new();
    if s.by_year {
        let mut year: Option<String> = None;
        let mut group: Vec<String> = vec![];
        let flush = |out: &mut String, year: &Option<String>, group: &mut Vec<String>| {
            if group.is_empty() {
                return;
            }
            let y = year.clone().unwrap_or_default();
            let _ = writeln!(
                out,
                "#block(above: {:.2}em, below: {:.2}em, text(weight: \"semibold\", fill: {muted})[{}])\n#stack(spacing: {:.2}em, {})",
                0.9 * g,
                0.4 * g,
                escape(if y.is_empty() { "Undated" } else { &y }),
                0.5 * g,
                group.join(", ")
            );
            group.clear();
        };
        for r in list {
            let y = r.year.trim().get(..4).unwrap_or("").to_string();
            if year.as_deref() != Some(y.as_str()) {
                flush(&mut out, &year, &mut group);
                year = Some(y);
            }
            group.push(format!("[{}]", publication(r, &s.own_name)));
        }
        flush(&mut out, &year, &mut group);
    } else {
        let rows: Vec<String> = list
            .iter()
            .map(|r| format!("[{}]", publication(r, &s.own_name)))
            .collect();
        let _ = writeln!(
            out,
            "#set enum(numbering: \"1.\", number-align: start)\n#enum(tight: true, spacing: {:.2}em, reversed: true, {})",
            0.5 * g,
            rows.join(", ")
        );
    }
    format!("#block[\n{out}]\n")
}

/// The contact details as a section of their own.
fn contact_section(c: &Content, st: &Style, place: Place) -> String {
    let body = if st.l.contact_style == "labels" {
        contact_labels(c, st)
    } else if st.l.contact_style == "text" {
        contact_text(c, false)
    } else {
        contact_icons(c, st, place, false)
    };
    if body.is_empty() {
        return String::new();
    }
    with_heading("Contact", &format!("{body}\n"), st, place)
}

/// A new CV with English sample content to type over, in the given design.
pub fn sample(design: &str) -> Cv {
    let item = |id: &str| Item {
        id: id.into(),
        ..Default::default()
    };
    let entry =
        |id: &str, title: &str, org: &str, place: &str, from: &str, to: &str, det: &str| Item {
            title: title.into(),
            organisation: org.into(),
            place: place.into(),
            from: from.into(),
            to: to.into(),
            details: det.into(),
            ..item(id)
        };
    let skill = |id: &str, title: &str, years: &str| Item {
        title: title.into(),
        years: years.into(),
        ..item(id)
    };
    let lang = |id: &str, title: &str, level: &str| Item {
        title: title.into(),
        level: level.into(),
        ..item(id)
    };
    let line = |id: &str, year: &str, title: &str| Item {
        title: title.into(),
        from: year.into(),
        ..item(id)
    };
    let content = Content {
        name: "Your Name".into(),
        headline: "Your title or field".into(),
        photo: String::new(),
        contacts: vec![
            Contact { kind: "email".into(), value: "name@example.com".into() },
            Contact { kind: "phone".into(), value: "+00 00 00 00 00".into() },
            Contact { kind: "place".into(), value: "City, Country".into() },
            Contact { kind: "web".into(), value: "example.com".into() },
        ],
        sections: vec![
            Section {
                id: "profile".into(),
                kind: "text".into(),
                title: "Profile".into(),
                text: "Two or three sentences about what you do, what you are good at and what you are looking for. Change them a little for each application.".into(),
                ..Default::default()
            },
            Section {
                id: "experience".into(),
                kind: "entries".into(),
                title: "Experience".into(),
                items: vec![
                    entry("e1", "Your current job", "Company or organisation", "City", "2022", "present",
                        "- What you are responsible for\n- A result you are proud of, **with a number** if you have one\n- Something you started, changed or taught others"),
                    entry("e2", "An earlier job", "Company or organisation", "City", "2019", "2022",
                        "- The task that says most about you\n- What came out of it"),
                    entry("e3", "A student job or voluntary work", "Company or association", "City", "2017", "2019",
                        "- One line is enough for older jobs"),
                ],
                ..Default::default()
            },
            Section {
                id: "education".into(),
                kind: "entries".into(),
                title: "Education".into(),
                items: vec![
                    entry("d1", "Your latest degree", "School or university", "City", "2017", "2019",
                        "- Thesis or main project: *its title*"),
                    entry("d2", "An earlier degree", "School or university", "City", "2014", "2017", ""),
                ],
                ..Default::default()
            },
            Section {
                id: "skills".into(),
                kind: "skills".into(),
                title: "Skills".into(),
                items: vec![
                    skill("k1", "Project management", "6"),
                    skill("k2", "Writing and editing", "5"),
                    skill("k3", "Spreadsheets", "8"),
                    skill("k4", "A program you know well", "3"),
                    skill("k5", "Driving licence", ""),
                ],
                ..Default::default()
            },
            Section {
                id: "languages".into(),
                kind: "languages".into(),
                title: "Languages".into(),
                items: vec![
                    lang("l1", "First language", "Native"),
                    lang("l2", "Second language", "Fluent"),
                    lang("l3", "Third language", "Basic"),
                ],
                ..Default::default()
            },
            Section {
                id: "awards".into(),
                kind: "list".into(),
                title: "Awards and courses".into(),
                items: vec![
                    line("a1", "2023", "**An award**, who gave it"),
                    line("a2", "2021", "A course or certificate"),
                ],
                ..Default::default()
            },
        ],
    };
    let mut layout = CvLayout::preset(design);
    let (main, side): (Vec<&str>, Vec<&str>) = match layout.design.as_str() {
        "monogram" => (
            vec![
                "profile",
                "experience",
                "education",
                "skills",
                "languages",
                "awards",
            ],
            vec![],
        ),
        "poster" => (
            vec!["experience", "awards"],
            vec!["profile", "education", "skills", "languages"],
        ),
        "ribbon" => (
            vec!["profile", "experience", "education", "awards"],
            vec![CONTACT, "skills", "languages"],
        ),
        "margin" => (
            vec![
                CONTACT,
                "profile",
                "experience",
                "education",
                "skills",
                "languages",
                "awards",
            ],
            vec![],
        ),
        "bold" => (
            vec!["experience", "awards", "skills"],
            vec!["education", "languages", "profile"],
        ),
        _ => (
            vec!["experience", "education", "awards"],
            vec!["profile", "skills", "languages"],
        ),
    };
    layout.main = main.into_iter().map(String::from).collect();
    layout.side = side.into_iter().map(String::from).collect();
    Cv {
        content,
        versions: vec![Version {
            name: "Main".into(),
            layout,
            hidden: vec![],
        }],
        active: 0,
    }
}

/// A new CV as an editor document: one `cv` block.
pub fn sample_doc(design: &str) -> Value {
    let cv = sample(design);
    serde_json::json!({"type": "doc", "content": [
        {"type": "cv", "attrs": {"data": serde_json::to_string(&cv).unwrap_or_default()}}
    ]})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_marks_and_escapes() {
        assert_eq!(inline("a **b** c"), "a #strong[b] c");
        assert_eq!(inline("*x*"), "#emph[x]");
        assert_eq!(inline("#danger [x]"), "\\#danger \\[x\\]");
        assert_eq!(inline("2 * 3"), "2 \\* 3");
        assert_eq!(inline("**"), "\\*\\*");
    }

    #[test]
    fn own_name_matches_last_name_and_initial() {
        assert!(is_own("Morgan, Alex", "Morgan, A"));
        assert!(is_own("Morgan, Alex", "Alex Morgan"));
        assert!(!is_own("Morgan, Beth", "Morgan, A"));
        assert!(!is_own("Moran, Alex", "Morgan, A"));
        assert_eq!(short_author("Hansen, Anna Marie"), "Hansen AM");
    }

    #[test]
    fn layout_is_sanitized() {
        let mut l = CvLayout::preset("ribbon");
        l.arrangement = "weird".into();
        l.accent = "red; #evil".into();
        l.font_size = 99.0;
        let s = l.sanitized();
        assert_eq!(s.arrangement, "one");
        assert_eq!(s.header, "top");
        assert_eq!(s.accent, "#16181d");
        assert_eq!(s.font_size, 12.0);
    }

    #[test]
    fn initials_of_names() {
        assert_eq!(initials("Ann Marie Berg"), "AB");
        assert_eq!(initials("Åse"), "Å");
        assert_eq!(initials("  "), "");
    }

    #[test]
    fn older_cvs_keep_their_look() {
        // A layout saved before header_fill, header_align, highlight and timeline were
        // added, from a design that is no longer offered.
        let mut old = serde_json::to_value(CvLayout::preset("contrast")).unwrap();
        for k in ["headerFill", "headerAlign", "timeline", "highlight"] {
            old.as_object_mut().unwrap().remove(k);
        }
        for (k, v) in [
            ("design", "ink"),
            ("nameStyle", "block"),
            ("headingStyle", "label"),
            ("sidebarStyle", "card"),
            ("skills", "bars"),
            ("dates", "left"),
        ] {
            old[k] = v.into();
        }
        let l: CvLayout = serde_json::from_value(old).unwrap();
        let l = l.sanitized();
        assert!(!l.header_fill && !l.timeline);
        assert_eq!(l.header_align, "left");
        assert_eq!(l.highlight, l.accent);
        assert_eq!(l.name_style, "block");
        assert_eq!(l.heading_style, "label");
        assert_eq!(l.sidebar_style, "card");
        assert_eq!(l.skills, "bars");
    }

    #[test]
    fn sections_not_placed_go_to_main() {
        let mut cv = sample("contrast");
        cv.content.sections.push(Section {
            id: "new".into(),
            kind: "text".into(),
            title: "New".into(),
            ..Default::default()
        });
        let (main, side) = arrange(&cv, &cv.versions[0].layout);
        assert_eq!(main.last().map(|s| s.as_str()), Some("new"));
        assert!(side.contains(&"skills".to_string()));
        // One column: everything in the main column.
        let mut one = cv.versions[0].layout.clone();
        one.arrangement = "one".into();
        let (main, side) = arrange(&cv, &one);
        assert!(side.is_empty());
        assert!(main.contains(&"skills".to_string()));
    }

    #[test]
    fn broken_data_gives_one_version() {
        let cv = Cv::of(&serde_json::json!({"data": "not json"}));
        assert_eq!(cv.versions.len(), 1);
        let cv = Cv::of(&serde_json::json!({"data": "{\"active\": 7}"}));
        assert_eq!(cv.active, 0);
    }

    #[test]
    fn hidden_items_are_left_out() {
        let mut cv = sample("monogram");
        cv.versions[0].hidden.push("e2".into());
        cv.versions[0].hidden.push("awards".into());
        let src = to_typst(&cv, &[], None);
        assert!(!src.contains("An earlier job"));
        assert!(!src.contains("An award"));
        assert!(src.contains("Your current job"));
    }

    #[test]
    fn typed_text_cannot_inject_code() {
        let mut cv = sample("poster");
        cv.content.name = "#panic(\"x\")".into();
        cv.content.sections[1].items[0].details = "- ]#panic(\"y\")[".into();
        let src = to_typst(&cv, &[], None);
        // Only the PDF title (a string) holds the text unescaped.
        let markup: String = src.lines().skip(1).collect();
        assert!(!markup.replace("\\#", "").contains("#panic"));
    }
}
