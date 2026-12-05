//! Front pages (Insert → Front page): a page of its own at the start of the
//! document with the title, authors, supervisor, institution, date and a
//! logo, laid out by one of a few templates. The "article" template is a
//! title block at the top of the first page instead.
//!
//! Stored on a `frontPage` block:
//!
//! ```json
//! { "type": "frontPage", "attrs": { "template": "thesis",
//!   "fields": "{\"title\": \"…\", \"authors\": \"Ann Hansen\\nBo Lund\", …}" } }
//! ```
//!
//! Fields: `kind` (Master's thesis), `title`, `subtitle`, `authors`,
//! `institution`, `supervisor`, `date`, `note`, `logo` (a picture in the
//! document's assets) and `color` (`#rrggbb`). Lines in a field stay
//! lines. All text is escaped, so a front page cannot inject Typst code.

use std::fmt::Write as _;

use serde_json::Value;

use crate::convert::{css_color, escape, string_literal};
use crate::layout::Layout;

/// The templates: id, name, and what it is for.
pub const TEMPLATES: [(&str, &str, &str); 6] = [
    (
        "thesis",
        "Thesis",
        "Institution at the top, title in the middle, details at the bottom",
    ),
    (
        "thesis-b5",
        "Thesis on B5 paper",
        "The same layout sized for B5, often used for printed PhD theses",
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
];

/// The thesis templates' colour, unless another is chosen.
pub const THESIS_RED: &str = "#7d2a35";

/// The fields of a front page, as typed.
#[derive(Default, Debug, Clone)]
pub struct Fields {
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub authors: String,
    pub institution: String,
    pub supervisor: String,
    pub date: String,
    pub note: String,
    pub logo: String,
    pub color: String,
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
            date: get("date"),
            note: get("note"),
            logo: get("logo"),
            color: get("color"),
        }
    }
}

/// The template of a front page block (an unknown one is Classic).
pub fn template_of(attrs: &Value) -> &'static str {
    let t = attrs["template"].as_str().unwrap_or("");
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
}

fn words(lang: &str) -> Words {
    if lang.starts_with("da") {
        Words {
            supervisor: "Vejleder",
            supervisors: "Vejledere",
        }
    } else {
        Words {
            supervisor: "Supervisor",
            supervisors: "Supervisors",
        }
    }
}

/// The logo, if any. Only a picture in the document's own folder.
fn logo(f: &Fields, height: &str) -> Option<String> {
    let src = f.logo.trim();
    if src.is_empty() || src.contains("..") || src.starts_with('/') || src.contains(':') {
        return None;
    }
    Some(format!(
        "image({}, height: {height}, fit: \"contain\")",
        string_literal(src)
    ))
}

/// The front page as Typst markup, to put at the start of the body.
pub fn to_typst(attrs: &Value, layout: &Layout, lang: &str) -> String {
    let f = Fields::of(attrs);
    let template = template_of(attrs);
    let w = words(lang);
    let default_color = if template.starts_with("thesis") {
        THESIS_RED
    } else {
        "#3f4a5a"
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
    let sup = if f.supervisor.is_empty() {
        String::new()
    } else {
        let label = if f
            .supervisor
            .lines()
            .filter(|l| !l.trim().is_empty())
            .count()
            > 1
        {
            w.supervisors
        } else {
            w.supervisor
        };
        let names: Vec<String> = f
            .supervisor
            .lines()
            .map(|l| escape(l.trim()))
            .filter(|l| !l.is_empty())
            .collect();
        format!("{label}: {}", names.join(", "))
    };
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
        "thesis" | "thesis-b5" => {
            let phd = template == "thesis-b5";
            // Logo and institution at the top, a red rule, the title low on
            // the page, and the details at the bottom.
            let top_logo = logo(&f, if phd { "1.7cm" } else { "2cm" });
            if top_logo.is_some() || !f.institution.is_empty() {
                let _ = writeln!(
                    body,
                    "#grid(columns: ({}1fr), column-gutter: 0.7cm, align: horizon, {}text(size: 0.9em, tracking: 0.06em, fill: {color})[#upper[{}]])",
                    if top_logo.is_some() { "auto, " } else { "" },
                    top_logo.map(|l| format!("{l}, ")).unwrap_or_default(),
                    m(&f.institution),
                );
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
                    if phd { "2.5em" } else { "2.9em" },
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
            let _ = writeln!(body, "#v(2fr)");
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
            let margin = if phd {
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
            let _ = writeln!(
                body,
                "#block(width: 100%, fill: {color}, inset: (x: 2.5cm, top: 4cm, bottom: 1.6cm))[\n#set text(fill: white)\n{band}]"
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
            let mut foot = String::new();
            put(&mut foot, !f.date.is_empty(), m(&f.date));
            put(
                &mut foot,
                !f.note.is_empty(),
                format!("#v(0.3em)\n#text(size: 0.9em)[{}]", m(&f.note)),
            );
            let logo = logo(&f, "1.8cm").unwrap_or_else(|| "[]".into());
            let _ = writeln!(
                body,
                "#pad(x: 2.5cm, bottom: 2.2cm)[#grid(columns: (1fr, auto), align: bottom, [\n{foot}], {logo})]"
            );
            page("0pt", "none", &body)
        }
        "modern" => {
            // A coloured bar down the left edge; the title large, low left.
            if let Some(l) = logo(&f, "1.8cm") {
                let _ = writeln!(body, "#align(right, {l})");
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
            let _ = writeln!(body, "#v(2fr)");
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
            let block = format!(
                "block(width: 100%, below: 1.6em)[\n#set align(center)\n#set par(justify: false, first-line-indent: 0pt)\n{b}#v(0.6em)\n#line(length: 30%, stroke: 0.5pt + {color})\n]"
            );
            if layout.columns > 1 {
                format!("#place(top, scope: \"parent\", float: true, clearance: 1.6em, {block})\n")
            } else {
                format!("#{block}\n")
            }
        }
        _ => {
            // Classic: everything centred, as a LaTeX title page.
            let _ = writeln!(body, "#set align(center)\n#v(1fr)");
            if let Some(l) = logo(&f, "2.4cm") {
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
            let _ = writeln!(body, "#v(2fr)");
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
        "thesis" => {
            if da {
                "Speciale"
            } else {
                "Master's thesis"
            }
        }
        "thesis-b5" => {
            if da {
                "Ph.d.-afhandling"
            } else {
                "PhD thesis"
            }
        }
        "report" => {
            if da {
                "Rapport"
            } else {
                "Report"
            }
        }
        "article" => "",
        _ => "",
    };
    serde_json::json!({
        "kind": kind,
        "title": if da { "Søvn og hjertesundhed" } else { "Sleep and heart health" },
        "subtitle": if da { "En registerbaseret kohorteundersøgelse" } else { "A register-based cohort study" },
        "authors": "Anna Hansen",
        "institution": if template.starts_with("thesis") {
            if da { "Universitet\nSundhedsvidenskabeligt Fakultet" } else { "University\nFaculty of Health Sciences" }
        } else if da { "Institut for Folkesundhedsvidenskab" } else { "Department of Public Health" },
        "supervisor": "Lars Jensen",
        "date": if da { "1. juni 2027" } else { "1 June 2027" },
        "note": "",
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
            assert!(code.contains("Supervisors: Kim, Lee"), "{id}");
            assert_eq!(
                code.contains("image(\"assets/logo.png\""),
                id != "article",
                "{id}"
            );
            assert_eq!(code.contains("#page("), id != "article", "{id}");
        }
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
    }
}
