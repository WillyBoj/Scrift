//! Abbreviations: finds where the text explains them ("hazard ratio (HR)"),
//! builds the list of abbreviations, and points out one that is used before
//! it is explained, or never is.
//!
//! What counts as an abbreviation: a short word that is mostly capitals and
//! digits (HR, eGFR, HbA1c, ICD-10). A few that nobody explains (DNA, USA)
//! are left alone, and so is what the user chose to ignore. The user's own
//! explanations, typed in the Abbreviations dialog, go before those found.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::language;

/// References → Abbreviations: kept with the layout, so it follows the
/// document and is shared when editing together.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Underline abbreviations that are not explained before they are used.
    pub check: bool,
    /// Explanations the user typed.
    pub entries: Vec<Entry>,
    /// Never listed and never pointed out in this document.
    pub ignored: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            check: true,
            entries: vec![],
            ignored: vec![],
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub short: String,
    pub long: String,
}

impl Settings {
    /// Trimmed, without empty entries, and of a sensible length.
    pub fn sanitized(&self) -> Settings {
        let line = |s: &str, max: usize| -> String {
            s.chars()
                .map(|c| if c.is_control() { ' ' } else { c })
                .take(max)
                .collect::<String>()
                .trim()
                .to_string()
        };
        Settings {
            check: self.check,
            entries: self
                .entries
                .iter()
                .map(|e| Entry {
                    short: line(&e.short, 40),
                    long: line(&e.long, 300),
                })
                .filter(|e| !e.short.is_empty() && !e.long.is_empty())
                .take(1000)
                .collect(),
            ignored: self
                .ignored
                .iter()
                .map(|w| line(w, 40))
                .filter(|w| !w.is_empty())
                .take(1000)
                .collect(),
        }
    }
}

/// A piece of the document's text, in order.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Paragraph {
    /// Citations, equations and the like as U+FFFC.
    pub text: String,
    /// `en` or `da`.
    pub lang: String,
    /// Running text. Headings, captions and tables are not: an abbreviation
    /// may stand there without being explained first.
    pub prose: bool,
}

/// An abbreviation in the document.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Found {
    pub short: String,
    /// Empty when Scrift could not tell what it stands for.
    pub long: String,
    /// The explanation is the user's own, not found in the text.
    pub own: bool,
    pub uses: usize,
    /// It is explained somewhere in the text.
    pub explained: bool,
}

/// A use of an abbreviation before it is explained.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Issue {
    /// Index of the paragraph.
    pub paragraph: usize,
    /// In UTF-16 code units, as JavaScript counts.
    pub from: usize,
    pub to: usize,
    pub short: String,
    /// What it stands for, if the text explains it further on.
    pub long: String,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// In alphabetical order.
    pub found: Vec<Found>,
    pub issues: Vec<Issue>,
}

/// Not worth explaining, or not abbreviations at all.
const KNOWN: &[&str] = &[
    "USA", "US", "UK", "EU", "UN", "DNA", "RNA", "PDF", "OK", "TV", "PC", "AM", "PM", "PhD", "MSc",
    "BSc", "MD", "DMSc", "SAS", "SPSS", "STATA", "LaTeX", "TeX", "BibTeX", "ID", "IDs", "DOI",
    "ISBN", "URL", "A/S", "ApS",
];

#[derive(Default)]
struct Seen {
    short: String,
    uses: usize,
    /// First use in running text: paragraph, character range.
    first: Option<(usize, usize, usize)>,
    /// Where it is explained: paragraph, character, long form, language.
    explained: Vec<(usize, usize, String, String)>,
}

/// Looks through the document's paragraphs. `lang`: the language the list
/// is wanted in; an explanation in that language is preferred.
pub fn check(paragraphs: &[Paragraph], settings: &Settings, lang: &str) -> Report {
    let settings = settings.sanitized();
    let mut seen: BTreeMap<String, Seen> = BTreeMap::new();
    for (p, para) in paragraphs.iter().enumerate() {
        let chars: Vec<char> = para.text.chars().collect();
        if shouted(&chars) {
            continue;
        }
        for t in tokens(&chars) {
            let short = singular(&t.text);
            if KNOWN.contains(&short.as_str()) || is_roman(&short) {
                continue;
            }
            let s = seen.entry(base(&short)).or_default();
            // "ICD-10" and "ICD" are one abbreviation: the first is listed.
            if s.short.is_empty() {
                s.short = short.clone();
            }
            s.uses += 1;
            match explanation(&chars, &t, &short) {
                Some(long) => {
                    // The form that is explained is the one to list.
                    if s.explained.is_empty() {
                        s.short = short;
                    }
                    s.explained.push((p, t.from, long, para.lang.clone()));
                }
                None if para.prose && s.first.is_none() => s.first = Some((p, t.from, t.to)),
                None => {}
            }
        }
    }

    let mut report = Report::default();
    for (key, s) in &seen {
        let same = |w: &str| base(&singular(w)) == *key;
        if settings.ignored.iter().any(|w| same(w)) {
            continue;
        }
        let own = settings.entries.iter().find(|e| same(&e.short));
        let long = own.map(|e| e.long.clone()).unwrap_or_else(|| {
            let with_long = || s.explained.iter().filter(|e| !e.2.is_empty());
            with_long()
                .find(|e| e.3 == lang)
                .or_else(|| with_long().next())
                .map(|e| e.2.clone())
                .unwrap_or_default()
        });
        report.found.push(Found {
            short: own.map_or_else(|| s.short.clone(), |e| e.short.clone()),
            long: long.clone(),
            own: own.is_some(),
            uses: s.uses,
            explained: !s.explained.is_empty(),
        });
        if !settings.check || own.is_some() {
            continue;
        }
        let Some((p, from, to)) = s.first else {
            continue;
        };
        let explained_before = s
            .explained
            .iter()
            .any(|(ep, at, ..)| (*ep, *at) < (p, from));
        if explained_before {
            continue;
        }
        let utf16 = |n: usize| -> usize {
            paragraphs[p]
                .text
                .chars()
                .take(n)
                .map(char::len_utf16)
                .sum()
        };
        report.issues.push(Issue {
            paragraph: p,
            from: utf16(from),
            to: utf16(to),
            short: s.short.clone(),
            long,
        });
    }
    // What the user added that the text doesn't have (or that doesn't look
    // like an abbreviation, such as "vs.").
    for e in &settings.entries {
        if !report.found.iter().any(|f| f.own && f.short == e.short)
            && !settings.ignored.contains(&e.short)
        {
            report.found.push(Found {
                short: e.short.clone(),
                long: e.long.clone(),
                own: true,
                uses: 0,
                explained: false,
            });
        }
    }
    report
        .found
        .sort_by(|a, b| alphabetical(&a.short, &b.short));
    report.issues.sort_by_key(|i| (i.paragraph, i.from));
    report
}

/// The heading of the list of abbreviations.
pub fn title(lang: &str) -> &'static str {
    if lang == "da" {
        "Forkortelser"
    } else {
        "Abbreviations"
    }
}

/// The rows of the list of abbreviations: short and long form.
pub fn list(doc: &Value, settings: &Settings, doc_lang: &str, lang: &str) -> Vec<(String, String)> {
    check(&paragraphs(doc, doc_lang), settings, lang)
        .found
        .into_iter()
        .filter(|f| !f.long.is_empty())
        .map(|f| (f.short, f.long))
        .collect()
}

/// The document's text for [`check`], as the editor sends it.
pub fn paragraphs(doc: &Value, lang: &str) -> Vec<Paragraph> {
    let mut out = vec![];
    collect(doc, lang, true, &mut out);
    out
}

fn collect(node: &Value, lang: &str, prose: bool, out: &mut Vec<Paragraph>) {
    let kind = node["type"].as_str().unwrap_or("");
    let lang = language::own(node).unwrap_or(lang);
    let children = node["content"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    match kind {
        "rCode" | "rOutput" | "typstBlock" | "latexCode" => {}
        "paragraph" | "heading" | "title" | "figure" | "tableCaption" => {
            let mut text = String::new();
            for c in children {
                let marked = |name: &str| {
                    c["marks"]
                        .as_array()
                        .is_some_and(|m| m.iter().any(|m| m["type"] == name))
                };
                match c["type"].as_str().unwrap_or("") {
                    "text" if marked("deletion") => {}
                    "text" if !marked("code") => text.push_str(c["text"].as_str().unwrap_or("")),
                    "hardBreak" => text.push(' '),
                    _ => text.push('\u{FFFC}'),
                }
            }
            out.push(Paragraph {
                text,
                lang: lang.to_string(),
                prose: prose && kind == "paragraph",
            });
        }
        _ => {
            let prose = prose && kind != "table";
            for c in children {
                collect(c, lang, prose, out);
            }
        }
    }
}

/// Letters first, whatever their case.
fn alphabetical(a: &str, b: &str) -> Ordering {
    a.to_lowercase()
        .cmp(&b.to_lowercase())
        .then_with(|| a.cmp(b))
}

struct Token {
    text: String,
    from: usize,
    to: usize,
}

/// The abbreviations in a paragraph, with their place in characters.
fn tokens(chars: &[char]) -> Vec<Token> {
    let hyphen = |c: char| matches!(c, '-' | '\u{2010}' | '\u{2011}');
    let mut out = vec![];
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphanumeric() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len()
            && (chars[i].is_alphanumeric()
                || (hyphen(chars[i]) && chars.get(i + 1).is_some_and(|c| c.is_alphanumeric())))
        {
            i += 1;
        }
        // file names, addresses and paths are not words
        let glued = |c: Option<&char>| c.is_some_and(|c| matches!(c, '@' | '/' | '\\' | '_'));
        if glued(start.checked_sub(1).and_then(|s| chars.get(s))) || glued(chars.get(i)) {
            continue;
        }
        // "ICD-10-koder": the abbreviation is the parts up to the word.
        let mut found: Option<(usize, usize)> = None;
        let mut at = start;
        while at < i {
            let end = (at..i).find(|&k| hyphen(chars[k])).unwrap_or(i);
            let part = &chars[at..end];
            let number = part.iter().all(|c| c.is_numeric());
            match found {
                None if short_like(part) => found = Some((at, end)),
                Some((from, _)) if short_like(part) || number => found = Some((from, end)),
                Some(_) => break,
                None => {}
            }
            at = end + 1;
        }
        if let Some((from, to)) = found {
            let text = chars[from..to]
                .iter()
                .map(|&c| if hyphen(c) { '-' } else { c })
                .collect();
            out.push(Token { text, from, to });
        }
    }
    out
}

/// Two to ten letters and digits, at least two of them capitals, and most
/// of them capitals or digits: HR, eGFR, HbA1c, T2D, but not McDonald.
fn short_like(part: &[char]) -> bool {
    let caps = part.iter().filter(|c| c.is_uppercase()).count();
    let digits = part.iter().filter(|c| c.is_numeric()).count();
    (2..=10).contains(&part.len()) && caps >= 2 && 2 * (caps + digits) >= part.len()
}

/// "RCTs" → "RCT".
fn singular(short: &str) -> String {
    match short.strip_suffix('s') {
        Some(s) if s.chars().count() >= 2 && !s.chars().any(char::is_lowercase) => s.to_string(),
        _ => short.to_string(),
    }
}

/// "ICD-10" → "ICD": a version number doesn't need its own explanation.
fn base(short: &str) -> String {
    let mut s = short;
    while let Some((head, tail)) = s.rsplit_once('-') {
        if !tail.chars().all(char::is_numeric) {
            break;
        }
        s = head;
    }
    s.to_string()
}

fn is_roman(s: &str) -> bool {
    s.chars().all(|c| matches!(c, 'I' | 'V' | 'X'))
}

/// A line written all in capitals: its words are not abbreviations.
fn shouted(chars: &[char]) -> bool {
    let caps = chars.iter().filter(|c| c.is_uppercase()).count();
    let letters = chars.iter().filter(|c| c.is_alphabetic()).count();
    let words = chars.split(|c| c.is_whitespace()).count();
    words >= 3 && 10 * caps > 7 * letters
}

/// If the abbreviation is explained right here, what it stands for:
/// "hazard ratio (HR)" or "HR (hazard ratio)". Empty when it stands in
/// brackets as if explained, but the words before don't fit its letters.
fn explanation(chars: &[char], t: &Token, short: &str) -> Option<String> {
    let before = chars[..t.from].iter().rposition(|c| !c.is_whitespace());
    let after = chars[t.to..].iter().position(|c| !c.is_whitespace());
    if let Some(open) = before.filter(|&i| chars[i] == '(') {
        // "(HR)", "(HR; 95% CI ...)", "(HR, ...)"
        let closes = after.is_some_and(|i| matches!(chars[t.to + i], ')' | ',' | ';' | ':'));
        if !closes {
            return None;
        }
        let words = chars[..open].iter().rposition(|c| !c.is_whitespace())?;
        if !chars[words].is_alphanumeric() && !matches!(chars[words], '"' | '”' | '’' | '\'') {
            return None;
        }
        let start = sentence_start(&chars[..=words]);
        let n = short.chars().filter(|c| c.is_alphanumeric()).count();
        let from = words_back(&chars[start..=words], (n + 5).min(2 * n)) + start;
        let text = &chars[from..=words];
        return Some(
            long_form(short, text)
                .or_else(|| long_form(&base(short), text))
                .map(|at| {
                    let long = &text[at..];
                    tidy(long, from + at == start)
                })
                .unwrap_or_default(),
        );
    }
    // "HR (hazard ratio)"
    let open = t.to + after.filter(|&i| chars[t.to + i] == '(')?;
    let inner: Vec<char> = chars[open + 1..]
        .iter()
        .copied()
        .take_while(|c| !matches!(c, ')' | ';' | ','))
        .collect();
    let text: String = inner.iter().collect::<String>().trim().to_string();
    let inner: Vec<char> = text.chars().collect();
    let enough = text.split_whitespace().count() >= 2 || inner.len() >= 8;
    let at = long_form(short, &inner).or_else(|| long_form(&base(short), &inner))?;
    (enough && at == 0).then(|| tidy(&inner, false))
}

/// Finds the shortest end of `text` whose letters spell `short`, its first
/// letter at the start of a word (Schwartz & Hearst 2003). Returns where it
/// starts.
fn long_form(short: &str, text: &[char]) -> Option<usize> {
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let letters: Vec<char> = short
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(lower)
        .collect();
    let mut at = text.len();
    for (i, &c) in letters.iter().enumerate().rev() {
        loop {
            at = at.checked_sub(1)?;
            let word_start = at == 0 || !text[at - 1].is_alphanumeric();
            if lower(text[at]) == c && (i > 0 || word_start) {
                break;
            }
        }
    }
    let long: String = text[at..].iter().collect();
    // "HR (HR estimates)" explains nothing.
    let repeats = long.split_whitespace().any(|w| singular(w) == short);
    (text.len() - at > short.chars().count() + 1 && !repeats).then_some(at)
}

/// Where the last sentence of `text` starts.
fn sentence_start(text: &[char]) -> usize {
    let mut start = 0;
    for i in 0..text.len() {
        let end = matches!(
            text[i],
            '.' | '!' | '?' | ';' | ':' | '(' | ')' | '\u{FFFC}'
        );
        // "e.g. " and "approx. 5" don't matter here: a long form after them
        // is still found.
        if end && text.get(i + 1).is_none_or(|c| !c.is_alphanumeric()) || text[i] == '\u{FFFC}' {
            start = i + 1;
        }
    }
    start
        + text[start..]
            .iter()
            .take_while(|c| c.is_whitespace())
            .count()
}

/// Where the last `n` words of `text` start.
fn words_back(text: &[char], n: usize) -> usize {
    let mut words = 0;
    for i in (0..text.len()).rev() {
        if !text[i].is_whitespace() && (i == 0 || text[i - 1].is_whitespace()) {
            words += 1;
            if words == n {
                return i;
            }
        }
    }
    0
}

/// The long form as it goes in the list. A capital that is only there
/// because a sentence starts is made small: "Body mass index" → "body mass
/// index", but "Danish National Patient Register" stays.
fn tidy(long: &[char], starts_sentence: bool) -> String {
    let text: String = long
        .iter()
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let text = text.trim_matches(['"', '“', '”', '’', '\'']).to_string();
    let capitals = text.chars().filter(|c| c.is_uppercase()).count();
    if starts_sentence && capitals == 1 && text.contains(' ') {
        let mut c = text.chars();
        if let Some(first) = c.next() {
            return first.to_lowercase().collect::<String>() + c.as_str();
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paras(texts: &[&str]) -> Vec<Paragraph> {
        texts
            .iter()
            .map(|t| Paragraph {
                text: t.to_string(),
                lang: "en".into(),
                prose: true,
            })
            .collect()
    }
    fn found(texts: &[&str]) -> Vec<(String, String)> {
        check(&paras(texts), &Settings::default(), "en")
            .found
            .into_iter()
            .map(|f| (f.short, f.long))
            .collect()
    }
    fn issues(texts: &[&str]) -> Vec<(usize, String, String)> {
        check(&paras(texts), &Settings::default(), "en")
            .issues
            .into_iter()
            .map(|i| (i.paragraph, i.short, i.long))
            .collect()
    }
    fn pair(a: &str, b: &str) -> (String, String) {
        (a.into(), b.into())
    }

    #[test]
    fn explanations_are_found() {
        for (text, short, long) in [
            (
                "We estimated the hazard ratio (HR) of it.",
                "HR",
                "hazard ratio",
            ),
            (
                "Hazard ratios with 95% confidence intervals (CIs) were used.",
                "CI",
                "confidence intervals",
            ),
            (
                "Body mass index (BMI) was measured.",
                "BMI",
                "body mass index",
            ),
            (
                "Data came from the Danish National Patient Register (DNPR; since 1977).",
                "DNPR",
                "Danish National Patient Register",
            ),
            (
                "Coded by the International Classification of Diseases, 10th revision (ICD-10).",
                "ICD-10",
                "International Classification of Diseases, 10th revision",
            ),
            (
                "Patienter med kronisk obstruktiv lungesygdom (KOL) indgik.",
                "KOL",
                "kronisk obstruktiv lungesygdom",
            ),
            (
                "Vi viser KI (konfidensinterval) for alle.",
                "KI",
                "konfidensinterval",
            ),
            (
                "The eGFR (estimated glomerular filtration rate) fell.",
                "eGFR",
                "estimated glomerular filtration rate",
            ),
            (
                "Adults. Chronic kidney disease (CKD) was common.",
                "CKD",
                "chronic kidney disease",
            ),
            (
                "Glycated haemoglobin A1c (HbA1c) rose.",
                "HbA1c",
                "haemoglobin A1c",
            ),
        ] {
            assert_eq!(found(&[text]), vec![pair(short, long)], "{text}");
            assert_eq!(issues(&[text]), vec![], "{text}");
        }
    }

    #[test]
    fn what_is_not_an_abbreviation() {
        for text in [
            "Born in the USA by McDonald and DeShazo in LaTeX.",
            "Type II and stage IV, see Figure S1 and J.B. Smith.",
            "METHODS AND MATERIALS USED",
            "Write to AB@example.dk or C:/RCT/file.",
        ] {
            assert_eq!(found(&[text]), vec![], "{text}");
        }
    }

    #[test]
    fn use_before_explanation() {
        assert_eq!(
            issues(&[
                "The HR was 2.",
                "The hazard ratio (HR) is a ratio. HR again."
            ]),
            vec![(0, "HR".into(), "hazard ratio".into())]
        );
        assert_eq!(
            issues(&["The RCTs were small. More RCTs are needed."]),
            vec![(0, "RCT".into(), String::new())]
        );
        // A plural or a version doesn't need its own explanation, and an
        // abbreviation in brackets on its own is a use, not an explanation.
        assert_eq!(
            issues(&["A randomised controlled trial (RCT) and RCTs; RCT-based (HR 2.0)."]),
            vec![(0, "HR".into(), String::new())]
        );
        // Later in the same paragraph counts too, and places are UTF-16.
        let r = check(
            &paras(&["𝛼 æ HR: the hazard ratio (HR)"]),
            &Settings::default(),
            "en",
        );
        assert_eq!((r.issues[0].from, r.issues[0].to), (5, 7));
    }

    #[test]
    fn headings_and_tables_may_use_them_first() {
        let mut p = paras(&["HR by age", "The hazard ratio (HR) fell."]);
        p[0].prose = false;
        assert_eq!(check(&p, &Settings::default(), "en").issues, vec![]);
    }

    #[test]
    fn own_entries_and_ignored_ones() {
        let settings = Settings {
            entries: vec![
                Entry {
                    short: "DST".into(),
                    long: "Statistics Denmark".into(),
                },
                Entry {
                    short: "vs.".into(),
                    long: "versus".into(),
                },
            ],
            ignored: vec!["AB".into()],
            ..Settings::default()
        };
        let r = check(&paras(&["AB took data from DST."]), &settings, "en");
        assert_eq!(r.issues, vec![]);
        let rows: Vec<_> = r.found.iter().map(|f| (&*f.short, &*f.long)).collect();
        assert_eq!(rows, [("DST", "Statistics Denmark"), ("vs.", "versus")]);
        let off = Settings {
            check: false,
            ..Settings::default()
        };
        assert_eq!(check(&paras(&["DST"]), &off, "en").issues, vec![]);
    }

    #[test]
    fn the_list_prefers_its_own_language() {
        let mut p = paras(&["hazardratioen (HR)", "the hazard ratio (HR)"]);
        p[0].lang = "da".into();
        let long = |lang: &str| check(&p, &Settings::default(), lang).found[0].long.clone();
        assert_eq!(long("en"), "hazard ratio");
        assert_eq!(long("da"), "hazardratioen");
    }
}
