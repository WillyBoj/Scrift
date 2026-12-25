//! Who made the citation styles and the code colouring that are built into
//! Typst and Hayagriva. They have licences of their own that ask for credit,
//! and no licence file that the build could collect
//! (`app/scripts/licences.mjs` does that for everything else).

use hayagriva::archive::{ArchivedStyle, locales};
use hayagriva::citationberg::StyleAttribution;
use serde::Serialize;

#[derive(Serialize)]
pub struct Credits {
    /// Citation styles: Creative Commons BY-SA 3.0.
    pub styles: Vec<Credit>,
    /// The words of the citation styles in other languages: the same licence.
    pub locales: Vec<Credit>,
    /// Code colouring, each with its licence text.
    pub syntaxes: Vec<Syntax>,
}

#[derive(Serialize)]
pub struct Credit {
    pub name: String,
    /// Authors and contributors; empty when the file names nobody.
    pub people: Vec<String>,
}

#[derive(Serialize)]
pub struct Syntax {
    pub name: String,
    pub text: String,
}

fn names<'a>(people: impl IntoIterator<Item = &'a StyleAttribution>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in people {
        let name = p.name.trim();
        if !name.is_empty() && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}

pub fn all() -> Credits {
    let mut styles: Vec<Credit> = ArchivedStyle::all()
        .iter()
        .map(|s| {
            let style = s.get();
            let info = style.info();
            Credit {
                name: info.title.value.trim().to_string(),
                people: names(info.authors.iter().chain(&info.contributors)),
            }
        })
        .collect();
    styles.sort_by_key(|c| c.name.to_lowercase());
    let mut locales: Vec<Credit> = locales()
        .iter()
        .map(|l| Credit {
            name: l.lang.as_ref().map(|c| c.0.clone()).unwrap_or_default(),
            people: names(l.info.iter().flat_map(|i| &i.translators)),
        })
        .collect();
    locales.sort_by(|a, b| a.name.cmp(&b.name));
    let listing = two_face::acknowledgement::listing();
    let syntaxes = listing
        .for_syntaxes()
        .iter()
        .map(|l| Syntax {
            // "syntaxes/02_Extra/TypeScript/LICENSE" -> "TypeScript"
            name: l
                .rel_path
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            text: l.text.trim().to_string(),
        })
        .collect();
    Credits {
        styles,
        locales,
        syntaxes,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn styles_and_syntaxes_are_credited() {
        let c = super::all();
        assert!(!c.styles.is_empty());
        for s in &c.styles {
            assert!(!s.people.is_empty(), "nobody is named for {}", s.name);
        }
        assert!(c.locales.iter().any(|l| l.name == "da-DK"));
        assert!(!c.syntaxes.is_empty());
        for s in &c.syntaxes {
            assert!(!s.name.is_empty() && !s.text.is_empty(), "{}", s.name);
        }
    }
}
