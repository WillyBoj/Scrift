//! Reads a BibTeX/BibLaTeX file (as exported by Zotero with Better BibTeX)
//! into a list of references for the Insert Citation dialog.

use serde::Serialize;

/// One reference, summarised for searching and for citation chips.
#[derive(Debug, Clone, Serialize)]
pub struct BibEntry {
    pub key: String,
    /// "Smith", "Smith & Jones" or "Smith et al."
    pub authors: String,
    pub year: Option<i32>,
    pub title: String,
    /// Journal or book the work appeared in, if any.
    pub container: String,
}

/// Parses BibTeX/BibLaTeX text. Returns a readable error if the file is
/// not valid; individual odd entries are skipped rather than failing.
pub fn parse(text: &str) -> Result<Vec<BibEntry>, String> {
    let library = hayagriva::io::from_biblatex_str(text).map_err(|errors| {
        let first = errors.first().map(|e| format!("{e:?}")).unwrap_or_default();
        format!(
            "The reference file could not be read ({} problem(s)); first: {first}",
            errors.len()
        )
    })?;
    let mut out: Vec<BibEntry> = library
        .iter()
        .map(|entry| {
            let names: Vec<String> = entry
                .authors()
                .or_else(|| entry.editors())
                .unwrap_or(&[])
                .iter()
                .map(|p| p.name.clone())
                .collect();
            let authors = match names.len() {
                0 => String::new(),
                1 => names[0].clone(),
                2 => format!("{} & {}", names[0], names[1]),
                _ => format!("{} et al.", names[0]),
            };
            let container = entry
                .parents()
                .first()
                .and_then(|p| p.title())
                .map(|t| t.to_string())
                .unwrap_or_default();
            BibEntry {
                key: entry.key().to_string(),
                authors,
                year: entry.date_any().map(|d| d.year),
                title: entry.title().map(|t| t.to_string()).unwrap_or_default(),
                container,
            }
        })
        .collect();
    out.sort_by(|a, b| {
        a.authors
            .to_lowercase()
            .cmp(&b.authors.to_lowercase())
            .then(a.year.cmp(&b.year))
    });
    Ok(out)
}

/// The style used until the user picks one.
pub const DEFAULT_STYLE: &str = "elsevier-vancouver";

/// Citation styles offered in the app: (Typst/CSL name, label). Any
/// journal's style can be added as a `.csl` file.
pub const STYLES: &[(&str, &str)] = &[
    // Typst's own "vancouver" style leaves out author names, so the
    // Elsevier variant is the default numbered style.
    ("elsevier-vancouver", "Vancouver [1]"),
    ("american-medical-association", "AMA (superscript)"),
    ("nature", "Nature"),
    ("ieee", "IEEE"),
    ("apa", "APA (author–year)"),
    ("harvard-cite-them-right", "Harvard (author–year)"),
    ("chicago-author-date", "Chicago author–date"),
    ("elsevier-harvard", "Elsevier Harvard"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zotero_style_bibtex() {
        let bib = r#"
@article{smithIncidence2020,
  title = {Incidence of {Type} 2 Diabetes in {Denmark}},
  author = {Smith, Anna and Jensen, Lars and Nielsen, Mette},
  year = {2020},
  journal = {Clinical Epidemiology},
  volume = {12},
  pages = {1--10}
}
@book{rothman2008,
  title = {Modern Epidemiology},
  author = {Rothman, Kenneth J. and Greenland, Sander},
  year = {2008},
  publisher = {Lippincott}
}"#;
        let entries = parse(bib).unwrap();
        assert_eq!(entries.len(), 2);
        let smith = entries
            .iter()
            .find(|e| e.key == "smithIncidence2020")
            .unwrap();
        assert_eq!(smith.authors, "Smith et al.");
        assert_eq!(smith.year, Some(2020));
        assert_eq!(smith.container, "Clinical Epidemiology");
        assert!(smith.title.contains("Denmark"));
        assert_eq!(
            entries
                .iter()
                .find(|e| e.key == "rothman2008")
                .unwrap()
                .authors,
            "Rothman & Greenland"
        );
        assert!(parse("@article{broken, title = {x").is_err());
    }
}
