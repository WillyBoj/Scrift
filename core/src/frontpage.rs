//! Front pages (Insert → Front page): a page of its own at the start of the
//! document with the title, authors, supervisor, institution, date and a
//! logo, laid out by one of a few templates. The "article" and "assignment"
//! templates are a title block at the top of the first page instead. The
//! templates with a design of their own are in `frontpage/covers.rs`.
//!
//! Stored on a `frontPage` block:
//!
//! ```json
//! { "type": "frontPage", "attrs": { "template": "thesis",
//!   "fields": "{\"title\": \"…\", \"authors\": \"Ann Hansen\\nBo Lund\", …}" } }
//! ```
//!
//! Fields: `kind` (Master's thesis), `title`, `subtitle`, `authors`,
//! `institution`, `supervisor`, `cosupervisor`, `showSupervisors` (`no`
//! hides both), `date`, `note`, `logo` (a picture in the document's assets),
//! `logoPlace` (`left`, `right`, `center`), `image` (a picture in the middle
//! of the page), `imageSize` (`small`, `medium`, `large`), `color`, `accent` (a second colour) and `font`
//! (`document`: the document's font instead of the template's). The last two
//! are only used by the newer templates. Lines in a field stay lines. All text is escaped, so a front page cannot inject Typst code.

use std::fmt::Write as _;

use serde_json::Value;

mod covers;

use crate::convert::{css_color, escape, string_literal};
use crate::layout::Layout;

/// The templates: id, name, and what it is for.
pub const TEMPLATES: [(&str, &str, &str); 14] = [
    (
        "thesis",
        "Thesis",
        "Institution at the top, title in the middle, details at the bottom",
    ),
    ("plain", "Classic", "Centred, like a LaTeX title page"),
    ("report", "Report", "A coloured band with the title"),
    (
        "modern",
        "Modern",
        "A coloured bar down the side, large title",
    ),
    (
        "article",
        "Journal article",
        "A title block on the first page, no page of its own",
    ),
    (
        "assignment",
        "Assignment",
        "A heading for a short paper on the first page, no page of its own",
    ),
    (
        "frame",
        "Frame",
        "A double frame with corner pieces, everything centred",
    ),
    (
        "overview",
        "Overview",
        "A large title, and the details in a ruled list",
    ),
    (
        "notebook",
        "Notebook",
        "A dotted cover with a spine and a label",
    ),
    (
        "panel",
        "Side panel",
        "The details on a coloured panel beside the title",
    ),
    ("waves", "Waves", "The title over layered waves"),
    (
        "tiles",
        "Tiles",
        "A pattern of geometric tiles above the title",
    ),
    (
        "photo",
        "Photo",
        "Your picture across the top, the title on a panel over it",
    ),
    (
        "poster",
        "Poster",
        "The whole page in colour with a very large title",
    ),
];

/// Whether a template has a page of its own, rather than a title block
/// above the text.
pub fn own_page(template: &str) -> bool {
    !matches!(template, "article" | "assignment")
}

/// The colour of a thesis front page that names none. Only front pages made
/// before Scrift 1.0 name none; it is kept so that they don't change. New
/// ones are given [`COLOR`].
pub const THESIS_RED: &str = "#7d2a35";

/// The colour the plainer templates start with.
pub const COLOR: &str = "#3f4a5a";

/// The colour and the second colour a template starts with.
pub fn colors(template: &str) -> (&'static str, &'static str) {
    match template {
        "assignment" => ("#26364d", "#d9683c"),
        "frame" => ("#6b2737", "#b8903f"),
        "overview" => ("#0f5257", "#c8452f"),
        "notebook" => ("#2f6f5e", "#1d3a36"),
        "panel" => ("#40305e", "#f08a5d"),
        "waves" => ("#12355b", "#3aa6b9"),
        "tiles" => ("#1f3c88", "#ee6f57"),
        "photo" => ("#22404a", "#e9a23b"),
        "poster" => ("#ffc629", "#1b1e24"),
        _ => (COLOR, COLOR),
    }
}

/// The fields of a front page, as typed.
#[derive(Default, Debug, Clone)]
pub struct Fields {
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub authors: String,
    pub institution: String,
    pub supervisor: String,
    pub cosupervisor: String,
    /// Supervisors can be kept but left off the page.
    pub show_supervisors: bool,
    pub date: String,
    pub note: String,
    pub logo: String,
    /// `left`, `right` or `center` at the top; empty: where the template puts it.
    pub logo_place: String,
    /// A picture in the middle of the page.
    pub image: String,
    /// `small`, `medium` or `large`.
    pub image_size: String,
    pub color: String,
    /// The second colour, in the templates that have one.
    pub accent: String,
    /// `document`: the document's font, not the template's.
    pub font: String,
}

impl Fields {
    pub fn of(attrs: &Value) -> Fields {
        let v = match &attrs["fields"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::Null),
            v @ Value::Object(_) => v.clone(),
            _ => Value::Null,
        };
        let get = |k: &str| {
            v[k].as_str()
                .unwrap_or("")
                .chars()
                .take(3000)
                .collect::<String>()
                .trim()
                .to_string()
        };
        Fields {
            kind: get("kind"),
            title: get("title"),
            subtitle: get("subtitle"),
            authors: get("authors"),
            institution: get("institution"),
            supervisor: get("supervisor"),
            cosupervisor: get("cosupervisor"),
            show_supervisors: get("showSupervisors") != "no",
            date: get("date"),
            note: get("note"),
            logo: get("logo"),
            logo_place: match get("logoPlace").as_str() {
                p @ ("left" | "right" | "center") => p.to_string(),
                _ => String::new(),
            },
            image: get("image"),
            image_size: get("imageSize"),
            color: get("color"),
            accent: get("accent"),
            font: get("font"),
        }
    }
}

/// The template of a front page block (an unknown one is Classic).
pub fn template_of(attrs: &Value) -> &'static str {
    let t = match attrs["template"].as_str().unwrap_or("") {
        // Before Scrift 1.0 a template of its own.
        "thesis-b5" => "thesis",
        t => t,
    };
    TEMPLATES
        .iter()
        .map(|(id, _, _)| *id)
        .find(|id| *id == t)
        .unwrap_or("plain")
}

/// Text as Typst markup, lines kept.
fn m(text: &str) -> String {
    text.lines()
        .map(|l| escape(l.trim()))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" \\ ")
}

/// Labels in the document's language.
struct Words {
    supervisor: &'static str,
    supervisors: &'static str,
    cosupervisor: &'static str,
    cosupervisors: &'static str,
    author: &'static str,
    authors: &'static str,
    institution: &'static str,
    date: &'static str,
    details: &'static str,
}

fn words(lang: &str) -> Words {
    if lang.starts_with("da") {
        Words {
            supervisor: "Vejleder",
            supervisors: "Vejledere",
            cosupervisor: "Medvejleder",
            cosupervisors: "Medvejledere",
            author: "Forfatter",
            authors: "Forfattere",
            institution: "Institution",
            date: "Dato",
            details: "Oplysninger",
        }
    } else {
        Words {
            supervisor: "Supervisor",
            supervisors: "Supervisors",
            cosupervisor: "Co-supervisor",
            cosupervisors: "Co-supervisors",
            author: "Author",
            authors: "Authors",
            institution: "Institution",
            date: "Date",
            details: "Details",
        }
    }
}

/// A picture path, if it is one in the document's own folder.
fn safe_src(src: &str) -> Option<&str> {
    let src = src.trim();
    (!src.is_empty() && !src.contains("..") && !src.starts_with('/') && !src.contains(':'))
        .then_some(src)
}

/// The logo, if any.
fn logo(f: &Fields, height: &str) -> Option<String> {
    let src = safe_src(&f.logo)?;
    Some(format!(
        "image({}, height: {height}, fit: \"contain\")",
        string_literal(src)
    ))
}

/// The logo across the top of the page, where the person chose to put it.
fn logo_on_top(f: &Fields, height: &str) -> Option<String> {
    let l = logo(f, height)?;
    let at = match f.logo_place.as_str() {
        "right" => "right",
        "center" => "center",
        _ => "left",
    };
    Some(format!("#align({at}, {l})\n#v(0.6em)"))
}

/// The picture in the middle of the page, at most 8 cm high.
fn middle_image(f: &Fields) -> Option<String> {
    picture(f, "8cm")
}

/// How wide the picture is.
fn image_width(size: &str) -> &'static str {
    match size {
        "small" => "35%",
        "large" => "85%",
        _ => "60%",
    }
}

/// The picture, at most `max` high.
fn picture(f: &Fields, max: &str) -> Option<String> {
    let src = string_literal(safe_src(&f.image)?);
    let width = image_width(&f.image_size);
    Some(format!(
        "#align(center, context {{ let im = image({src}, width: {width}); if measure(im).height > {max} {{ image({src}, height: {max}) }} else {{ im }} }})"
    ))
}

/// The supervisor lines: "Supervisors: A, B" and "Co-supervisor: C".
fn supervisors(f: &Fields, w: &Words) -> String {
    if !f.show_supervisors {
        return String::new();
    }
    let line = |text: &str, one: &str, many: &str| {
        let names: Vec<String> = text
            .lines()
            .map(|l| escape(l.trim()))
            .filter(|l| !l.is_empty())
            .collect();
        match names.len() {
            0 => None,
            1 => Some(format!("{one}: {}", names[0])),
            _ => Some(format!("{many}: {}", names.join(", "))),
        }
    };
    [
        line(&f.supervisor, w.supervisor, w.supervisors),
        line(&f.cosupervisor, w.cosupervisor, w.cosupervisors),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" \\ ")
}

/// A title block above the text, across all columns.
fn title_block(layout: &Layout, content: &str, align: &str) -> String {
    let block = format!(
        "block(width: 100%, below: 1.6em)[\n#set align({align})\n#set par(justify: false, first-line-indent: 0pt)\n{content}]"
    );
    if layout.columns > 1 {
        format!("#place(top, scope: \"parent\", float: true, clearance: 1.6em, {block})\n")
    } else {
        format!("#{block}\n")
    }
}

/// The front page as Typst markup, to put at the start of the body.
pub fn to_typst(attrs: &Value, layout: &Layout, lang: &str) -> String {
    let mut f = Fields::of(attrs);
    // Typed once: an empty title or author list comes from File → Info.
    let info = layout.info.sanitized();
    if f.title.is_empty() {
        f.title = info.title.clone();
    }
    if f.authors.is_empty() {
        f.authors = info.authors.join("\n");
    }
    let template = template_of(attrs);
    let w = words(lang);
    let default_color = if template == "thesis" {
        THESIS_RED
    } else {
        COLOR
    };
    let color = css_color(&f.color)
        .or_else(|| css_color(default_color))
        .unwrap_or_else(|| "black".into());
    let title_font = {
        let t = layout.style("title").font;
        if t.trim().is_empty() {
            String::new()
        } else {
            format!("font: {}, ", string_literal(&t))
        }
    };
    if !matches!(
        template,
        "thesis" | "plain" | "report" | "modern" | "article"
    ) {
        return covers::to_typst(template, &f, layout, &w, &title_font);
    }
    let sup = supervisors(&f, &w);
    let pic = middle_image(&f);
    let mut body = String::new();
    // Only what is filled in is placed; `put` adds it after the given code.
    let put = |out: &mut String, cond: bool, code: String| {
        if cond {
            out.push_str(&code);
            out.push('\n');
        }
    };
    let page = |margin: &str, background: &str, body: &str| {
        format!(
            "#page(header: none, footer: none, numbering: none, columns: 1, margin: {margin}, background: {background})[\n#set par(justify: false, first-line-indent: 0pt)\n#set text(hyphenate: false)\n{body}]\n#counter(page).update(1)\n"
        )
    };

    match template {
        "thesis" => {
            // Smaller on B5 paper, and in the B5 template of older documents.
            let small = layout.paper == "iso-b5" || attrs["template"] == "thesis-b5";
            // Logo and institution at the top, a red rule, the title low on
            // the page, and the details at the bottom.
            let height = if small { "1.7cm" } else { "2cm" };
            let inst = format!(
                "text(size: 0.9em, tracking: 0.06em, fill: {color})[#upper[{}]]",
                m(&f.institution)
            );
            match (logo(&f, height), f.logo_place.as_str()) {
                (Some(l), "right") => {
                    let _ = writeln!(
                        body,
                        "#grid(columns: (1fr, auto), column-gutter: 0.7cm, align: horizon, {inst}, {l})"
                    );
                }
                (Some(l), "center") => {
                    let _ = writeln!(body, "#align(center, {l})\n#v(0.8em)\n#{inst}");
                }
                (Some(l), _) => {
                    let _ = writeln!(
                        body,
                        "#grid(columns: (auto, 1fr), column-gutter: 0.7cm, align: horizon, {l}, {inst})"
                    );
                }
                (None, _) if !f.institution.is_empty() => {
                    let _ = writeln!(body, "#{inst}");
                }
                _ => {}
            }
            let _ = writeln!(
                body,
                "#v(0.5em)\n#line(length: 100%, stroke: 0.9pt + {color})\n#v(1fr)"
            );
            put(
                &mut body,
                !f.kind.is_empty(),
                format!(
                    "#text(size: 1.05em, tracking: 0.07em, fill: {color})[#upper[{}]]\n#v(0.5em)",
                    m(&f.kind)
                ),
            );
            put(
                &mut body,
                !f.title.is_empty(),
                format!(
                    "#par(leading: 0.45em)[#text({title_font}size: {}, fill: {color})[{}]]",
                    if small { "2.5em" } else { "2.9em" },
                    m(&f.title)
                ),
            );
            put(
                &mut body,
                !f.subtitle.is_empty(),
                format!("#v(0.8em)\n#text(size: 1.45em)[{}]", m(&f.subtitle)),
            );
            put(
                &mut body,
                !f.authors.is_empty(),
                format!(
                    "#v(2em)\n#text(size: 1.3em, weight: \"bold\")[{}]",
                    m(&f.authors)
                ),
            );
            match &pic {
                Some(p) => {
                    let _ = writeln!(body, "#v(1fr)\n{p}\n#v(1fr)");
                }
                None => {
                    let _ = writeln!(body, "#v(2fr)");
                }
            }
            let details: Vec<String> = [sup, m(&f.date), m(&f.note)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            if !details.is_empty() {
                let _ = writeln!(
                    body,
                    "#line(length: 100%, stroke: 0.5pt + {color})\n#v(0.4em)\n#text(size: 1.05em)[{}]",
                    details.join(" \\ ")
                );
            }
            let margin = if small {
                "(x: 2cm, top: 2cm, bottom: 2.2cm)"
            } else {
                "(x: 2.5cm, top: 2.3cm, bottom: 2.5cm)"
            };
            page(margin, "none", &body)
        }
        "report" => {
            // A coloured band across the top with the title in white.
            let mut band = String::new();
            put(
                &mut band,
                !f.kind.is_empty(),
                format!(
                    "#text(size: 0.9em, tracking: 0.08em)[#upper[{}]]\n#v(0.6em)",
                    m(&f.kind)
                ),
            );
            put(
                &mut band,
                !f.title.is_empty(),
                format!(
                    "#par(leading: 0.45em)[#text({title_font}size: 2.5em, weight: \"bold\")[{}]]",
                    m(&f.title)
                ),
            );
            put(
                &mut band,
                !f.subtitle.is_empty(),
                format!("#v(0.6em)\n#text(size: 1.3em)[{}]", m(&f.subtitle)),
            );
            // A logo placed by hand goes at the top of the band.
            let band_logo = if f.logo_place.is_empty() {
                String::new()
            } else {
                logo_on_top(&f, "1.6cm").unwrap_or_default()
            };
            let _ = writeln!(
                body,
                "#block(width: 100%, fill: {color}, inset: (x: 2.5cm, top: {}, bottom: 1.6cm))[\n#set text(fill: white)\n{band_logo}\n{band}]",
                if band_logo.is_empty() { "4cm" } else { "1.6cm" }
            );
            let mut rest = String::new();
            put(
                &mut rest,
                !f.authors.is_empty(),
                format!("#text(size: 1.2em, weight: \"bold\")[{}]", m(&f.authors)),
            );
            put(
                &mut rest,
                !f.institution.is_empty(),
                format!("#v(0.6em)\n{}", m(&f.institution)),
            );
            put(&mut rest, !sup.is_empty(), format!("#v(1em)\n{sup}"));
            let _ = writeln!(body, "#pad(x: 2.5cm, top: 1.4cm)[\n{rest}]\n#v(1fr)");
            if let Some(p) = &pic {
                let _ = writeln!(body, "#pad(x: 2.5cm)[{p}]\n#v(1fr)");
            }
            let mut foot = String::new();
            put(&mut foot, !f.date.is_empty(), m(&f.date));
            put(
                &mut foot,
                !f.note.is_empty(),
                format!("#v(0.3em)\n#text(size: 0.9em)[{}]", m(&f.note)),
            );
            let logo = if f.logo_place.is_empty() {
                logo(&f, "1.8cm").unwrap_or_else(|| "[]".into())
            } else {
                "[]".into()
            };
            let _ = writeln!(
                body,
                "#pad(x: 2.5cm, bottom: 2.2cm)[#grid(columns: (1fr, auto), align: bottom, [\n{foot}], {logo})]"
            );
            page("0pt", "none", &body)
        }
        "modern" => {
            // A coloured bar down the left edge; the title large, low left.
            if let Some(l) = logo(&f, "1.8cm") {
                let at = match f.logo_place.as_str() {
                    "left" => "left",
                    "center" => "center",
                    _ => "right",
                };
                let _ = writeln!(body, "#align({at}, {l})");
            }
            let _ = writeln!(body, "#v(1fr)");
            put(
                &mut body,
                !f.kind.is_empty(),
                format!(
                    "#text(size: 0.95em, weight: \"bold\", fill: {color})[{}]\n#v(0.5em)",
                    m(&f.kind)
                ),
            );
            put(
                &mut body,
                !f.title.is_empty(),
                format!(
                    "#par(leading: 0.4em)[#text({title_font}size: 3em, weight: \"bold\")[{}]]",
                    m(&f.title)
                ),
            );
            put(
                &mut body,
                !f.subtitle.is_empty(),
                format!(
                    "#v(0.8em)\n#text(size: 1.35em, fill: luma(35%))[{}]",
                    m(&f.subtitle)
                ),
            );
            let _ = writeln!(
                body,
                "#v(1.2em)\n#line(length: 3cm, stroke: 3pt + {color})\n#v(1.2em)"
            );
            put(
                &mut body,
                !f.authors.is_empty(),
                format!("#text(size: 1.15em)[{}]", m(&f.authors)),
            );
            put(
                &mut body,
                !f.institution.is_empty(),
                format!("#v(0.5em)\n#text(fill: luma(35%))[{}]", m(&f.institution)),
            );
            match &pic {
                Some(p) => {
                    let _ = writeln!(body, "#v(1fr)\n{p}\n#v(1fr)");
                }
                None => {
                    let _ = writeln!(body, "#v(2fr)");
                }
            }
            let details: Vec<String> = [sup, m(&f.date), m(&f.note)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            put(
                &mut body,
                !details.is_empty(),
                format!("#text(size: 0.92em)[{}]", details.join(" \\ ")),
            );
            page(
                "(left: 3.4cm, right: 2.4cm, y: 2.5cm)",
                &format!("place(left + top, rect(width: 1.3cm, height: 100%, fill: {color}))"),
                &body,
            )
        }
        "article" => {
            // A block at the top of the first page; the text follows.
            let mut b = String::new();
            put(
                &mut b,
                !f.kind.is_empty(),
                format!(
                    "#text(size: 0.85em, tracking: 0.08em, fill: {color})[#upper[{}]]\n#v(0.3em)",
                    m(&f.kind)
                ),
            );
            put(
                &mut b,
                !f.title.is_empty(),
                format!(
                    "#par(leading: 0.45em)[#text({title_font}size: 1.9em, weight: \"bold\")[{}]]",
                    m(&f.title)
                ),
            );
            put(
                &mut b,
                !f.subtitle.is_empty(),
                format!("#v(0.3em)\n#text(size: 1.2em)[{}]", m(&f.subtitle)),
            );
            put(
                &mut b,
                !f.authors.is_empty(),
                format!("#v(0.9em)\n#text(size: 1.05em)[{}]", m(&f.authors)),
            );
            put(
                &mut b,
                !f.institution.is_empty(),
                format!(
                    "#v(0.3em)\n#text(size: 0.88em, style: \"italic\")[{}]",
                    m(&f.institution)
                ),
            );
            let small: Vec<String> = [sup, m(&f.date), m(&f.note)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect();
            put(
                &mut b,
                !small.is_empty(),
                format!("#v(0.5em)\n#text(size: 0.85em)[{}]", small.join(" \\ ")),
            );
            if let Some(p) = &pic {
                let _ = writeln!(b, "#v(0.8em)\n{p}");
            }
            title_block(
                layout,
                &format!("{b}#v(0.6em)\n#line(length: 30%, stroke: 0.5pt + {color})\n"),
                "center",
            )
        }
        _ => {
            // Classic: everything centred, as a LaTeX title page.
            // A logo placed by hand goes across the top; otherwise above the title.
            if !f.logo_place.is_empty()
                && let Some(l) = logo_on_top(&f, "2cm")
            {
                let _ = writeln!(body, "{l}");
            }
            let _ = writeln!(body, "#set align(center)\n#v(1fr)");
            if f.logo_place.is_empty()
                && let Some(l) = logo(&f, "2.4cm")
            {
                let _ = writeln!(body, "#{l}\n#v(1.4cm)");
            }
            put(
                &mut body,
                !f.kind.is_empty(),
                format!(
                    "#text(size: 1.05em, tracking: 0.08em)[#smallcaps[{}]]\n#v(1.2em)",
                    m(&f.kind)
                ),
            );
            put(
                &mut body,
                !f.title.is_empty(),
                format!(
                    "#par(leading: 0.45em)[#text({title_font}size: 2.3em, weight: \"bold\")[{}]]",
                    m(&f.title)
                ),
            );
            put(
                &mut body,
                !f.subtitle.is_empty(),
                format!("#v(0.8em)\n#text(size: 1.35em)[{}]", m(&f.subtitle)),
            );
            put(
                &mut body,
                !f.authors.is_empty(),
                format!("#v(3em)\n#text(size: 1.2em)[{}]", m(&f.authors)),
            );
            put(
                &mut body,
                !f.institution.is_empty(),
                format!("#v(1.2em)\n{}", m(&f.institution)),
            );
            put(&mut body, !sup.is_empty(), format!("#v(1.6em)\n{sup}"));
            match &pic {
                Some(p) => {
                    let _ = writeln!(body, "#v(1fr)\n{p}\n#v(1fr)");
                }
                None => {
                    let _ = writeln!(body, "#v(2fr)");
                }
            }
            put(&mut body, !f.date.is_empty(), m(&f.date));
            put(
                &mut body,
                !f.note.is_empty(),
                format!("#v(0.5em)\n#text(size: 0.9em)[{}]", m(&f.note)),
            );
            let _ = writeln!(body, "#v(0.5fr)");
            page("auto", "none", &body)
        }
    }
}

/// Sample fields for the template gallery.
pub fn sample(template: &str, lang: &str) -> Value {
    let da = lang.starts_with("da");
    let kind = match template {
        "thesis" | "frame" | "overview" | "panel" | "tiles" => {
            if da {
                "Speciale"
            } else {
                "Master's thesis"
            }
        }
        "report" | "waves" | "photo" | "poster" => {
            if da {
                "Rapport"
            } else {
                "Report"
            }
        }
        "assignment" | "notebook" => {
            if da {
                "Opgave"
            } else {
                "Assignment"
            }
        }
        _ => "",
    };
    serde_json::json!({
        "kind": kind,
        "title": if da { "Søvn og hjertesundhed" } else { "Sleep and heart health" },
        "subtitle": if da { "En registerbaseret kohorteundersøgelse" } else { "A register-based cohort study" },
        "authors": "Anna Hansen",
        "institution": if template == "thesis" {
            if da { "Universitet\nSundhedsvidenskabeligt Fakultet" } else { "University\nFaculty of Health Sciences" }
        } else if da { "Institut for Folkesundhedsvidenskab" } else { "Department of Public Health" },
        "supervisor": "Lars Jensen",
        "date": if da { "1. juni 2027" } else { "1 June 2027" },
        "note": "",
        "color": colors(template).0,
        "accent": colors(template).1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_template_writes_what_is_filled_in() {
        let layout = Layout::default();
        for (id, _, _) in TEMPLATES {
            let attrs = json!({"template": id, "fields": json!({
                "kind": "Master's thesis", "title": "A #title [x]", "authors": "Ann\nBo",
                "supervisor": "Kim\nLee", "date": "1 June", "logo": "assets/logo.png"}).to_string()});
            let code = to_typst(&attrs, &layout, "en");
            assert!(code.contains("A \\#title \\[x\\]"), "{id}: escaped title");
            assert!(code.contains("Ann \\ Bo"), "{id}: lines kept");
            if id == "overview" {
                assert!(code.contains("[Supervisors], [Kim \\ Lee]"), "{code}");
            } else {
                assert!(code.contains("Supervisors: Kim, Lee"), "{id}");
            }
            assert_eq!(
                code.contains("image(\"assets/logo.png\""),
                id != "article",
                "{id}"
            );
            assert_eq!(code.contains("#page("), own_page(id), "{id}");
        }
    }

    #[test]
    fn thesis_is_smaller_on_b5_paper() {
        let page = |template: &str, paper: &str| {
            let layout = Layout {
                paper: paper.into(),
                ..Layout::default()
            };
            to_typst(
                &json!({"template": template, "fields": json!({"title": "T"}).to_string()}),
                &layout,
                "en",
            )
        };
        assert!(page("thesis", "a4").contains("size: 2.9em"));
        assert!(page("thesis", "iso-b5").contains("size: 2.5em"));
        // Older documents keep the look they had.
        assert_eq!(page("thesis-b5", "a4"), page("thesis", "iso-b5"));
    }

    #[test]
    fn supervisors_logo_place_and_middle_picture() {
        let layout = Layout::default();
        let make = |extra: serde_json::Value| {
            let mut f = json!({"title": "T", "supervisor": "Kim", "cosupervisor": "Lee\nMo",
                "logo": "assets/logo.png", "image": "assets/photo.jpg"});
            for (k, v) in extra.as_object().unwrap() {
                f[k] = v.clone();
            }
            json!({"template": "thesis", "fields": f.to_string()})
        };
        let code = to_typst(&make(json!({})), &layout, "en");
        assert!(
            code.contains("Supervisor: Kim \\ Co-supervisors: Lee, Mo"),
            "{code}"
        );
        assert!(code.contains("image(\"assets/photo.jpg\", width: 60%)"));
        assert!(
            code.contains("columns: (auto, 1fr)"),
            "logo left by default"
        );
        let right = to_typst(
            &make(json!({"logoPlace": "right", "imageSize": "large"})),
            &layout,
            "en",
        );
        assert!(right.contains("columns: (1fr, auto)") && right.contains("width: 85%"));
        let hidden = to_typst(&make(json!({"showSupervisors": "no"})), &layout, "da");
        assert!(!hidden.contains("Kim") && !hidden.contains("Lee"));
        let da = to_typst(&make(json!({})), &layout, "da");
        assert!(da.contains("Vejleder: Kim \\ Medvejledere: Lee, Mo"));
        for (id, _, _) in TEMPLATES {
            let a = json!({"template": id, "fields": json!({"title": "T", "logo": "l.png", "logoPlace": "right",
                "image": "p.png", "imageSize": "small"}).to_string()});
            let c = to_typst(&a, &layout, "en");
            // Photo has the picture across the page.
            let width = if id == "photo" { "100%" } else { "35%" };
            assert!(
                c.contains(&format!("image(\"p.png\", width: {width}")),
                "{id}"
            );
        }
        let bad = json!({"template": "plain", "fields": json!({"image": "../x.png", "logoPlace": "nowhere"}).to_string()});
        assert!(!to_typst(&bad, &layout, "en").contains("x.png"));
    }

    #[test]
    fn covers_use_both_colours_and_a_font_of_choice() {
        let layout = Layout::default();
        let page = |fields: Value| {
            to_typst(
                &json!({"template": "waves", "fields": fields.to_string()}),
                &layout,
                "en",
            )
        };
        let own = page(json!({"title": "T"}));
        assert!(own.contains("#12355b") && own.contains("#3aa6b9"));
        assert!(own.contains("Source Sans 3"));
        let changed = page(json!({"title": "T", "color": "#ffe", "accent": "#00ff00",
            "font": "document", "date": "1 June"}));
        assert!(changed.contains("#ffffee") && changed.contains("#00ff00"));
        assert!(!changed.contains("Source Sans 3"));
        assert!(
            !changed.contains("fill: white"),
            "dark text on a light colour"
        );
    }

    #[test]
    fn odd_values_are_harmless() {
        let layout = Layout::default();
        let attrs = json!({"template": "nope", "fields": json!({
            "title": "x", "logo": "../../secret.png", "color": "red); panic(\""}).to_string()});
        let code = to_typst(&attrs, &layout, "da");
        assert!(!code.contains("secret") && !code.contains("panic"));
        assert!(
            code.contains("align(center)"),
            "unknown templates are Classic"
        );
        assert!(to_typst(&json!({}), &layout, "en").contains("#page("));
        for (id, _, _) in TEMPLATES {
            let attrs = json!({"template": id, "fields": json!({"title": "x", "image": "../secret.png",
                "accent": "red); panic(\"", "font": "x\"); panic(\""}).to_string()});
            let code = to_typst(&attrs, &layout, "en");
            assert!(!code.contains("secret") && !code.contains("panic"), "{id}");
        }
    }
}
