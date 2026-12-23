//! What the user is told after the import.

use std::collections::{BTreeMap, BTreeSet};

use super::Importer;
use super::look::Found;
use super::words::tex_name;
use crate::layout::Layout;

/// Counted while reading.
#[derive(Default)]
pub struct Report {
    pub headings: usize,
    pub starred: usize,
    pub equations: usize,
    pub bad_equations: usize,
    pub grouped_equations: bool,
    pub math_commands: BTreeSet<String>,
    pub commands: BTreeMap<String, usize>,
    pub environments: BTreeSet<String>,
    pub code: BTreeMap<&'static str, usize>,
    pub pictures: usize,
    pub bad_pictures: Vec<String>,
    pub trimmed: usize,
    pub figures: usize,
    pub text_figures: usize,
    pub tables: usize,
    pub citations: usize,
    pub plain_citations: usize,
    pub unknown_keys: BTreeSet<String>,
    pub bad_bib: Vec<String>,
    pub typed_references: usize,
    pub missing_labels: BTreeSet<String>,
    pub appendix: bool,
    pub parts: bool,
}

/// "a, b and c", at most `max` of them.
fn list<S: AsRef<str>>(items: impl IntoIterator<Item = S>, max: usize) -> String {
    let mut all: Vec<String> = items.into_iter().map(|s| s.as_ref().to_string()).collect();
    if all.len() > max {
        let more = all.len() - max;
        all.truncate(max);
        all.push(format!("{more} more"));
    }
    match all.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
}

/// "1 table", "2 tables".
fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl Importer<'_, '_> {
    pub(super) fn notes(&self, found: &Found, layout: &Layout, fragment: bool) -> Vec<String> {
        let r = &self.report;
        let mut out = vec![];
        if fragment {
            out.push(
                "This file is only a part of a LaTeX document (it has no \\begin{document}), so the template's look could not be read. To bring in the whole document, open its main file or a zip of the project."
                    .into(),
            );
        }
        if !self.project.others.is_empty() {
            out.push(format!(
                "The project holds more than one document. {} was opened; not {}.",
                self.project.main,
                list(&self.project.others, 4)
            ));
        }

        // What needs the user first.
        if r.bad_equations > 0 {
            out.push(format!(
                "{} could not be converted and {} marked in red: click to correct {}.",
                count(r.bad_equations, "equation"),
                if r.bad_equations == 1 { "is" } else { "are" },
                if r.bad_equations == 1 { "it" } else { "them" },
            ));
        }
        if !r.math_commands.is_empty() {
            out.push(format!(
                "Commands in equations that Scrift doesn't know were kept as text: {}.",
                list(r.math_commands.iter().map(|c| tex_name(c)), 8)
            ));
        }
        if !r.code.is_empty() {
            let kinds = r.code.iter().map(|(k, n)| count(*n, k));
            let n: usize = r.code.values().sum();
            out.push(format!(
                "{} made in LaTeX code can't be converted. The code is kept at its place in a dashed box, which is not printed.{}",
                list(kinds, 4),
                if r.code.contains_key("drawing") {
                    if n == 1 {
                        " Put a picture of the drawing in its place."
                    } else {
                        " Put pictures of the drawings in their place."
                    }
                } else {
                    ""
                }
            ));
        }
        if !r.bad_pictures.is_empty() {
            out.push(format!(
                "{} could not be shown and got a stand-in: {}.",
                count(r.bad_pictures.len(), "picture"),
                list(&r.bad_pictures, 5)
            ));
        }
        if r.trimmed > 0 {
            out.push(format!(
                "{} cropped in the LaTeX (trim) and shown whole here. You can crop in Scrift.",
                if r.trimmed == 1 {
                    "1 picture is".into()
                } else {
                    format!("{} pictures are", r.trimmed)
                }
            ));
        }
        // Several endings are tried for each picture; one name is enough.
        let outside: BTreeSet<String> = self
            .project
            .outside
            .borrow()
            .iter()
            .map(|f| {
                let end = f.rfind('.').filter(|i| !f[*i..].contains('/'));
                f[..end.unwrap_or(f.len())].to_string()
            })
            .collect();
        let missing = self.project.missing.borrow();
        let missing: Vec<&String> = missing.iter().filter(|m| !outside.contains(*m)).collect();
        if !missing.is_empty() {
            out.push(format!(
                "Parts of the text that were not in the project: {}.",
                list(missing.iter(), 5)
            ));
        }
        if !outside.is_empty() {
            out.push(format!(
                "Files outside the project's folder are not read: {}.",
                list(outside.iter(), 5)
            ));
        }

        // References.
        for b in &r.bad_bib {
            out.push(format!("Reference file: {b}."));
        }
        if !self.references.is_empty() {
            out.push(format!(
                "{} came across to the reference library, and {} in the text.",
                count(self.references.len(), "reference"),
                count(r.citations, "citation")
            ));
        }
        if r.typed_references > 0 {
            out.push(
                "The reference list was typed by hand, so authors and titles were guessed. Check them in the reference library."
                    .into(),
            );
        }
        if !r.unknown_keys.is_empty() {
            out.push(format!(
                "Cited, but not in any reference file: {}.",
                list(&r.unknown_keys, 6)
            ));
        }
        if r.plain_citations > 0 {
            out.push(
                "Citations in footnotes, table notes and small captions are plain text, because Scrift has no citations there."
                    .into(),
            );
        }
        if !r.missing_labels.is_empty() {
            out.push(format!(
                "Cross-references to labels that don't exist: {}.",
                list(&r.missing_labels, 6)
            ));
        }

        // Text.
        if !r.commands.is_empty() {
            let mut c: Vec<_> = r.commands.iter().collect();
            c.sort_by_key(|(name, n)| (std::cmp::Reverse(**n), (*name).clone()));
            out.push(format!(
                "Commands Scrift doesn't know were left out, and their text kept: {}.",
                list(c.iter().map(|(name, _)| tex_name(name)), 8)
            ));
        }
        if !r.environments.is_empty() {
            out.push(format!(
                "These became ordinary text: {}.",
                list(&r.environments, 6)
            ));
        }
        if r.text_figures > 0 {
            out.push(format!(
                "{} with text or program code instead of a picture became ordinary text without a number.",
                count(r.text_figures, "figure")
            ));
        }
        if r.grouped_equations {
            out.push(
                "Equations of several lines have one number together, not one for each line."
                    .into(),
            );
        }
        if r.starred > 0 && r.starred < r.headings {
            out.push(format!(
                "{} without a number in the LaTeX now {} one, because Scrift numbers all headings of a level.",
                count(r.starred, "heading"),
                if r.starred == 1 { "has" } else { "have" }
            ));
        }
        if r.appendix {
            out.push("The appendices inside a chapter go on in the chapter's numbering instead of A, B, C.".into());
        }
        if r.parts {
            out.push("Parts became top-level headings.".into());
        }

        // The look.
        if !fragment {
            out.push(look_note(found, layout));
            if found.unknown_class {
                out.push(format!(
                    "The template's own file ({}.cls) is not in the project and Scrift doesn't know it, so part of the look is missing. Put the file beside the .tex file, or in the zip, and import again.",
                    found.class
                ));
            }
        }
        if let Some((x, y)) = found.margins {
            out.push(format!(
                "The template's margins are {} cm at the sides and {} cm at the top. Scrift has three sizes, and the closest was chosen.",
                cm(x),
                cm(y)
            ));
        }
        if let Some((wanted, used)) = &found.font_missing {
            out.push(format!(
                "The template's font, {wanted}, is not on this computer. {used} is used instead."
            ));
        }
        if let Some(l) = &found.other_language {
            out.push(format!(
                "The document's language ({l}) is not one Scrift has, so spelling and automatic words are in English."
            ));
        }
        out
    }
}

fn cm(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches(".0").to_string()
}

fn look_note(found: &Found, layout: &Layout) -> String {
    let mut parts = vec![format!("{} {} pt", layout.body_font, layout.font_size)];
    parts.push(match layout.columns {
        1 => "one column".into(),
        n => format!("{n} columns"),
    });
    parts.push(if layout.paper == "us-letter" {
        "US Letter paper".into()
    } else {
        "A4 paper".into()
    });
    parts.push("headings, numbering and spacing".into());
    let from = if found.class.is_empty() {
        "The look".to_string()
    } else {
        format!("The look of the template ({})", found.class)
    };
    format!(
        "{from} was set in Layout: {}. Logos and special title designs don't come across.",
        list(parts, 9)
    )
}
