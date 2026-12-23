//! Checks across the whole document: one thing written in two ways, such
//! as "follow-up" and "followup", "p<0.05" and "P = 0.03", "5 mg" and
//! "5mg", or British and American spelling mixed. Neither way is wrong, so
//! the one used most in the document wins, and the others are pointed out
//! as style suggestions. On a tie the one used first wins.
//!
//! English and Danish text in the same document are compared apart.

use std::collections::HashMap;

use super::english::{English, ise_form, spelling};
use crate::grammar::{Issue, Lang, STYLE, Text, Tk, Token, case_like, utf16_positions};

/// A paragraph, with its language ("en" or "da").
pub struct Paragraph {
    pub language: String,
    pub text: String,
}

/// The problems in each paragraph.
pub fn check(paragraphs: &[Paragraph], english: English) -> Vec<Vec<Issue>> {
    let texts: Vec<Text> = paragraphs
        .iter()
        .map(|p| {
            let lang = if p.language == "da" {
                Lang::Da
            } else {
                Lang::En
            };
            Text::new(&p.text, lang)
        })
        .collect();
    let mut found = vec![Vec::new(); texts.len()];
    for lang in [Lang::En, Lang::Da] {
        let own: Vec<(usize, &Text)> = texts
            .iter()
            .enumerate()
            .filter(|(_, t)| t.lang == lang)
            .collect();
        if own.is_empty() {
            continue;
        }
        p_values(&own, &mut found);
        for (uses, rule, what) in [
            (decimals(&own), "doc.decimal", "Decimals"),
            (percents(&own), "doc.percent", "Percentages"),
            (units(&own), "doc.unit", "Units"),
            (ranges(&own), "doc.range", "Ranges"),
        ] {
            one_way(uses, rule, what, &mut found);
        }
        hyphens(&own, &mut found);
        capitals(&own, &mut found);
        if lang == Lang::En {
            mixed_english(&own, english, &mut found);
        }
    }
    found
        .into_iter()
        .zip(&texts)
        .map(|(list, t)| finish(list, t.src))
        .collect()
}

/// A problem at a byte range of one paragraph.
#[derive(Clone)]
struct Raw {
    start: usize,
    end: usize,
    rule: &'static str,
    message: String,
    suggestion: String,
}

fn finish(mut list: Vec<Raw>, src: &str) -> Vec<Issue> {
    // One problem per place: the first found stays.
    let mut kept: Vec<Raw> = Vec::new();
    for r in list.drain(..) {
        if r.suggestion != src[r.start..r.end]
            && !kept.iter().any(|k| r.start < k.end && k.start < r.end)
        {
            kept.push(r);
        }
    }
    kept.sort_by_key(|r| r.start);
    if kept.is_empty() {
        return Vec::new();
    }
    let utf16 = utf16_positions(src);
    kept.into_iter()
        .map(|r| Issue {
            from: utf16[r.start],
            to: utf16[r.end],
            message: r.message,
            kind: STYLE,
            suggestions: vec![r.suggestion],
            rule: r.rule.to_string(),
        })
        .collect()
}

type Own<'a, 'b> = &'a [(usize, &'a Text<'b>)];

/// Counts the ways something is written; the winner is the most used, and
/// the first used on a tie.
#[derive(Default)]
struct Tally<K> {
    list: Vec<(K, usize)>,
}

impl<K: PartialEq + Clone> Tally<K> {
    fn new() -> Self {
        Tally { list: Vec::new() }
    }

    fn add(&mut self, way: K) {
        match self.list.iter_mut().find(|(k, _)| *k == way) {
            Some((_, n)) => *n += 1,
            None => self.list.push((way, 1)),
        }
    }

    fn mixed(&self) -> bool {
        self.list.len() > 1
    }

    fn winner(&self) -> Option<(K, usize)> {
        let most = self.list.iter().map(|(_, n)| *n).max()?;
        self.list.iter().find(|(_, n)| *n == most).cloned()
    }
}

fn times(n: usize) -> String {
    if n == 1 {
        "once".into()
    } else {
        format!("{n} times")
    }
}

/// Something written at a place, in one of two ways.
struct Use {
    para: usize,
    start: usize,
    end: usize,
    first_way: bool,
    /// Written the first way, and the second.
    forms: [String; 2],
}

/// Points out the uses that are not written as most are.
fn one_way(uses: Vec<Use>, rule: &'static str, what: &str, found: &mut [Vec<Raw>]) {
    let mut tally = Tally::new();
    for u in &uses {
        tally.add(u.first_way);
    }
    let (true, Some((way, n))) = (tally.mixed(), tally.winner()) else {
        return;
    };
    let example = uses
        .iter()
        .find(|u| u.first_way == way)
        .map(|u| u.forms[usize::from(!way)].clone())
        .unwrap_or_default();
    for u in uses.into_iter().filter(|u| u.first_way != way) {
        let [a, b] = u.forms;
        found[u.para].push(Raw {
            start: u.start,
            end: u.end,
            rule,
            message: format!(
                "{what} are written in two ways: {} like “{example}”",
                times(n)
            ),
            suggestion: if way { a } else { b },
        });
    }
}

fn plain_space(t: Option<&Token>) -> bool {
    t.is_some_and(|t| t.kind == Tk::Space && matches!(t.text, " " | "\u{a0}" | "\u{202f}"))
}

// ---------------------------------------------------------------------------
// Numbers

/// "0.05" or "0,05": only numbers under 1, since "1.234" may be a thousand.
fn is_small_decimal(s: &str) -> bool {
    let mut c = s.chars();
    c.next() == Some('0') && matches!(c.next(), Some('.' | ',')) && c.all(|d| d.is_ascii_digit())
}

fn decimals(own: Own) -> Vec<Use> {
    let mut out = Vec::new();
    for &(para, t) in own {
        for (i, k) in t.tokens.iter().enumerate() {
            // Not "0.05.2" or "/0.1": a section or a file.
            let part_of_more = t
                .tokens
                .get(i + 1)
                .is_some_and(|n| n.text == "." && t.tokens.get(i + 2).is_some_and(is_number))
                || i > 0 && matches!(t.tokens[i - 1].text, "." | "/" | "_" | "[" | ",");
            if k.kind == Tk::Number && is_small_decimal(k.text) && !part_of_more {
                out.push(Use {
                    para,
                    start: k.start,
                    end: k.end,
                    first_way: k.text.contains('.'),
                    forms: [k.text.replace(',', "."), k.text.replace('.', ",")],
                });
            }
        }
    }
    out
}

fn is_number(t: &Token) -> bool {
    t.kind == Tk::Number
}

/// "5%" and "5 %".
fn percents(own: Own) -> Vec<Use> {
    let mut out = Vec::new();
    for &(para, t) in own {
        for i in 0..t.tokens.len() {
            let n = &t.tokens[i];
            if n.kind != Tk::Number || i > 0 && t.tokens[i - 1].text == "%" {
                continue;
            }
            let spaced = plain_space(t.tokens.get(i + 1));
            let sign = &t.tokens.get(i + 1 + usize::from(spaced));
            if let Some(p) = sign.filter(|p| p.text == "%") {
                out.push(Use {
                    para,
                    start: n.start,
                    end: p.end,
                    first_way: spaced,
                    forms: [format!("{} %", n.text), format!("{}%", n.text)],
                });
            }
        }
    }
    out
}

const UNITS: &[&str] = &[
    "mg", "kg", "g", "µg", "μg", "mcg", "ng", "ml", "mL", "dl", "dL", "l", "L", "µl", "µL", "mm",
    "cm", "km", "m", "nm", "µm", "mmol", "mol", "nmol", "pmol", "µmol", "mmHg", "kJ", "kcal", "ms",
    "Hz", "kHz", "MHz", "kPa", "kDa", "bp", "IU", "IE", "Gy", "mGy", "mSv",
];
/// Units that could be something else when written against the number
/// ("3m" may be a name, "2g" a network): only the spaced form is read.
const DOUBTFUL: &[&str] = &["g", "l", "L", "m", "ms", "bp"];

/// "5 mg" and "5mg".
fn units(own: Own) -> Vec<Use> {
    let mut out = Vec::new();
    for &(para, t) in own {
        for (i, k) in t.tokens.iter().enumerate() {
            let split = k
                .text
                .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
                .unwrap_or(0);
            let (number, unit) = k.text.split_at(split);
            if k.kind == Tk::Word && split > 0 && UNITS.contains(&unit) && !DOUBTFUL.contains(&unit)
            {
                out.push(Use {
                    para,
                    start: k.start,
                    end: k.end,
                    first_way: false,
                    forms: [format!("{number} {unit}"), k.text.to_string()],
                });
            } else if k.kind == Tk::Number
                && plain_space(t.tokens.get(i + 1))
                && let Some(u) = t.tokens.get(i + 2)
                && UNITS.contains(&u.text)
            {
                out.push(Use {
                    para,
                    start: k.start,
                    end: u.end,
                    first_way: true,
                    forms: [
                        t.src[k.start..u.end].to_string(),
                        format!("{}{}", k.text, u.text),
                    ],
                });
            }
        }
    }
    out
}

/// "1.2–3.4" with a dash and "1.2-3.4" with a hyphen.
fn ranges(own: Own) -> Vec<Use> {
    let mut out = Vec::new();
    for &(para, t) in own {
        for i in 0..t.tokens.len().saturating_sub(2) {
            let [a, dash, b] = [&t.tokens[i], &t.tokens[i + 1], &t.tokens[i + 2]];
            if !is_number(a) || !is_number(b) || !matches!(dash.text, "-" | "–") {
                continue;
            }
            // Dates, telephone and book numbers: 2026-12-23, 978-87-…
            let glued = |k: Option<&Token>| {
                k.is_some_and(|k| {
                    matches!(k.text, "-" | "–" | "/" | "_" | "." | "+") || k.kind == Tk::Word
                })
            };
            let before = i.checked_sub(1).and_then(|j| t.tokens.get(j));
            let after = t.tokens.get(i + 3);
            let ends_sentence = after.is_some_and(|k| k.text == ".")
                && t.tokens.get(i + 4).is_none_or(|k| k.kind == Tk::Space);
            if glued(before) || (glued(after) && !ends_sentence) {
                continue;
            }
            // A range goes up: "2026-12" and "112-34" are something else.
            let value = |k: &Token| k.text.replace(',', ".").parse::<f64>().unwrap_or(f64::MAX);
            if value(a) >= value(b) || a.text.starts_with('0') && !a.text.contains(['.', ',']) {
                continue;
            }
            out.push(Use {
                para,
                start: a.start,
                end: b.end,
                first_way: dash.text == "–",
                forms: [
                    format!("{}–{}", a.text, b.text),
                    format!("{}-{}", a.text, b.text),
                ],
            });
        }
    }
    out
}

/// "p<0.05", "P = .03", "p = 0,04".
struct PValue<'a> {
    para: usize,
    start: usize,
    end: usize,
    letter: &'a str,
    sign: &'a str,
    spaced: bool,
    /// Written "0.05" and not ".05".
    zero: bool,
    digits: &'a str,
    /// The decimal mark: "." or ",".
    mark: &'a str,
}

fn p_values(own: Own, found: &mut [Vec<Raw>]) {
    let mut list: Vec<PValue> = Vec::new();
    let mut letters = Tally::new();
    // "p-value" and "P value" in running text: (para, start, end, letter).
    let mut names: Vec<(usize, usize, usize, &str)> = Vec::new();
    for &(para, t) in own {
        for w in &t.words {
            let k = &t.tokens;
            let named = matches!(
                w.lower.as_str(),
                "p-value" | "p-values" | "p-værdi" | "p-værdien" | "p-værdier" | "p-værdierne"
            );
            if (named || w.lower == "p") && !w.first {
                let value = named
                    || plain_space(k.get(w.tok + 1))
                        && k.get(w.tok + 2)
                            .is_some_and(|n| matches!(n.text, "value" | "values"));
                if value {
                    letters.add(&w.text[..1]);
                    names.push((para, w.start, w.start + 1, &w.text[..1]));
                    continue;
                }
            }
            if w.lower != "p" {
                continue;
            }
            let mut i = w.tok + 1;
            let before = plain_space(k.get(i));
            i += usize::from(before);
            let Some(sign) = k
                .get(i)
                .filter(|s| matches!(s.text, "<" | ">" | "=" | "≤" | "≥"))
            else {
                continue;
            };
            i += 1;
            let after = plain_space(k.get(i));
            i += usize::from(after);
            let Some(n) = k.get(i) else { continue };
            let (zero, digits, mark, end) = if is_number(n) && is_small_decimal(n.text) {
                (true, &n.text[2..], &n.text[1..2], n.end)
            } else if matches!(n.text, "." | ",")
                && let Some(d) = k.get(i + 1).filter(|d| is_number(d))
                && d.text.chars().all(|c| c.is_ascii_digit())
            {
                (false, d.text, n.text, d.end)
            } else {
                continue;
            };
            letters.add(w.text);
            list.push(PValue {
                para,
                start: w.start,
                end,
                letter: w.text,
                sign: sign.text,
                spaced: before || after,
                zero,
                digits,
                mark,
            });
        }
    }
    let (mut spaces, mut zeros, mut marks) = (Tally::new(), Tally::new(), Tally::new());
    for p in &list {
        spaces.add(p.spaced);
        zeros.add(p.zero);
    }
    // The decimal mark follows all the document's numbers.
    for u in decimals(own) {
        marks.add(if u.first_way { "." } else { "," });
    }
    for p in list.iter().filter(|p| !p.zero) {
        marks.add(p.mark);
    }
    let Some((letter, _)) = letters.winner() else {
        return;
    };
    for (para, start, end, l) in names {
        if l != letter {
            found[para].push(Raw {
                start,
                end,
                rule: "doc.p_value",
                message: format!("Mostly written with “{letter}” in this document"),
                suggestion: letter.to_string(),
            });
        }
    }
    let (Some((spaced, _)), Some((zero, _)), Some((mark, _))) =
        (spaces.winner(), zeros.winner(), marks.winner())
    else {
        return;
    };
    for p in list {
        if p.letter == letter && p.spaced == spaced && p.zero == zero && p.mark == mark {
            continue;
        }
        let gap = if spaced { " " } else { "" };
        let suggestion = format!(
            "{letter}{gap}{}{gap}{}{mark}{}",
            p.sign,
            if zero { "0" } else { "" },
            p.digits
        );
        found[p.para].push(Raw {
            start: p.start,
            end: p.end,
            rule: "doc.p_value",
            message: format!("Most p-values in this document are written like “{suggestion}”"),
            suggestion,
        });
    }
}

// ---------------------------------------------------------------------------
// Words

/// Words that mean something else without their hyphen (to re-cover a
/// chair, to recover from illness).
const HYPHEN_TELLS: &[&str] = &[
    "recover",
    "recovered",
    "recovering",
    "recovery",
    "resign",
    "resigned",
    "reform",
    "reformed",
    "recreate",
    "recreation",
    "resent",
    "represent",
    "presented",
    "resort",
    "reserve",
    "recollect",
    "recount",
    "relay",
    "release",
    "react",
    "remark",
    "repress",
    "retreat",
    "retreated",
    "retreatment",
    "coop",
    "prefix",
    "unionised",
    "unionized",
    "online",
    "inform",
    "overall",
    "therein",
    "uptake",
    "onset",
    "input",
    "intake",
    "outcome",
    "indeed",
    "into",
    "onto",
];

/// Words often also written as two, which mean the same either way. ("Follow
/// up" is not here: as a verb it is always two words.)
const TWO_WORDS: &[(&str, &str)] = &[
    ("data", "set"),
    ("data", "sets"),
    ("data", "point"),
    ("data", "points"),
    ("data", "base"),
    ("data", "bases"),
    ("time", "point"),
    ("time", "points"),
    ("time", "frame"),
    ("time", "frames"),
    ("end", "point"),
    ("end", "points"),
    ("base", "line"),
    ("health", "care"),
    ("birth", "weight"),
    ("life", "style"),
    ("life", "span"),
    ("work", "flow"),
    ("work", "flows"),
    ("code", "book"),
    ("web", "site"),
    ("web", "sites"),
    ("sub", "group"),
    ("sub", "groups"),
    ("meta", "analysis"),
    ("meta", "analyses"),
    ("well", "being"),
    ("hand", "washing"),
    ("smart", "phone"),
    ("smart", "phones"),
];

struct WordUse {
    para: usize,
    start: usize,
    end: usize,
    /// The word without hyphens or space.
    joined: String,
    /// Where they were, and which: [(6, '-')].
    marks: Vec<(usize, char)>,
}

fn is_hyphen(c: char) -> bool {
    matches!(c, '-' | '‐')
}

/// "follow-up" and "followup"; "dataset" and "data set".
fn hyphens(own: Own, found: &mut [Vec<Raw>]) {
    let stem = |joined: &str| {
        let l = joined.to_lowercase();
        // Singular and plural together.
        l.strip_suffix('s').map(str::to_string).unwrap_or(l)
    };
    let mut groups: HashMap<String, Vec<WordUse>> = HashMap::new();
    for &(para, t) in own {
        for (i, w) in t.words.iter().enumerate() {
            // Not parts of a file name or address: www.follow-up.dk
            let glued = |k: Option<&Token>| k.is_some_and(|k| matches!(k.text, "/" | "@" | "_"));
            let dotted = t.before(i).is_some_and(|k| k.text == ".")
                || t.after(i).is_some_and(|k| k.text == ".")
                    && t.tokens.get(w.tok + 2).is_some_and(|k| k.kind == Tk::Word);
            if w.kind != Tk::Word
                || w.text.starts_with(|c: char| c.is_ascii_digit())
                || dotted
                || glued(t.before(i))
                || glued(t.after(i))
            {
                continue;
            }
            let mut joined = String::new();
            let mut marks = Vec::new();
            for c in w.text.chars() {
                if is_hyphen(c) {
                    marks.push((joined.chars().count(), '-'));
                } else {
                    joined.push(c);
                }
            }
            if let Some(n) = t.next(i, 1)
                && t.lang == Lang::En
                && TWO_WORDS.contains(&(w.lower.as_str(), n.lower.as_str()))
            {
                let joined = format!("{}{}", w.text, n.text);
                groups.entry(stem(&joined)).or_default().push(WordUse {
                    para,
                    start: w.start,
                    end: n.end,
                    joined,
                    marks: vec![(w.text.chars().count(), ' ')],
                });
                continue;
            }
            let l = joined.to_lowercase();
            if joined.chars().count() < 5
                || HYPHEN_TELLS.contains(&l.as_str())
                || joined.contains(|c: char| !c.is_alphabetic())
            {
                continue;
            }
            groups.entry(stem(&joined)).or_default().push(WordUse {
                para,
                start: w.start,
                end: w.end,
                joined,
                marks,
            });
        }
    }
    for uses in groups.into_values() {
        let mut tally = Tally::new();
        // In the order of the text, so that a tie goes to the first used.
        for u in &uses {
            tally.add(u.marks.clone());
        }
        if !tally.mixed() {
            continue;
        }
        let Some((marks, n)) = tally.winner() else {
            continue;
        };
        for u in uses.iter().filter(|u| u.marks != marks) {
            let mut suggestion = String::new();
            for (k, c) in u.joined.chars().enumerate() {
                suggestion.extend(marks.iter().filter(|(at, _)| *at == k).map(|(_, m)| m));
                suggestion.push(c);
            }
            found[u.para].push(Raw {
                start: u.start,
                end: u.end,
                rule: "doc.hyphen",
                message: format!(
                    "Written “{}” elsewhere in this document ({})",
                    suggestion.to_lowercase(),
                    times(n)
                ),
                suggestion,
            });
        }
    }
}

/// "COVID-19" and "Covid-19", "PubMed" and "Pubmed", "HbA1c" and "HBA1C".
fn capitals(own: Own, found: &mut [Vec<Raw>]) {
    let mut groups: HashMap<String, Vec<(usize, usize, usize, &str)>> = HashMap::new();
    for &(para, t) in own {
        // A heading in capitals says nothing.
        if !t.src.contains(char::is_lowercase) {
            continue;
        }
        for w in t.words.iter().filter(|w| w.kind == Tk::Word) {
            if w.text.chars().count() >= 3 && w.text.starts_with(char::is_alphabetic) {
                groups
                    .entry(w.text.to_lowercase())
                    .or_default()
                    .push((para, w.start, w.end, w.text));
            }
        }
    }
    for uses in groups.into_values() {
        let inner = |s: &str| s.chars().skip(1).any(char::is_uppercase);
        let mark = |s: &str| s.contains(|c: char| c.is_numeric());
        let mixed_case = |s: &str| inner(s) && s.contains(char::is_lowercase);
        // "US" and "us", "WHO" and "who" are different words. A digit, or
        // capitals inside a word, make it one name.
        let name = uses
            .iter()
            .any(|u| inner(u.3) && (mark(u.3) || mixed_case(u.3)));
        // "Follow-Up" in a title, "Non-Western": capitals after hyphens only.
        let title_case = |s: &str| s.split(is_hyphen).all(|p| !inner(p)) && !mark(s);
        if !name
            || uses
                .iter()
                .all(|u| title_case(u.3) || u.3 == u.3.to_lowercase())
        {
            continue;
        }
        let mut tally = Tally::new();
        for u in &uses {
            tally.add(u.3);
        }
        let Some((form, n)) = tally.winner() else {
            continue;
        };
        if !tally.mixed() || !inner(form) {
            continue;
        }
        for (para, start, end, text) in uses {
            // "latex gloves" are not LaTeX.
            let plain = !mark(text) && text == text.to_lowercase();
            if text == form || plain {
                continue;
            }
            found[para].push(Raw {
                start,
                end,
                rule: "doc.capitals",
                message: format!("Written “{form}” elsewhere in this document ({})", times(n)),
                suggestion: form.to_string(),
            });
        }
    }
}

/// British and American spelling in one document, and -ise with -ize.
fn mixed_english(own: Own, chosen: English, found: &mut [Vec<Raw>]) {
    // With American chosen, the spell checker marks all of it.
    if chosen == English::American {
        return;
    }
    struct W<'a> {
        para: usize,
        start: usize,
        end: usize,
        text: &'a str,
        side: Option<English>,
        other: String,
        ise: Option<bool>,
    }
    let mut words = Vec::new();
    for &(para, t) in own {
        for w in t.words.iter().filter(|w| w.kind == Tk::Word) {
            // "tumour-specific", "self-reported": part by part.
            let mut at = w.start;
            for part in w.text.split_inclusive(is_hyphen) {
                let (start, text) = (at, part.trim_end_matches(is_hyphen));
                at += part.len();
                let (side, other, ise) = if let Some(s) = spelling(text) {
                    (Some(s.side), s.other, s.ise.then_some(true))
                } else if let Some(o) = ise_form(text) {
                    // "World Health Organization"
                    if text.starts_with(char::is_uppercase) && !w.first {
                        continue;
                    }
                    (None, o, Some(false))
                } else {
                    continue;
                };
                words.push(W {
                    para,
                    start,
                    end: start + text.len(),
                    text,
                    side,
                    other,
                    ise,
                });
            }
        }
    }
    let (mut sides, mut endings) = (Tally::new(), Tally::new());
    for w in &words {
        w.side.into_iter().for_each(|s| sides.add(s));
        w.ise.into_iter().for_each(|i| endings.add(i));
    }
    let main = match chosen {
        English::Any => sides.winner().map(|(s, _)| s),
        side => Some(side),
    };
    let ise = endings.winner().map(|(i, _)| i);
    let name = |s| match s {
        English::American => "American",
        _ => "British",
    };
    for w in words {
        // With an English chosen, the spell checker marks these.
        let wrong = chosen == English::Any && w.side.is_some_and(|s| Some(s) != main);
        let (rule, message) = if let (true, Some(side), Some(main)) = (wrong, w.side, main) {
            (
                "doc.english",
                format!(
                    "{} spelling, while most of this document is {}",
                    name(side),
                    name(main)
                ),
            )
        } else if main != Some(English::American) && w.ise.is_some() && w.ise != ise {
            let ending = |i| if i { "-ise" } else { "-ize" };
            let own = w.ise.unwrap_or_default();
            (
                "doc.ize",
                format!(
                    "Written with {}, while this document mostly uses {}",
                    ending(own),
                    ending(!own)
                ),
            )
        } else {
            continue;
        };
        found[w.para].push(Raw {
            start: w.start,
            end: w.end,
            rule,
            message,
            suggestion: case_like(w.text, &w.other),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (paragraph, rule, text, fix) of everything found.
    fn found(lang: &str, english: English, texts: &[&str]) -> Vec<(usize, String, String, String)> {
        let paras: Vec<Paragraph> = texts
            .iter()
            .map(|t| Paragraph {
                language: lang.into(),
                text: t.to_string(),
            })
            .collect();
        check(&paras, english)
            .into_iter()
            .enumerate()
            .flat_map(|(i, list)| {
                let units: Vec<u16> = texts[i].encode_utf16().collect();
                list.into_iter().map(move |x| {
                    let text = String::from_utf16_lossy(&units[x.from..x.to]);
                    (i, x.rule, text, x.suggestions[0].clone())
                })
            })
            .collect()
    }

    fn one(lang: &str, texts: &[&str], para: usize, rule: &str, at: &str, fix: &str) {
        assert_eq!(
            found(lang, English::Any, texts),
            [(para, rule.into(), at.into(), fix.into())],
            "{texts:?}"
        );
    }

    fn clean(lang: &str, texts: &[&str]) {
        assert_eq!(found(lang, English::Any, texts), [], "{texts:?}");
    }

    #[test]
    fn hyphens() {
        one(
            "en",
            &[
                "The follow-up was long.",
                "Follow-up ended.",
                "At followup, 3 died.",
            ],
            2,
            "doc.hyphen",
            "followup",
            "follow-up",
        );
        one(
            "en",
            &["The dataset is big.", "Our datasets.", "A data set."],
            2,
            "doc.hyphen",
            "data set",
            "dataset",
        );
        // The first used wins a tie; the plural counts with the singular.
        one(
            "en",
            &["Two co-authors.", "One coauthor."],
            1,
            "doc.hyphen",
            "coauthor",
            "co-author",
        );
        one(
            "da",
            &["En ikke-signifikant forskel.", "Den var ikkesignifikant."],
            1,
            "doc.hyphen",
            "ikkesignifikant",
            "ikke-signifikant",
        );
        clean("en", &["We follow up patients.", "The follow-up was long."]);
        clean("en", &["They re-cover it.", "They recover."]);
        clean(
            "da",
            &["Kontrol- og interventionsgruppen.", "Kontrol af data."],
        );
    }

    #[test]
    fn capitals() {
        one(
            "en",
            &["COVID-19 came.", "Then COVID-19.", "And Covid-19."],
            2,
            "doc.capitals",
            "Covid-19",
            "COVID-19",
        );
        one(
            "en",
            &["We used PubMed.", "See Pubmed."],
            1,
            "doc.capitals",
            "Pubmed",
            "PubMed",
        );
        clean(
            "en",
            &[
                "The WHO said who.",
                "In the US, they told us.",
                "LaTeX and latex gloves.",
            ],
        );
        clean("en", &["Loss to Follow-Up", "The follow-up."]);
        clean("en", &["THE PUBMED SEARCH", "In PubMed."]);
    }

    #[test]
    fn p_values() {
        one(
            "en",
            &["(p < 0.05)", "(p = 0.03)", "(P<0.01)"],
            2,
            "doc.p_value",
            "P<0.01",
            "p < 0.01",
        );
        one(
            "en",
            &["p < 0.05, p = 0.02, p = .03"],
            0,
            "doc.p_value",
            "p = .03",
            "p = 0.03",
        );
        one(
            "en",
            &["P < 0.05, P = 0.02", "The p-value was low."],
            1,
            "doc.p_value",
            "p",
            "P",
        );
        one(
            "da",
            &["p < 0,05 og p = 0,02", "p = 0.03"],
            1,
            "doc.p_value",
            "p = 0.03",
            "p = 0,03",
        );
        clean("en", &["P-values were low.", "p < 0.05"]);
        clean("en", &["p. 12", "p = 1.00 and p < 0.05"]);
    }

    #[test]
    fn numbers() {
        one(
            "da",
            &["Den var 0,45 og 0,52.", "Den var 0.61."],
            1,
            "doc.decimal",
            "0.61",
            "0,61",
        );
        one(
            "en",
            &["5 mg and 10 mg", "then 20mg."],
            1,
            "doc.unit",
            "20mg",
            "20 mg",
        );
        one(
            "da",
            &["12 % og 13 %", "14%"],
            1,
            "doc.percent",
            "14%",
            "14 %",
        );
        one(
            "en",
            &["(1.2–3.4) and (1.1–1.9)", "(0.8-1.2)"],
            1,
            "doc.range",
            "0.8-1.2",
            "0.8–1.2",
        );
        clean(
            "en",
            &["1.2–3.4", "On 2026-12-23, call 12-34-56 or see 978-87-123."],
        );
        clean("en", &["In 2026-12 and 1–2."]);
        // English and Danish have their own decimal marks.
        let paras = [("en", "It was 0.45."), ("da", "Den var 0,45.")].map(|(l, t)| Paragraph {
            language: l.into(),
            text: t.into(),
        });
        assert!(check(&paras, English::Any).iter().all(Vec::is_empty));
    }

    #[test]
    fn british_and_american() {
        let texts = &["The tumour and the colour.", "A tumor."];
        one("en", texts, 1, "doc.english", "tumor", "tumour");
        // With one chosen, the spell checker marks them instead.
        assert_eq!(found("en", English::British, texts), []);
        assert_eq!(found("en", English::American, texts), []);
        one(
            "en",
            &["Randomised and stratified.", "Hospitalised.", "Randomized."],
            2,
            "doc.ize",
            "Randomized",
            "Randomised",
        );
        // Oxford spelling: British with -ize.
        clean(
            "en",
            &[
                "The tumours were randomized.",
                "The World Health Organization.",
            ],
        );
        // American text.
        one(
            "en",
            &[
                "The color was analyzed and randomized.",
                "They were randomised.",
            ],
            1,
            "doc.english",
            "randomised",
            "randomized",
        );
        clean(
            "en",
            &["Analyses of the program.", "We advise and exercise."],
        );
    }
}
