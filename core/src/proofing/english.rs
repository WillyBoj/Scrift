//! British and American English: which side a spelling belongs to, and the
//! same word on the other side. The words are in `english_variants.txt` and
//! `english_ize.txt`.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The English a document is written in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum English {
    /// Not chosen: British and American are both right, but not mixed.
    #[default]
    Any,
    British,
    American,
}

impl English {
    /// From the document's setting ("gb", "us", or anything else for both).
    pub fn from_setting(s: &str) -> Self {
        match s {
            "gb" => English::British,
            "us" => English::American,
            _ => English::Any,
        }
    }
}

/// A spelling that tells British from American English.
#[derive(Clone, Debug, PartialEq)]
pub struct Spelling {
    /// `British` or `American`.
    pub side: English,
    /// The same word as the other side writes it, in small letters.
    pub other: String,
    /// Written -ise (British; many British publishers use -ize too).
    pub ise: bool,
}

struct Tables {
    telling: HashMap<String, Spelling>,
    /// -ize words, which are right on both sides → their -ise form.
    ize: HashMap<String, String>,
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut telling = HashMap::new();
        let mut ize = HashMap::new();
        let mut add = |word: &str, side, other: &str, ise| {
            telling.insert(
                word.to_string(),
                Spelling {
                    side,
                    other: other.to_string(),
                    ise,
                },
            );
        };
        for line in lines(include_str!("english_variants.txt")) {
            let (pair, endings) = line.split_once('+').unwrap_or((line, ""));
            let mut parts = pair.split_whitespace();
            let (Some(sign), Some(gb), Some(us)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            for end in std::iter::once("").chain(endings.split_whitespace()) {
                let (gb, us) = (format!("{gb}{end}"), format!("{us}{end}"));
                add(&gb, English::British, &us, false);
                if sign == "=" {
                    add(&us, English::American, &gb, false);
                }
            }
        }
        for stem in lines(include_str!("english_ize.txt")) {
            for end in [
                "e", "ed", "es", "ing", "er", "ers", "able", "ation", "ations", "ational",
            ] {
                let (gb, us) = (format!("{stem}is{end}"), format!("{stem}iz{end}"));
                add(&gb, English::British, &us, true);
                ize.insert(us, gb);
            }
        }
        Tables { telling, ize }
    })
}

/// The lines of a word file, without comments and empty lines.
pub(super) fn lines(file: &'static str) -> impl Iterator<Item = &'static str> {
    file.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

/// Names keep their own spelling: the "World Health Organization" in a
/// British text, the "Centre for Evidence-Based Medicine" in an American.
/// With a capital, these words are right on both sides.
const IN_NAMES: &[&str] = &[
    "centre",
    "center",
    "centres",
    "centers",
    "labour",
    "labor",
    "defence",
    "defense",
    "harbour",
    "harbor",
    "theatre",
    "theater",
    "organisation",
    "honour",
    "honor",
    "programme",
    "paediatric",
    "pediatric",
    "paediatrics",
    "pediatrics",
    "haematology",
    "hematology",
    "gynaecology",
    "gynecology",
    "anaesthesia",
    "anesthesia",
    "anaesthesiology",
    "anesthesiology",
    "leukaemia",
    "leukemia",
    "behaviour",
    "behavior",
    "tumour",
    "tumor",
];

/// The word in small letters, and its ending ('s) apart.
fn base(word: &str) -> (String, &'static str) {
    let w = word.to_lowercase().replace('’', "'");
    match w.strip_suffix("'s") {
        Some(b) => (b.to_string(), "'s"),
        None => (w, ""),
    }
}

/// Which side a word belongs to, if its spelling tells.
pub fn spelling(word: &str) -> Option<Spelling> {
    let (w, end) = base(word);
    if word.starts_with(char::is_uppercase) && IN_NAMES.contains(&w.as_str()) {
        return None;
    }
    let mut s = tables().telling.get(&w)?.clone();
    s.other.push_str(end);
    Some(s)
}

/// The -ise form of an -ize word ("randomized" → "randomised").
pub fn ise_form(word: &str) -> Option<String> {
    let (w, end) = base(word);
    tables().ize.get(&w).map(|s| format!("{s}{end}"))
}

/// The word as the chosen English writes it, when it is written the other
/// way: "tumor" in a British document → "tumour".
pub fn wrong_side(word: &str, chosen: English) -> Option<String> {
    if chosen == English::Any {
        return None;
    }
    let s = spelling(word)?;
    (s.side != chosen).then(|| crate::grammar::case_like(word, &s.other))
}

/// The same word on the other side of the Atlantic, whichever side this is.
/// A dictionary for one side then also knows the other's words.
pub fn counterpart(word: &str) -> Option<String> {
    let (w, end) = base(word);
    let t = tables();
    let other = t
        .telling
        .get(&w)
        .map(|s| &s.other)
        .or_else(|| t.ize.get(&w))?;
    Some(crate::grammar::case_like(word, &format!("{other}{end}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides() {
        let side = |w: &str| spelling(w).map(|s| s.side);
        assert_eq!(side("tumour"), Some(English::British));
        assert_eq!(side("Tumor"), None);
        assert_eq!(side("tumors"), Some(English::American));
        assert_eq!(side("randomised"), Some(English::British));
        // -ize is right on both sides.
        assert_eq!(side("randomized"), None);
        assert_eq!(side("analyzed"), Some(English::American));
        // The plural of "analysis" is the same everywhere.
        assert_eq!(side("analyses"), None);
        // A computer program in Britain, a parking meter.
        assert_eq!(side("program"), None);
        assert_eq!(side("meter"), None);
        for same in [
            "advise",
            "exercise",
            "comprised",
            "promise",
            "precise",
            "revised",
        ] {
            assert_eq!(side(same), None, "{same}");
        }
    }

    #[test]
    fn the_chosen_english() {
        let gb = |w| wrong_side(w, English::British);
        let us = |w| wrong_side(w, English::American);
        assert_eq!(gb("tumor").as_deref(), Some("tumour"));
        assert_eq!(gb("tumor's").as_deref(), Some("tumour's"));
        assert_eq!(gb("randomized"), None);
        assert_eq!(us("Randomised").as_deref(), Some("Randomized"));
        assert_eq!(us("haemoglobin").as_deref(), Some("hemoglobin"));
        assert_eq!(us("randomized"), None);
        assert_eq!(wrong_side("tumor", English::Any), None);
        // Names.
        assert_eq!(gb("Center"), None);
        assert_eq!(us("Organisation"), None);
        assert_eq!(gb("center").as_deref(), Some("centre"));
    }

    #[test]
    fn a_dictionary_for_one_side_knows_the_other() {
        assert_eq!(counterpart("tumour").as_deref(), Some("tumor"));
        assert_eq!(counterpart("Randomized").as_deref(), Some("Randomised"));
        assert_eq!(counterpart("cohort"), None);
    }
}
