//! Scrift's own grammar and style checker, for English and Danish. It runs
//! on this computer, needs no dictionary files and no other libraries, and
//! is fast enough to check a paragraph while the user types.
//!
//! The checker reads one paragraph at a time and finds:
//!
//! - grammar: verb forms after a subject or a modal verb, a/an, this/these
//!   with the wrong number, common mix-ups (could of, their is, then/than,
//!   Danish *at spiser*, *af de.*), words written together or apart;
//! - English words mixed up with another word (*affect*/*effect*), judged by
//!   the words around them (`en_mixed`);
//! - commas: missing commas the checker is fairly sure about (after an
//!   opening phrase or clause, before *but*/*men* between clauses), and in
//!   Danish a comma that should not be there (*Derfor, er det*);
//! - Danish words split in two (*patient gruppe*) and wrong articles (*en
//!   studie*);
//! - punctuation and spacing: spaces before a comma, two spaces, a missing
//!   space, doubled punctuation, a bracket that is not closed, a missing
//!   capital letter after a full stop, abbreviations without their full stop;
//! - style (shown with a dotted line): wordy phrases, words that say the same
//!   thing twice, very long sentences.
//!
//! Like any checker without a full parser it does not understand the whole
//! sentence, so rules are written to stay quiet when in doubt: a missed
//! mistake is better than a false alarm on every page. Spelling is the spell
//! checker's job and is not checked here.
//!
//! Positions are given in UTF-16 code units, as the editor (JavaScript)
//! counts them.

mod da;
mod da_nouns;
mod en;
mod en_mixed;

use std::collections::HashMap;

use serde::Serialize;

/// One problem in a paragraph.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Issue {
    /// Start and end in the paragraph's text (UTF-16 code units).
    pub from: usize,
    pub to: usize,
    pub message: String,
    /// "grammar" (blue underline) or "style" (dotted underline).
    pub kind: &'static str,
    /// Replacements for the text from `from` to `to`, best first.
    pub suggestions: Vec<String>,
    /// The rule that found it, for "Ignore rule".
    pub rule: String,
}

/// Stands for something in the paragraph that is not text: a citation, an
/// equation, a footnote mark. Rules treat it as an unknown word.
pub const OBJECT: char = '\u{FFFC}';

/// Checks one paragraph in the document's language ("en" or "da").
pub fn check(language: &str, text: &str) -> Vec<Issue> {
    if !text.chars().any(char::is_alphabetic) {
        return Vec::new();
    }
    let lang = if language == "da" { Lang::Da } else { Lang::En };
    let t = Text::new(text, lang);
    let mut out = Found::default();
    common(&t, &mut out);
    match lang {
        Lang::En => en::check(&t, &mut out),
        Lang::Da => da::check(&t, &mut out),
    }
    out.finish(text)
}

// ---------------------------------------------------------------------------
// The paragraph as tokens, words and sentences

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Lang {
    En,
    Da,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tk {
    Word,
    Number,
    Space,
    Punct,
    Object,
}

#[derive(Debug)]
pub(crate) struct Token<'a> {
    pub kind: Tk,
    pub text: &'a str,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug)]
pub(crate) struct Word<'a> {
    /// Index in `tokens`.
    pub tok: usize,
    pub text: &'a str,
    pub lower: String,
    pub start: usize,
    pub end: usize,
    /// Only a plain space (no punctuation, no line break) between this word
    /// and the one before it.
    pub joined: bool,
    pub sentence: usize,
    /// The first word of its sentence.
    pub first: bool,
    pub kind: Tk,
}

pub(crate) struct Text<'a> {
    pub src: &'a str,
    pub lang: Lang,
    pub tokens: Vec<Token<'a>>,
    pub words: Vec<Word<'a>>,
    /// Word index ranges, one per sentence.
    pub sentences: Vec<std::ops::Range<usize>>,
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_mark(c)
}

fn is_mark(c: char) -> bool {
    // Combining marks (accents typed as two characters).
    ('\u{300}'..='\u{36f}').contains(&c)
}

fn tokenize(src: &str) -> Vec<Token<'_>> {
    let chars: Vec<(usize, char)> = src.char_indices().collect();
    let at = |i: usize| chars.get(i).map(|c| c.1);
    let pos = |i: usize| chars.get(i).map(|c| c.0).unwrap_or(src.len());
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i].1;
        let start = i;
        let kind = if c == OBJECT {
            i += 1;
            Tk::Object
        } else if c.is_whitespace() {
            while at(i).is_some_and(char::is_whitespace) {
                i += 1;
            }
            Tk::Space
        } else if c.is_ascii_digit() {
            // 12, 3.5, 1,000, 2nd, COVID-19 style tails are words.
            while let Some(d) = at(i) {
                if d.is_ascii_digit()
                    || ((d == '.' || d == ',') && at(i + 1).is_some_and(|n| n.is_ascii_digit()))
                {
                    i += 1;
                } else {
                    break;
                }
            }
            if at(i).is_some_and(is_word_char) {
                while at(i).is_some_and(is_word_char) {
                    i += 1;
                }
                Tk::Word
            } else {
                Tk::Number
            }
        } else if is_word_char(c) {
            while let Some(d) = at(i) {
                if is_word_char(d) {
                    i += 1;
                } else if matches!(d, '\'' | '’' | '-' | '‐')
                    && at(i + 1).is_some_and(|n| n.is_alphanumeric())
                {
                    i += 2;
                } else {
                    break;
                }
            }
            Tk::Word
        } else {
            i += 1;
            Tk::Punct
        };
        out.push(Token {
            kind,
            text: &src[pos(start)..pos(i)],
            start: pos(start),
            end: pos(i),
        });
    }
    out
}

/// Abbreviations after which a full stop does not end the sentence.
const ABBREV_EN: &[&str] = &[
    "e.g.", "i.e.", "etc.", "et al.", "al.", "cf.", "vs.", "fig.", "figs.", "eq.", "eqs.", "no.",
    "nos.", "dr.", "mr.", "mrs.", "ms.", "prof.", "approx.", "ca.", "resp.", "vol.", "pp.", "p.",
    "ed.", "eds.", "ch.", "sec.", "tab.", "st.", "jr.", "sr.", "inc.", "ltd.", "co.", "jan.",
    "feb.", "mar.", "apr.", "jun.", "jul.", "aug.", "sep.", "sept.", "oct.", "nov.", "dec.",
    "u.s.", "u.k.", "e.u.", "a.m.", "p.m.", "viz.", "n.b.", "ibid.", "op.", "cit.", "dept.",
    "est.", "min.", "max.", "avg.", "incl.", "excl.", "ref.", "refs.", "suppl.", "transl.",
];
const ABBREV_DA: &[&str] = &[
    "f.eks.", "bl.a.", "dvs.", "osv.", "mht.", "pga.", "ca.", "jf.", "evt.", "hhv.", "inkl.",
    "ekskl.", "nr.", "s.", "kap.", "fig.", "tab.", "mv.", "m.fl.", "o.l.", "ift.", "vedr.", "hr.",
    "fr.", "dr.", "prof.", "mio.", "mia.", "kr.", "stk.", "pkt.", "afs.", "bd.", "red.", "udg.",
    "jan.", "feb.", "mar.", "apr.", "aug.", "sep.", "sept.", "okt.", "nov.", "dec.", "m.m.",
    "o.a.", "t.o.m.", "f.o.m.", "el.", "ovs.", "if.", "iht.", "vha.", "mhp.", "ang.", "tlf.",
    "etc.", "et al.", "al.", "e.g.", "i.e.", "cf.", "vs.", "pr.", "pct.", "ex.", "nb.", "min.",
    "maks.", "max.", "gl.", "adr.", "tilsv.", "bl.", "sml.", "forts.", "ill.",
];

impl<'a> Text<'a> {
    pub fn new(src: &'a str, lang: Lang) -> Self {
        let tokens = tokenize(src);
        let mut t = Text {
            src,
            lang,
            tokens,
            words: Vec::new(),
            sentences: Vec::new(),
        };
        t.find_words();
        t
    }

    /// The run of text with no spaces that ends at token `i` (inclusive),
    /// without opening brackets or quotes, in lower case.
    fn chunk_before(&self, i: usize) -> String {
        let mut j = i;
        while j > 0 && self.tokens[j - 1].kind != Tk::Space {
            j -= 1;
        }
        let s = &self.src[self.tokens[j].start..self.tokens[i].end];
        s.trim_start_matches(['(', '[', '"', '“', '‘', '«', '»', '„', '\''])
            .to_lowercase()
    }

    fn is_abbrev(&self, dot: usize) -> bool {
        let chunk = self.chunk_before(dot);
        let list = if self.lang == Lang::Da {
            ABBREV_DA
        } else {
            ABBREV_EN
        };
        if list.contains(&chunk.as_str()) {
            return true;
        }
        // "et al." is two chunks.
        if chunk == "al." && dot >= 3 && self.tokens[dot - 3].text.eq_ignore_ascii_case("et") {
            return true;
        }
        // Initials (J. Smith) and dotted abbreviations (a.m.).
        let letters: Vec<char> = chunk.chars().filter(|c| c.is_alphabetic()).collect();
        if letters.len() == 1 && chunk.len() <= 3 {
            return true;
        }
        chunk.len() >= 4
            && chunk.matches('.').count() >= 2
            && chunk.split('.').all(|p| p.chars().count() <= 2)
    }

    fn find_words(&mut self) {
        let n = self.tokens.len();
        let mut sentence = 0;
        let mut first = true;
        let mut sentence_start = 0;
        let mut i = 0;
        while i < n {
            let tok = &self.tokens[i];
            match tok.kind {
                Tk::Word | Tk::Number | Tk::Object => {
                    let joined = !first
                        && i >= 2
                        && self.tokens[i - 1].kind == Tk::Space
                        && self.tokens[i - 1]
                            .text
                            .chars()
                            .all(|c| c == ' ' || c == '\u{a0}')
                        && matches!(self.tokens[i - 2].kind, Tk::Word | Tk::Number | Tk::Object);
                    self.words.push(Word {
                        tok: i,
                        text: tok.text,
                        lower: tok.text.to_lowercase().replace('’', "'"),
                        start: tok.start,
                        end: tok.end,
                        joined,
                        sentence,
                        first,
                        kind: tok.kind,
                    });
                    first = false;
                }
                Tk::Space if tok.text.contains('\n') && !first => {
                    self.sentences.push(sentence_start..self.words.len());
                    sentence_start = self.words.len();
                    sentence += 1;
                    first = true;
                }
                Tk::Punct
                    if matches!(tok.text, "." | "!" | "?" | "…")
                        && !first
                        // "a . at the start", "(.)": a dot, not a full stop.
                        && i > 0
                        && !matches!(self.tokens[i - 1].kind, Tk::Space)
                        && !matches!(self.tokens[i - 1].text, "(" | "[") =>
                {
                    // Closing quotes and brackets belong to the sentence.
                    let mut j = i + 1;
                    while j < n
                        && self.tokens[j].kind == Tk::Punct
                        && matches!(
                            self.tokens[j].text,
                            "." | "!" | "?" | "…" | ")" | "]" | "\"" | "”" | "’" | "»" | "'"
                        )
                    {
                        j += 1;
                    }
                    let next_space = j >= n || self.tokens[j].kind == Tk::Space;
                    let next_word = self.tokens[j..]
                        .iter()
                        .find(|t| t.kind != Tk::Space && t.kind != Tk::Punct);
                    let next_upper = next_word.is_some_and(|w| {
                        w.text
                            .chars()
                            .next()
                            .is_some_and(|c| c.is_uppercase() || c.is_numeric())
                    });
                    // "(but carefully!) pull …": the sentence goes on.
                    let in_brackets = self.tokens[i + 1..j]
                        .iter()
                        .any(|t| t.text == ")" || t.text == "]");
                    let ends = next_space
                        && (next_upper || !in_brackets)
                        && if tok.text == "." && self.is_abbrev(i) {
                            // "etc." and the like can end a sentence too.
                            let chunk = self.chunk_before(i);
                            next_upper && matches!(chunk.as_str(), "etc." | "osv." | "mv.")
                        } else if tok.text == "."
                            && i > 0
                            && self.tokens[i - 1].kind == Tk::Number
                            && self.lang == Lang::Da
                        {
                            // Danish ordinals: 1. januar, 3. kapitel.
                            next_upper
                        } else if tok.text == "…" || self.src[tok.start..].starts_with("...") {
                            next_upper
                        } else {
                            true
                        };
                    i = j - 1;
                    if ends {
                        self.sentences.push(sentence_start..self.words.len());
                        sentence_start = self.words.len();
                        sentence += 1;
                        first = true;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if sentence_start < self.words.len() {
            self.sentences.push(sentence_start..self.words.len());
        }
    }

    /// The token right after word `w` (None at the end).
    pub fn after(&self, w: usize) -> Option<&Token<'a>> {
        self.tokens.get(self.words[w].tok + 1)
    }

    /// The token right before word `w`.
    pub fn before(&self, w: usize) -> Option<&Token<'a>> {
        let t = self.words[w].tok;
        if t == 0 { None } else { self.tokens.get(t - 1) }
    }

    /// The last non-space token before word `w`, if it is punctuation.
    pub fn punct_before(&self, w: usize) -> Option<&str> {
        let mut t = self.words[w].tok;
        while t > 0 {
            t -= 1;
            match self.tokens[t].kind {
                Tk::Space => continue,
                Tk::Punct => return Some(self.tokens[t].text),
                _ => return None,
            }
        }
        None
    }

    /// Word `w + k` if all words from `w` to it are joined by plain spaces.
    pub fn next(&self, w: usize, k: usize) -> Option<&Word<'a>> {
        for j in w + 1..=w + k {
            if !self.words.get(j)?.joined {
                return None;
            }
        }
        self.words.get(w + k)
    }

    /// The word before `w`, if joined to it by a plain space.
    pub fn prev(&self, w: usize) -> Option<&Word<'a>> {
        if w > 0 && self.words[w].joined {
            self.words.get(w - 1)
        } else {
            None
        }
    }

    /// Nothing but the end of the sentence or punctuation after word `w`.
    pub fn ends_phrase(&self, w: usize) -> bool {
        match self.words.get(w + 1) {
            None => true,
            Some(n) => !n.joined || n.sentence != self.words[w].sentence,
        }
    }

    pub fn sentence_of(&self, w: usize) -> &std::ops::Range<usize> {
        &self.sentences[self.words[w].sentence]
    }

    /// The sentence's text ends with a question mark.
    pub fn is_question(&self, w: usize) -> bool {
        let r = self.sentence_of(w);
        let Some(last) = r.end.checked_sub(1) else {
            return false;
        };
        self.tokens[self.words[last].tok + 1..]
            .iter()
            .take_while(|t| t.kind != Tk::Word && t.kind != Tk::Number)
            .any(|t| t.text == "?")
    }

    /// A comma between words `a` and `b`.
    pub fn comma_between(&self, a: usize, b: usize) -> bool {
        self.tokens[self.words[a].tok..self.words[b].tok]
            .iter()
            .any(|t| t.text == "," || t.text == ";" || t.text == ":" || t.text == "–")
    }
}

// ---------------------------------------------------------------------------
// Found issues

#[derive(Debug)]
pub(crate) struct Raw {
    start: usize,
    end: usize,
    message: String,
    kind: &'static str,
    suggestions: Vec<String>,
    rule: &'static str,
}

#[derive(Default)]
pub(crate) struct Found {
    list: Vec<Raw>,
}

pub(crate) const GRAMMAR: &str = "grammar";
pub(crate) const STYLE: &str = "style";

impl Found {
    pub fn add(
        &mut self,
        start: usize,
        end: usize,
        kind: &'static str,
        rule: &'static str,
        message: impl Into<String>,
        suggestions: Vec<String>,
    ) {
        if start < end {
            self.list.push(Raw {
                start,
                end,
                message: message.into(),
                kind,
                suggestions,
                rule,
            });
        }
    }

    fn finish(mut self, src: &str) -> Vec<Issue> {
        let utf16 = utf16_positions(src);
        self.list
            .sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
        let mut kept: Vec<Raw> = Vec::new();
        for r in self.list {
            // One issue per place: the first found wins, and nothing is
            // reported inside another issue (except inside a long sentence).
            let clash = kept.iter().any(|k| {
                k.rule != "long_sentence"
                    && r.rule != "long_sentence"
                    && r.start < k.end
                    && k.start < r.end
            });
            if !clash {
                kept.push(r);
            }
        }
        kept.into_iter()
            .map(|r| Issue {
                from: utf16[r.start],
                to: utf16[r.end],
                message: r.message,
                kind: r.kind,
                suggestions: r.suggestions,
                rule: r.rule.to_string(),
            })
            .collect()
    }
}

/// The UTF-16 position of each byte position that starts a character.
pub(crate) fn utf16_positions(src: &str) -> Vec<usize> {
    let mut utf16 = vec![0; src.len() + 1];
    let mut at = 0;
    for (i, c) in src.char_indices() {
        utf16[i] = at;
        at += c.len_utf16();
    }
    utf16[src.len()] = at;
    utf16
}

/// `s` with the capitalisation of `like`: "Could have" for "Could of".
pub(crate) fn case_like(like: &str, s: &str) -> String {
    let mut lc = like.chars();
    let first_upper = lc.next().is_some_and(char::is_uppercase);
    let all_upper = like.chars().filter(|c| c.is_alphabetic()).count() > 1
        && like
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(char::is_uppercase);
    if all_upper {
        return s.to_uppercase();
    }
    if first_upper {
        return capitalize(s);
    }
    s.to_string()
}

pub(crate) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

// ---------------------------------------------------------------------------
// Phrases: word patterns with a replacement

/// A pattern of words, such as "could|would|should of" with the
/// replacement "$1 have". In patterns, `a|b` is either word, `x*` a word
/// starting with x, `*` any word, and a final `$` means the phrase must end
/// there (punctuation or the end of the sentence follows), and a final
/// `!x|y` that the next word is not x or y. `^` before the first word: only
/// at the start of a sentence. In replacements, `$n` is the
/// n-th word as written, and `|` separates alternatives. An empty
/// replacement gives the message without a fix.
pub(crate) struct Phrase {
    pub pat: &'static str,
    pub rep: &'static str,
    pub kind: &'static str,
    pub rule: &'static str,
    pub msg: &'static str,
}

pub(crate) struct Phrases {
    by_first: HashMap<String, Vec<usize>>,
    prefixed: Vec<usize>,
    list: &'static [Phrase],
}

impl Phrases {
    pub fn new(list: &'static [Phrase]) -> Self {
        let mut by_first: HashMap<String, Vec<usize>> = HashMap::new();
        let mut prefixed = Vec::new();
        for (i, p) in list.iter().enumerate() {
            let first = p
                .pat
                .trim_start_matches('^')
                .split(' ')
                .next()
                .unwrap_or("");
            if first.contains('*') {
                prefixed.push(i);
            } else {
                for alt in first.split('|') {
                    by_first.entry(alt.to_string()).or_default().push(i);
                }
            }
        }
        Phrases {
            by_first,
            prefixed,
            list,
        }
    }

    pub fn check(&self, t: &Text, out: &mut Found) {
        for w in 0..t.words.len() {
            let mut cands: Vec<usize> = self.prefixed.clone();
            if let Some(v) = self.by_first.get(&t.words[w].lower) {
                cands.extend(v);
            }
            for i in cands {
                let p = &self.list[i];
                if let Some(n) = match_phrase(t, w, p.pat) {
                    let words: Vec<&str> = (w..w + n).map(|k| t.words[k].text).collect();
                    let suggestions = if p.rep.is_empty() {
                        Vec::new()
                    } else {
                        p.rep
                            .split('|')
                            .map(|r| {
                                let mut s = r.to_string();
                                for (k, word) in words.iter().enumerate().rev() {
                                    s = s.replace(&format!("${}", k + 1), word);
                                }
                                let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
                                // "Could of" → "Could have"; "Their is" → "There is".
                                if words[0].chars().next().is_some_and(char::is_uppercase) {
                                    capitalize(&s)
                                } else {
                                    s
                                }
                            })
                            .collect()
                    };
                    out.add(
                        t.words[w].start,
                        t.words[w + n - 1].end,
                        p.kind,
                        p.rule,
                        p.msg,
                        suggestions,
                    );
                }
            }
        }
    }
}

/// How many words of the pattern match from word `w`.
fn match_phrase(t: &Text, w: usize, pat: &str) -> Option<usize> {
    let (pat, at_start) = match pat.strip_prefix('^') {
        Some(p) => (p, true),
        None => (pat, false),
    };
    if at_start && !t.words[w].first {
        return None;
    }
    let (pat, at_end) = match pat.strip_suffix(" $") {
        Some(p) => (p, true),
        None => (pat, false),
    };
    let (pat, not_next) = match pat.rsplit_once(" !") {
        Some((p, n)) => (p, Some(n)),
        None => (pat, None),
    };
    let elems: Vec<&str> = pat.split(' ').collect();
    for (k, e) in elems.iter().enumerate() {
        let word = if k == 0 {
            t.words.get(w)?
        } else {
            t.next(w, k)?
        };
        if word.kind == Tk::Object || (k > 0 && word.sentence != t.words[w].sentence) {
            return None;
        }
        let ok = e.split('|').any(|alt| {
            if alt == "*" {
                true
            } else if let Some(prefix) = alt.strip_suffix('*') {
                word.lower.starts_with(prefix)
            } else {
                word.lower == alt
            }
        });
        if !ok {
            return None;
        }
    }
    let n = elems.len();
    if at_end && !t.ends_phrase(w + n - 1) {
        return None;
    }
    if let Some(not) = not_next
        && t.next(w, n)
            .is_some_and(|x| not.split('|').any(|a| a == x.lower))
    {
        return None;
    }
    Some(n)
}

// ---------------------------------------------------------------------------
// Rules for both languages

fn common(t: &Text, out: &mut Found) {
    spacing(t, out);
    doubled_punctuation(t, out);
    brackets(t, out);
    repeated_words(t, out);
    sentence_capitals(t, out);
    long_sentences(t, out);
}

fn spacing(t: &Text, out: &mut Found) {
    let tk = &t.tokens;
    let n = tk.len();
    for i in 0..n {
        let tok = &tk[i];
        let prev = i.checked_sub(1).map(|j| &tk[j]);
        let next = tk.get(i + 1);
        let after_next = tk.get(i + 2);
        let wordish = |x: Option<&Token>| {
            x.is_some_and(|x| matches!(x.kind, Tk::Word | Tk::Number | Tk::Object))
        };
        if tok.kind == Tk::Space && !tok.text.contains(['\n', '\t']) {
            // Two spaces between words.
            if tok.text.chars().filter(|c| *c == ' ').count() >= 2 && i > 0 && i + 1 < n {
                out.add(
                    tok.start,
                    tok.end,
                    STYLE,
                    "spaces",
                    "Two spaces",
                    vec![" ".into()],
                );
                continue;
            }
            // A space before a comma or full stop.
            if let Some(p) = next.filter(|p| p.kind == Tk::Punct)
                && matches!(p.text, "," | "." | ";" | ":" | "!" | "?" | ")" | "]")
                && (wordish(prev) || prev.is_some_and(|p| matches!(p.text, ")" | "\"" | "”")))
            {
                let ellipsis = p.text == "." && t.src[p.start..].starts_with("..");
                // "a . at the start of the name": a dot, written about.
                let literal = p.text == "."
                    && after_next.is_some_and(|a| a.kind == Tk::Space)
                    && tk
                        .get(i + 3)
                        .is_some_and(|x| x.text.starts_with(char::is_lowercase));
                // ".5", ".NET", "1 : 2"
                let glued = after_next.is_some_and(|a| a.kind != Tk::Space && a.kind != Tk::Punct);
                let ratio = p.text == ":"
                    && prev.is_some_and(|x| x.kind == Tk::Number)
                    && tk.get(i + 3).is_some_and(|x| x.kind == Tk::Number);
                // French-style and some Danish "!"/"?" spacing is left alone.
                if !ellipsis && !glued && !ratio && !literal && !matches!(p.text, "!" | "?") {
                    out.add(
                        tok.start,
                        p.end,
                        GRAMMAR,
                        "space_before_punctuation",
                        format!("No space before “{}”", p.text),
                        vec![p.text.to_string()],
                    );
                }
            }
        }
        if tok.kind == Tk::Punct {
            // "( text"
            if matches!(tok.text, "(" | "[")
                && next.is_some_and(|s| s.kind == Tk::Space && s.text == " ")
                && wordish(after_next)
            {
                out.add(
                    tok.start,
                    next.unwrap().end,
                    GRAMMAR,
                    "space_after_bracket",
                    "No space after an opening bracket",
                    vec![tok.text.to_string()],
                );
            }
            // "word,word" and "word;word"
            if matches!(tok.text, "," | ";")
                && (wordish(prev) || prev.is_some_and(|p| p.text == ")"))
                && let Some(w) = next.filter(|w| w.kind == Tk::Word)
                && w.text.chars().next().is_some_and(char::is_alphabetic)
                && !(prev.is_some_and(|p| p.kind == Tk::Number)
                    && w.text.starts_with(char::is_numeric))
            {
                let chunk = t.chunk_before(i + 1);
                if !chunk.contains(['/', '@', '=', '\\', '_']) && !chunk.contains("://") {
                    out.add(
                        tok.start,
                        w.end,
                        GRAMMAR,
                        "space_after_punctuation",
                        format!("Add a space after “{}”", tok.text),
                        vec![format!("{} {}", tok.text, w.text)],
                    );
                }
            }
            // "end.Start" (but not file.docx, www.site.dk, U.S.A.)
            if tok.text == "."
                && let (Some(a), Some(b)) = (prev, next)
                && a.kind == Tk::Word
                && b.kind == Tk::Word
                && a.text.chars().count() >= 2
                && a.text
                    .chars()
                    .all(|c| c.is_alphabetic() && c.is_lowercase())
                && b.text.chars().count() >= 3
                && b.text.chars().next().is_some_and(char::is_uppercase)
                && b.text.chars().skip(1).all(char::is_lowercase)
                && i >= 2
                && tk[i - 2].kind == Tk::Space
                && tk
                    .get(i + 2)
                    .is_none_or(|x| x.kind == Tk::Space || x.kind == Tk::Punct)
                && !t.is_abbrev(i)
            {
                out.add(
                    tok.start,
                    b.end,
                    GRAMMAR,
                    "space_after_punctuation",
                    "Add a space after the full stop",
                    vec![format!(". {}", b.text)],
                );
            }
        }
    }
}

fn doubled_punctuation(t: &Text, out: &mut Found) {
    let tk = &t.tokens;
    for i in 0..tk.len().saturating_sub(1) {
        let (a, b) = (&tk[i], &tk[i + 1]);
        if a.kind != Tk::Punct || b.kind != Tk::Punct {
            continue;
        }
        let third = tk.get(i + 2).map(|x| x.text);
        let before = i.checked_sub(1).map(|j| tk[j].text);
        let fix = match (a.text, b.text) {
            (",", ",") | (";", ";") => Some((GRAMMAR, a.text)),
            (",", ".") => Some((GRAMMAR, ".")),
            // "0..9" is a range.
            (".", ".")
                if third != Some(".")
                    && before != Some(".")
                    && !(i > 0
                        && tk[i - 1].kind != Tk::Space
                        && tk
                            .get(i + 2)
                            .is_some_and(|x| matches!(x.kind, Tk::Word | Tk::Number))) =>
            {
                // "etc.." → "etc."
                Some((GRAMMAR, "."))
            }
            ("!", "!") | ("?", "?") if third != Some(b.text) && before != Some(a.text) => {
                Some((STYLE, a.text))
            }
            _ => None,
        };
        if let Some((kind, keep)) = fix {
            out.add(
                a.start,
                b.end,
                kind,
                "doubled_punctuation",
                "Two punctuation marks",
                vec![keep.to_string()],
            );
        }
    }
}

fn brackets(t: &Text, out: &mut Found) {
    let tk = &t.tokens;
    // "a) first, b) second" and "1) …": labels, so pairs can't be told apart.
    let labels = (1..tk.len()).any(|i| {
        tk[i].text == ")"
            && matches!(tk[i - 1].kind, Tk::Word | Tk::Number)
            && tk[i - 1].text.chars().count() <= 3
            && (i == 1 || tk[i - 2].kind == Tk::Space)
            && !tk[..i - 1].iter().rev().take(3).any(|x| x.text == "(")
    });
    if labels {
        return;
    }
    let mut open: Vec<usize> = Vec::new();
    for i in 0..tk.len() {
        match tk[i].text {
            "(" | "[" => open.push(i),
            ")" | "]" => {
                let want = if tk[i].text == ")" { "(" } else { "[" };
                if open.last().is_some_and(|&o| tk[o].text == want) {
                    open.pop();
                    continue;
                }
                // "a) first, b) second", ":)", "1)"
                let label = i >= 1
                    && matches!(tk[i - 1].kind, Tk::Word | Tk::Number)
                    && tk[i - 1].text.chars().count() <= 3
                    && (i == 1 || tk[i - 2].kind == Tk::Space);
                let smiley = i >= 1 && matches!(tk[i - 1].text, ":" | ";" | "-");
                if !label && !smiley && open.is_empty() {
                    out.add(
                        tk[i].start,
                        tk[i].end,
                        GRAMMAR,
                        "brackets",
                        format!("This “{}” has no opening bracket", tk[i].text),
                        Vec::new(),
                    );
                }
            }
            _ => {}
        }
    }
    for o in open {
        out.add(
            tk[o].start,
            tk[o].end,
            GRAMMAR,
            "brackets",
            format!("This “{}” is not closed", tk[o].text),
            Vec::new(),
        );
    }
}

fn repeated_words(t: &Text, out: &mut Found) {
    for w in 1..t.words.len() {
        let (a, b) = (&t.words[w - 1], &t.words[w]);
        if !b.joined || a.kind != Tk::Word || b.kind != Tk::Word || a.lower != b.lower {
            continue;
        }
        // "Click To to choose": a name or label, then the word.
        if a.text != b.text && !a.first {
            continue;
        }
        let allowed: &[&str] = match t.lang {
            // "had had", "that that", "what it is is"
            Lang::En => &[
                "had", "that", "is", "bye", "very", "so", "no", "yes", "ha", "really", "on", "in",
            ],
            // "det det handler om", "den mand der der står", "som som"
            Lang::Da => &["det", "der", "den", "som", "meget", "ja", "nej", "ha"],
        };
        if allowed.contains(&a.lower.as_str()) || a.text.chars().count() == 1 && a.lower != "a" {
            // "is is" only after "what it": "what it is is clear".
            let it = w >= 2 && matches!(t.words[w - 2].lower.as_str(), "it" | "what" | "that");
            if a.lower != "is" || it {
                continue;
            }
        }
        out.add(
            a.start,
            b.end,
            GRAMMAR,
            "repeated_word",
            format!("“{}” twice", b.text),
            vec![a.text.to_string()],
        );
    }
}

fn sentence_capitals(t: &Text, out: &mut Found) {
    for r in t.sentences.iter().skip(1) {
        let Some(w) = t.words.get(r.start) else {
            continue;
        };
        if w.kind != Tk::Word {
            continue;
        }
        // Only after a full stop, question mark or exclamation mark.
        let mut j = w.tok;
        let mut ended = false;
        while j > 0 {
            j -= 1;
            match t.tokens[j].kind {
                Tk::Space if t.tokens[j].text.contains('\n') => break,
                Tk::Space => continue,
                Tk::Punct if matches!(t.tokens[j].text, "." | "!" | "?") => {
                    ended = true;
                    break;
                }
                Tk::Punct if matches!(t.tokens[j].text, ")" | "\"" | "”" | "’" | "»") => {
                    continue;
                }
                _ => break,
            }
        }
        let mut chars = w.text.chars();
        let first = chars.next().unwrap_or(' ');
        if !ended
            || !first.is_lowercase()
            || w.text.chars().count() < 2
            || w.text
                .chars()
                .any(|c| c.is_uppercase() || c.is_numeric() || c == '_' || c == '-')
            || t.tokens
                .get(w.tok + 1)
                .is_some_and(|x| matches!(x.text, "." | "(" | "=" | ":" | "/"))
        {
            continue;
        }
        // Units, variables and the like: "mm", "e.g.", "pH" (has a capital), "km".
        if matches!(
            w.lower.as_str(),
            "mm" | "cm" | "km" | "kg" | "mg" | "ml" | "ms" | "nm" | "vs" | "etc"
        ) {
            continue;
        }
        out.add(
            w.start,
            w.end,
            GRAMMAR,
            "sentence_capital",
            "A sentence starts with a capital letter",
            vec![capitalize(w.text)],
        );
    }
}

fn long_sentences(t: &Text, out: &mut Found) {
    let limit = 50;
    for r in &t.sentences {
        let n = r.len();
        if n > limit {
            let (a, b) = (&t.words[r.start], &t.words[r.end - 1]);
            out.add(
                a.start,
                b.end,
                STYLE,
                "long_sentence",
                format!("Long sentence ({n} words). Consider splitting it."),
                Vec::new(),
            );
        }
    }
}

#[cfg(test)]
mod tests;
