//! Citations and the works they cite: `.bib` files, reference lists typed
//! by hand, and the citation style.

use std::collections::HashSet;

use serde_json::json;

use super::text::Cur;
use super::words::rest;
use super::{Importer, Marks, Out, look};
use crate::refs::{self, Reference};

/// The place just after each use of a command, with what follows near it.
fn uses(text: &str, cmd: &str) -> Vec<Cur> {
    text.match_indices(cmd)
        .map(|(i, m)| &text[i + m.len()..])
        .filter(|r| !r.starts_with(|c: char| c.is_ascii_alphabetic()))
        .map(|r| Cur::new(&r.chars().take(3000).collect::<String>()))
        .collect()
}

impl Importer<'_, '_> {
    pub(super) fn cite(&mut self, name: &str, cur: &mut Cur, out: &mut Out, marks: &Marks) {
        let low = name.trim_end_matches('*').to_lowercase();
        // One option is what comes after ("p. 3"); of two, the first comes
        // before ("see").
        let (before, after) = match (cur.opt(), cur.opt()) {
            (Some(a), Some(b)) => (a, b),
            (Some(a), None) => (String::new(), a),
            _ => (String::new(), String::new()),
        };
        let keys: Vec<String> = cur
            .arg()
            .split(',')
            .map(|k| k.split_whitespace().collect::<String>())
            .filter(|k| !k.is_empty())
            .collect();
        if keys.is_empty() {
            return;
        }
        let form = if low.contains("citeauthor") {
            "author"
        } else if low.contains("year") {
            "year"
        } else if low.contains("citet")
            || matches!(
                low.as_str(),
                "textcite" | "textcites" | "citealt" | "citea" | "onlinecite" | "citeasnoun"
            )
        {
            "prose"
        } else {
            "normal"
        };
        let before = self.plain(&before);
        if !before.is_empty() {
            out.text(&format!("{before} "), marks);
        }
        let mut found = vec![];
        for k in keys {
            match self.keys.get(&k) {
                Some(key) => found.push(key.clone()),
                None => {
                    found.push(refs::clean_key(&k));
                    self.report.unknown_keys.insert(k);
                }
            }
        }
        let after = self.plain(&after);
        self.report.citations += 1;
        out.inline.push(json!({"type": "citation", "attrs": {
            "keys": found, "supplement": after, "form": form}}));
    }

    /// "Smith et al. 2020" for a key, where a citation cannot be put.
    pub(super) fn cited_as(&self, key: &str) -> String {
        let Some(r) = self.references.iter().find(|r| r.key == key) else {
            return key.to_string();
        };
        let last = |a: &String| a.split(',').next().unwrap_or(a).trim().to_string();
        let who = match r.authors.as_slice() {
            [] => r.title.clone(),
            [a] => last(a),
            [a, b] => format!("{} and {}", last(a), last(b)),
            [a, ..] => format!("{} et al.", last(a)),
        };
        format!("{who} {}", r.year).trim().to_string()
    }

    /// Reads the project's reference files before the text, so citations
    /// know them.
    pub(super) fn load_references(&mut self, text: &str) {
        let mut files: Vec<String> = vec![];
        for cmd in ["\\bibliography", "\\addbibresource", "\\addglobalbib"] {
            for mut cur in uses(text, cmd) {
                cur.opt();
                if let Some(g) = cur.group() {
                    files.extend(g.split(',').map(|f| f.trim().to_string()));
                }
            }
        }
        files.retain(|f| !f.is_empty());
        let mut found = false;
        for f in &files {
            let Some(t) = self.project.read_text(f, "bib") else {
                self.report.bad_bib.push(format!("{f} was not found"));
                continue;
            };
            found = true;
            let list = match refs::from_bibtex(&t) {
                Ok(list) => list,
                Err(_) => {
                    let (list, failed) = one_by_one(&t);
                    if failed > 0 {
                        self.report
                            .bad_bib
                            .push(format!("{failed} in {f} came in with title and year only"));
                    }
                    list
                }
            };
            for r in list {
                self.add_reference(r);
            }
        }
        // A list typed by hand, or made by BibTeX (arXiv's sources hold only
        // that).
        let typed = text.find("\\begin{thebibliography}").map(|i| {
            let t = &text[i..];
            t[..t.find("\\end{thebibliography}").unwrap_or(t.len())].to_string()
        });
        let typed = typed.or_else(|| {
            if found {
                return None;
            }
            let main = self.project.main.rsplit('/').next().unwrap_or("");
            let main = main.strip_suffix(".tex").unwrap_or(main);
            std::iter::once(main)
                .chain(files.iter().map(String::as_str))
                .find_map(|f| self.project.read_text(f, "bbl"))
                .filter(|t| t.contains("\\bibitem"))
        });
        if let Some(t) = typed {
            if !found {
                self.report.bad_bib.clear();
            }
            self.typed_references(&t);
        }
    }

    fn add_reference(&mut self, mut r: Reference) {
        let original = r.key.clone();
        if self.keys.contains_key(&original) {
            return;
        }
        let taken: HashSet<String> = self.keys.values().cloned().collect();
        r.key = refs::clean_key(&r.key);
        if r.key.is_empty() || taken.contains(&r.key) {
            r.key = refs::make_key(&r, &taken);
        }
        self.keys.insert(original, r.key.clone());
        self.references.push(r);
    }

    /// `\bibitem{key} Authors. \newblock Title. \newblock Journal, year.`
    fn typed_references(&mut self, text: &str) {
        for item in text.split("\\bibitem").skip(1) {
            let mut cur = Cur::new(item);
            cur.opt();
            let key: String = cur.arg().split_whitespace().collect();
            let parts: Vec<String> = rest(&mut cur)
                .split("\\newblock")
                .map(|b| self.plain(b))
                .filter(|b| !b.is_empty())
                .collect();
            if key.is_empty() || parts.is_empty() {
                continue;
            }
            let all = parts.join(" ");
            // The year is the last number that can be one.
            let year = all
                .split(|c: char| !c.is_ascii_digit())
                .rfind(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")))
                .unwrap_or("")
                .to_string();
            // Only with BibTeX's own parts is it clear who the authors are.
            let mut container = String::new();
            let (authors, title) = if parts.len() > 1 {
                (split_names(&parts[0]), parts[1..].join(" "))
            } else if let Some((names, (title, after))) = all
                .split_once('“')
                .and_then(|(n, r)| Some((n, r.split_once('”')?)))
            {
                // `G. Eason and B. Noble, "On certain integrals," Phil. Trans.`
                let after = after.trim().trim_end_matches(['.', ' ']);
                let after = after.strip_suffix(&year).unwrap_or(after);
                container = after.trim_matches([' ', ',', '.']).to_string();
                (split_names(names), title.trim_end_matches(',').to_string())
            } else {
                (vec![], all)
            };
            // The list writes the year itself.
            let title = title.trim_end_matches('.');
            let title = title
                .strip_suffix(&format!(", {year}"))
                .or_else(|| title.strip_suffix(&format!(" ({year})")))
                .unwrap_or(title);
            self.report.typed_references += 1;
            self.add_reference(Reference {
                key,
                kind: if container.is_empty() {
                    "misc"
                } else {
                    "article"
                }
                .into(),
                title: title.to_string(),
                authors,
                year,
                container,
                ..Default::default()
            });
        }
    }
}

/// "G. Eason, B. Noble and I. Sneddon," as names, last name first.
fn split_names(names: &str) -> Vec<String> {
    names
        .replace(", and ", ", ")
        .replace(" and ", ", ")
        .split(", ")
        .map(|a| refs::last_first(a.trim().trim_end_matches(',')))
        .filter(|a| !a.is_empty())
        .collect()
}

/// Reads a `.bib` file entry by entry, so that one bad entry does not cost
/// the others. Also returns how many could not be read; of those, the title
/// and year are kept, so that citations have a target.
fn one_by_one(text: &str) -> (Vec<Reference>, usize) {
    let parts = refs::split_bibtex(text);
    // The file's abbreviations (@string) go in front of each.
    let strings: String = parts
        .iter()
        .filter(|(k, raw)| k.is_empty() && raw.to_lowercase().starts_with("@string"))
        .map(|(_, raw)| format!("{raw}\n"))
        .collect();
    let mut failed = 0;
    let list = parts
        .iter()
        .filter(|(k, _)| !k.is_empty())
        .map(|(key, raw)| {
            refs::from_bibtex(&format!("{strings}{raw}"))
                .or_else(|_| refs::from_bibtex(raw))
                .ok()
                .and_then(|l| l.into_iter().next())
                .unwrap_or_else(|| {
                    failed += 1;
                    Reference {
                        key: key.clone(),
                        kind: "misc".into(),
                        title: bib_field(raw, "title").unwrap_or_else(|| key.clone()),
                        year: bib_field(raw, "year").unwrap_or_default(),
                        ..Default::default()
                    }
                })
        })
        .collect();
    (list, failed)
}

/// One field of a BibTeX entry that could not be read as a whole.
fn bib_field(raw: &str, name: &str) -> Option<String> {
    let value = raw.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        let k = k.rsplit([',', ' ', '\t']).find(|k| !k.is_empty())?;
        k.eq_ignore_ascii_case(name).then_some(v.trim())
    })?;
    let value = value.trim_end_matches(',').replace(['{', '}', '"'], "");
    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
    (!value.is_empty()).then_some(value)
}

/// Scrift's citation style closest to the one the document asks for.
pub fn citation_style(text: &str, class: &str) -> Option<String> {
    let mut style = uses(text, "\\bibliographystyle")
        .iter_mut()
        .find_map(Cur::group)
        .unwrap_or_default()
        .to_lowercase();
    let mut numbers = false;
    for mut cur in uses(text, "\\usepackage") {
        let opts = look::options(&cur.opt().unwrap_or_default());
        match cur.group().as_deref().map(str::trim) {
            Some("natbib") => {
                numbers |= opts
                    .iter()
                    .any(|(k, _)| matches!(k.as_str(), "numbers" | "super"));
            }
            Some("biblatex") => {
                style = opts
                    .iter()
                    .find(|(k, _)| k == "style")
                    .map(|(_, v)| v.to_lowercase())
                    .unwrap_or_else(|| "numeric".into());
            }
            _ => {}
        }
    }
    let has = |w: &[&str]| w.iter().any(|w| style.contains(w));
    let found = if has(&["ieee"]) {
        "ieee"
    } else if has(&["elsarticle-harv"]) {
        "elsevier-harvard"
    } else if has(&["nature"]) {
        "nature"
    } else if style == "ama" || has(&["jama"]) {
        "american-medical-association"
    } else if has(&["chicago"]) {
        "chicago-author-date"
    } else if has(&["agsm", "harvard", "dcu"]) {
        "harvard-cite-them-right"
    } else if numbers {
        "elsevier-vancouver"
    } else if has(&[
        "apa",
        "plainnat",
        "abbrvnat",
        "unsrtnat",
        "authoryear",
        "icml",
        "iclr",
        "acl",
        "aaai",
        "mnras",
    ]) {
        "apa"
    } else if has(&[
        "plain",
        "unsrt",
        "abbrv",
        "vancouver",
        "numeric",
        "elsarticle",
        "splncs",
        "acm",
        "siam",
        "aps",
        "bmc",
    ]) {
        "elsevier-vancouver"
    } else if class.starts_with("IEEE") || class == "ieeeconf" {
        "ieee"
    } else {
        return None;
    };
    Some(found.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bad_entry_does_not_cost_the_others() {
        let bib = "@string{jx = {Journal X}}\n@article{good, title={Good}, author={A, B}, year={2020}, journal=jx}\n@article{bad, title = {Still {Here}},\n year = {2019},\n month = , pages = }\n";
        let (list, failed) = one_by_one(bib);
        assert_eq!((list.len(), failed), (2, 1));
        assert_eq!(list[0].container, "Journal X");
        assert_eq!(list[1].title, "Still Here");
        assert_eq!(list[1].year, "2019");
    }

    #[test]
    fn styles() {
        let s = |t: &str, c: &str| citation_style(t, c);
        assert_eq!(
            s("\\bibliographystyle{IEEEtran}", "article").as_deref(),
            Some("ieee")
        );
        assert_eq!(
            s(
                "\\usepackage[numbers]{natbib}\\bibliographystyle{plainnat}",
                "article"
            )
            .as_deref(),
            Some("elsevier-vancouver")
        );
        assert_eq!(
            s("\\usepackage[style=apa]{biblatex}", "article").as_deref(),
            Some("apa")
        );
        assert_eq!(s("", "article"), None);
    }
}
