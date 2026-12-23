//! Medical and statistical words that a computer's dictionary often lacks,
//! so they are not marked as misspelled. The words are in `terms_*.txt`.

use std::collections::HashSet;
use std::sync::OnceLock;

use super::english::{counterpart, lines};

struct Terms {
    en: HashSet<String>,
    da: HashSet<String>,
}

fn terms() -> &'static Terms {
    static TERMS: OnceLock<Terms> = OnceLock::new();
    TERMS.get_or_init(|| {
        let shared = include_str!("terms_shared.txt");
        let read = |own| {
            lines(shared)
                .chain(lines(own))
                .flat_map(str::split_whitespace)
                .flat_map(forms)
                .collect()
        };
        Terms {
            en: read(include_str!("terms_en.txt")),
            da: read(include_str!("terms_da.txt")),
        }
    })
}

/// "biomarker+s" → biomarker, biomarkers; "kohorte:r" → kohorte, kohorten,
/// kohorter, kohorterne. The groups are explained in `terms_da.txt`.
fn forms(entry: &str) -> Vec<String> {
    let (stem, endings): (&str, Vec<&str>) = if let Some((stem, group)) = entry.split_once(':') {
        let endings: &[&str] = match group {
            "er" => &["en", "er", "erne"],
            "r" => &["n", "r", "rne"],
            "et" => &["et", "er", "erne"],
            "n" => &["et", "ene"],
            "e" => &["en", "e", "ene"],
            "a" => &["t", "e"],
            "v" => &["r", "s", "t", "de"],
            _ => &[],
        };
        (stem, endings.to_vec())
    } else {
        let mut parts = entry.split('+');
        (parts.next().unwrap_or(""), parts.collect())
    };
    std::iter::once(stem.to_string())
        .chain(endings.iter().map(|e| format!("{stem}{e}")))
        .collect()
}

/// Whether Scrift's own list has the word, in a text in `language`.
pub fn known(language: &str, word: &str) -> bool {
    let word = word.replace('’', "'");
    if language == "da" {
        let own = |w: &str| has(&terms().da, w);
        own(&word) || word.strip_suffix('s').is_some_and(own)
    } else {
        let base = word.strip_suffix("'s").unwrap_or(&word);
        // Every word that has a British and an American spelling is a word.
        has(&terms().en, base) || counterpart(base).is_some()
    }
}

/// As written, or in small letters at the start of a sentence. A name in
/// the list is only right with its capital.
fn has(set: &HashSet<String>, word: &str) -> bool {
    set.contains(word) || set.contains(&word.to_lowercase())
}

/// Words in the list that a misspelled word may have been meant as, nearest
/// first.
pub fn suggest(language: &str, word: &str) -> Vec<String> {
    let lower = word.to_lowercase();
    let len = lower.chars().count();
    if len < 6 {
        return Vec::new();
    }
    let most = if len < 9 { 1 } else { 2 };
    let set = if language == "da" {
        &terms().da
    } else {
        &terms().en
    };
    let mut near: Vec<(usize, &String)> = set
        .iter()
        .filter(|t| t.chars().count().abs_diff(len) <= most)
        .map(|t| (distance(&lower, &t.to_lowercase()), t))
        .filter(|(d, _)| *d <= most)
        .collect();
    near.sort();
    near.into_iter()
        .take(3)
        .map(|(_, t)| crate::grammar::case_like(word, t))
        .collect()
}

/// Letters added, left out, changed, or swapped with their neighbour.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let mut d = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]));
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_their_forms() {
        for w in [
            "comorbidity",
            "Comorbidities",
            "biomarkers",
            "Kaplan",
            "haemodialysis",
            "hemodialysis",
            "metformin",
            "cohort's",
        ] {
            assert!(known("en", w), "{w}");
        }
        for w in [
            "komorbiditet",
            "Komorbiditeten",
            "komorbiditeternes",
            "kohorten",
            "justerede",
            "hjerteinsufficiens",
            "metformin",
            "Meier",
        ] {
            assert!(known("da", w), "{w}");
        }
        assert!(!known("en", "kaplan"));
        assert!(!known("en", "comorbidty"));
        assert!(!known("en", "komorbiditet"));
    }

    #[test]
    fn suggests_the_nearest() {
        assert_eq!(suggest("en", "comorbidty")[0], "comorbidity");
        assert_eq!(suggest("en", "Heterogenity")[0], "Heterogeneity");
        assert_eq!(suggest("da", "komorbidtet")[0], "komorbiditet");
        assert!(suggest("en", "teh").is_empty());
    }

    #[test]
    fn no_leftover_marks_in_the_lists() {
        for t in terms().en.iter().chain(&terms().da) {
            assert!(t.chars().all(char::is_alphabetic), "{t}");
        }
    }
}
