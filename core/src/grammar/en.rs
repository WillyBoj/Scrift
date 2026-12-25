//! English rules.

use std::sync::OnceLock;

use super::{Found, GRAMMAR, Phrase, Phrases, STYLE, Text, Tk, capitalize, case_like};

pub(crate) fn check(t: &Text, out: &mut Found) {
    static PHRASES: OnceLock<Phrases> = OnceLock::new();
    PHRASES
        .get_or_init(|| Phrases::new(PHRASE_LIST))
        .check(t, out);
    articles(t, out);
    agreement(t, out);
    modals(t, out);
    perfect(t, out);
    do_support(t, out);
    comparatives(t, out);
    number_agreement(t, out);
    pronoun_i(t, out);
    proper_capitals(t, out);
    abbreviations(t, out);
    intro_commas(t, out);
    clause_commas(t, out);
    however(t, out);
    but_comma(t, out);
    super::en_mixed::check(t, out);
}

// ---------------------------------------------------------------------------
// Phrases

const fn g(pat: &'static str, rep: &'static str, msg: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: GRAMMAR,
        rule: "en.phrase",
        msg,
    }
}
const fn s(pat: &'static str, rep: &'static str, msg: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: STYLE,
        rule: "en.wordy",
        msg,
    }
}
const fn r(pat: &'static str, rep: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: STYLE,
        rule: "en.redundant",
        msg: "Says the same thing twice",
    }
}

const PHRASE_LIST: &[Phrase] = &[
    // Mix-ups
    g(
        "could|would|should|must|might of !course",
        "$1 have",
        "Use “have” here, not “of”",
    ),
    g(
        "could|would|should|must|might|may not of",
        "$1 $2 have",
        "Use “have” here, not “of”",
    ),
    g(
        "their is|are|was|were|will",
        "there $2",
        "“There” is used here, not “their”",
    ),
    g(
        "there own",
        "their own",
        "“Their” (belonging to them) is used here",
    ),
    g(
        "they're own",
        "their own",
        "“Their” (belonging to them) is used here",
    ),
    g(
        "it's own",
        "its own",
        "“Its” (belonging to it) has no apostrophe",
    ),
    g(
        "its a|an|been|not|also|just",
        "it's $2|it is $2",
        "“It’s” (it is) is used here",
    ),
    g(
        "your welcome|going|doing|being|not|able|sure",
        "you're $2",
        "“You’re” (you are) is used here",
    ),
    g(
        "more|less|rather|better|worse|greater|larger|smaller|higher|lower|fewer|other|faster|slower|longer|shorter|bigger|easier|harder|older|younger|earlier|later then",
        "$1 than",
        "Comparisons use “than”",
    ),
    g(
        "to|will|could|would|might|may|can loose",
        "$1 lose",
        "“Lose” is the verb; “loose” means not tight",
    ),
    g("affect on", "effect on", "The noun is “effect”"),
    g("accept for", "except for", "“Except” means apart from"),
    g("weather or not", "whether or not", "“Whether” is used here"),
    g("to advice", "to advise", "The verb is “advise”"),
    g(
        "an|my|some|your|his|her|their|our|good advise",
        "$1 advice",
        "The noun is “advice”",
    ),
    g("alot", "a lot", "Written as two words"),
    g("aswell", "as well", "Written as two words"),
    g("atleast", "at least", "Written as two words"),
    g("infact", "in fact", "Written as two words"),
    g("incase", "in case", "Written as two words"),
    g("inorder", "in order", "Written as two words"),
    g("eachother", "each other", "Written as two words"),
    g("noone", "no one", "Written as two words"),
    g("upto", "up to", "Written as two words"),
    g("everytime", "every time", "Written as two words"),
    g("thankyou", "thank you", "Written as two words"),
    g("for awhile", "for a while", "After “for”, write “a while”"),
    g(
        "everyday $",
        "every day",
        "“Everyday” is an adjective (everyday life); here it is “every day”",
    ),
    g(
        "each others",
        "each other's|each other",
        "Write “each other’s” or “each other”",
    ),
    g("irregardless", "regardless", "The word is “regardless”"),
    g("anyways", "anyway", "Write “anyway”"),
    g("supposably", "supposedly", "The word is “supposedly”"),
    g("per say", "per se", "The Latin phrase is “per se”"),
    g(
        "for all intensive purposes",
        "for all intents and purposes",
        "The phrase is “for all intents and purposes”",
    ),
    g(
        "is|are|was|were|am suppose to",
        "$1 supposed to",
        "Write “supposed to”",
    ),
    g("is|are|was|were|am use to", "$1 used to", "Write “used to”"),
    g(
        "between you and i",
        "between you and me",
        "After “between”, use “me”",
    ),
    g(
        "these|those kind|type|sort of",
        "this $2 of|these $2s of",
        "“These” needs a plural: “these kinds of”, or “this kind of”",
    ),
    g(
        "the reason is because",
        "the reason is that",
        "Write “the reason is that”",
    ),
    g(
        "there is many|several|numerous|multiple|various|two|three|four|five|six|seven|eight|nine|ten",
        "there are $3",
        "The verb agrees with the plural that follows",
    ),
    g(
        "there was many|several|numerous|multiple|various|two|three|four|five|six|seven|eight|nine|ten",
        "there were $3",
        "The verb agrees with the plural that follows",
    ),
    g(
        "there's many|several|numerous|multiple|various|two|three|four|five|six|seven|eight|nine|ten",
        "there are $2",
        "The verb agrees with the plural that follows",
    ),
    g("an other", "another", "Written as one word"),
    g("informations", "information", "“Information” has no plural"),
    g("evidences", "evidence", "“Evidence” usually has no plural"),
    g("knowledges", "knowledge", "“Knowledge” has no plural"),
    g("feedbacks", "feedback", "“Feedback” has no plural"),
    g("equipments", "equipment", "“Equipment” has no plural"),
    g("softwares", "software", "“Software” has no plural"),
    g(
        "researches show|showed|have|suggest|indicate",
        "research $2|studies $2",
        "“Research” usually has no plural",
    ),
    g("advices", "advice", "“Advice” has no plural"),
    // Common slips for Danish and other non-native writers
    g(
        "in the same time",
        "at the same time",
        "The phrase is “at the same time”",
    ),
    g("in the end of", "at the end of", "Use “at the end of”"),
    g(
        "in the beginning of",
        "at the beginning of",
        "Use “at the beginning of”",
    ),
    g(
        "discuss|discussed|discusses|discussing about",
        "$1",
        "“Discuss” takes no “about”",
    ),
    g(
        "explain|explained|explains me|us",
        "$1 to $2",
        "Explain something to someone",
    ),
    g(
        "depend|depends|depended|depending of",
        "$1 on",
        "The phrase is “depend on”",
    ),
    g(
        "since one|two|three|four|five|six|seven|eight|nine|ten|many|several years|months|weeks|days",
        "for $2 $3",
        "For a length of time, use “for”",
    ),
    g(
        "make|makes|made|making a research",
        "$1 research|do research",
        "One does research",
    ),
    g(
        "according to me",
        "in my opinion|in my view",
        "Write “in my opinion”",
    ),
    // Wordy phrases
    s("in order to", "to", "Wordy: “to” is enough"),
    s("due to the fact that", "because|since", "Wordy"),
    s("owing to the fact that", "because|since", "Wordy"),
    s("in spite of the fact that", "although|even though", "Wordy"),
    s("despite the fact that", "although|even though", "Wordy"),
    s("in light of the fact that", "because|since", "Wordy"),
    s("at this point in time", "now|currently", "Wordy"),
    s("at the present time", "now|currently", "Wordy"),
    s("in the event that", "if", "Wordy"),
    s("a large number of", "many", "Wordy"),
    s("a great number of", "many", "Wordy"),
    s("a small number of", "a few", "Wordy"),
    s("in the near future", "soon", "Wordy"),
    s("prior to", "before", "Wordy"),
    s("subsequent to", "after", "Wordy"),
    s("has the ability to", "can", "Wordy"),
    s("have the ability to", "can", "Wordy"),
    s("for the purpose of", "for|to", "Wordy"),
    s("each and every", "every|each", "Wordy"),
    s("first and foremost", "first", "Wordy"),
    s(
        "it is important to note that",
        "",
        "Wordy: often the sentence is as clear without it",
    ),
    s(
        "it should be noted that",
        "",
        "Wordy: often the sentence is as clear without it",
    ),
    s(
        "in regards to",
        "regarding|with regard to",
        "Write “regarding” or “with regard to”",
    ),
    s(
        "with regards to",
        "regarding|with regard to",
        "Write “regarding” or “with regard to”",
    ),
    s("based off of|on", "based on", "Write “based on”"),
    s("based off", "based on", "Write “based on”"),
    s(
        "is comprised of",
        "comprises|is composed of",
        "Write “comprises” or “is composed of”",
    ),
    s(
        "are comprised of",
        "comprise|are composed of",
        "Write “comprise” or “are composed of”",
    ),
    s(
        "amount of people|participants|students|patients|studies|papers|articles|items|cases|errors|mistakes|questions|respondents|samples|observations|children|users|words|pages",
        "number of $3",
        "For things you can count, use “number”",
    ),
    s(
        "less people|participants|students|patients|studies|papers|articles|items|cases|errors|mistakes|questions|respondents|samples|observations|children|users|words|pages",
        "fewer $2",
        "For things you can count, use “fewer”",
    ),
    s("utilize|utilise", "use", "“Use” is simpler"),
    s("utilizes|utilises", "uses", "“Use” is simpler"),
    s("utilized|utilised", "used", "“Use” is simpler"),
    s("utilizing|utilising", "using", "“Use” is simpler"),
    s("utilization|utilisation", "use", "“Use” is simpler"),
    s(
        "more|most optimal",
        "optimal|better",
        "“Optimal” already means the best",
    ),
    s("very unique", "unique", "“Unique” cannot be graded"),
    // Says the same thing twice
    r("revert|reverts|reverted|reverting back", "$1"),
    r("return|returns|returned|returning back", "$1"),
    r("repeat|repeats|repeated|repeating again", "$1"),
    r("combine|combines|combined|combining together", "$1"),
    r("join|joins|joined|joining together", "$1"),
    r("merge|merges|merged|merging together", "$1"),
    r(
        "collaborate|collaborates|collaborated|collaborating together",
        "$1",
    ),
    r("cooperate|cooperates|cooperated|cooperating together", "$1"),
    r("connect|connects|connected|connecting together", "$1"),
    r("still remains|remain|remained", "$2"),
    r("end result|results", "$2"),
    r("final outcome|outcomes", "$2"),
    r("future plans", "plans"),
    r("past history", "history"),
    r("basic fundamentals", "fundamentals|basics"),
    r("close proximity", "proximity"),
    r("true|actual fact", "fact"),
    r("new innovation|innovations", "$2"),
    r("advance planning", "planning"),
    r("general consensus", "consensus"),
    r("consensus of opinion", "consensus"),
    r("mutual cooperation", "cooperation"),
    r("absolutely essential", "essential"),
    r("completely eliminate|eliminates|eliminated", "$2"),
    r("free gift", "gift"),
    r("unexpected surprise", "surprise"),
    r("added bonus", "bonus"),
];

// ---------------------------------------------------------------------------
// a / an

/// Words that start with a vowel letter but a consonant sound ("a university").
const A_BEFORE_VOWEL: &[&str] = &[
    "uni", "use", "usa", "usu", "uter", "uti", "ura", "ure", "uri", "uro", "eu", "ewe", "ubiq",
    "ukr", "ukulele", "unanim", "uganda", "unix", "usb", "utop", "uvula", "ouija", "uk",
];
/// ... except these ("an unimportant").
const AN_BEFORE_UNI: &[&str] = &["unim", "unin", "unid", "unil", "unif"];
/// Words that start with h but a vowel sound ("an hour").
const AN_BEFORE_H: &[&str] = &["honest", "honor", "honour", "hour", "heir"];
/// Letters whose names start with a vowel sound (an F, an MRI).
const AN_LETTERS: &str = "aefhilmnorsx";

/// "a" or "an" before `w`, or None when unsure.
fn article_for(w: &str) -> Option<&'static str> {
    // "X-ray", "T-test", "UV-light": the part before the hyphen decides.
    if let Some((head, _)) = w.split_once('-')
        && !head.is_empty()
        && (head.chars().count() == 1 || head.chars().all(char::is_uppercase))
    {
        return article_for(head);
    }
    let lower = w.to_lowercase();
    let first = lower.chars().next()?;
    if first.is_ascii_digit() {
        let digits: String = w.chars().filter(|c| c.is_ascii_digit()).collect();
        let n = digits.len();
        let an = digits.starts_with('8')
            || ((digits.starts_with("11") || digits.starts_with("18")) && n % 3 == 2);
        return Some(if an { "an" } else { "a" });
    }
    if !first.is_alphabetic() {
        return None;
    }
    let letters: Vec<char> = w.chars().filter(|c| c.is_alphabetic()).collect();
    let all_caps = letters.len() >= 2 && letters.iter().all(|c| c.is_uppercase());
    let vowel = |c: &char| "AEIOU".contains(*c);
    // MAC, RAM, LAN, SUV: three capitals said either as a word or as letters.
    if all_caps
        && letters.len() == 3
        && !vowel(&letters[0])
        && vowel(&letters[1])
        && !vowel(&letters[2])
    {
        return None;
    }
    // UPnP, PhD-like names that start with two capitals: said as letters.
    let two_caps = letters.len() >= 2 && letters[0].is_uppercase() && letters[1].is_uppercase();
    if letters.len() == 1
        || (two_caps && !all_caps)
        || (all_caps && (letters.len() <= 3 || !letters.iter().any(vowel)))
    {
        // Said letter by letter: an MRI, a PDF, an x.
        return Some(if AN_LETTERS.contains(first) {
            "an"
        } else {
            "a"
        });
    }
    if all_caps {
        // NASA, UNESCO: said as a word; can't tell.
        return None;
    }
    if (lower.starts_with("one") && !lower.starts_with("oner") && !lower.starts_with("oneir"))
        || lower == "once"
    {
        return Some("a");
    }
    if "aeiou".contains(first) {
        if lower.starts_with("uni") && AN_BEFORE_UNI.iter().any(|p| lower.starts_with(p)) {
            return Some("an");
        }
        if A_BEFORE_VOWEL.iter().any(|p| lower.starts_with(p)) {
            return Some("a");
        }
        return Some("an");
    }
    if first == 'h' {
        if AN_BEFORE_H.iter().any(|p| lower.starts_with(p)) {
            return Some("an");
        }
        // "an historic" is also used; leave h-words alone otherwise.
        if lower.starts_with("hist") || lower.starts_with("herb") || lower.starts_with("hotel") {
            return None;
        }
    }
    Some("a")
}

/// Words that never follow the article "a": there "a" is something else
/// (a label, a variable).
const NOT_AFTER_ARTICLE: &[&str] = &[
    "and", "or", "is", "are", "in", "on", "at", "of", "as", "if", "it", "its", "into", "an", "a",
    "also", "either", "else", "upon", "unless", "until", "under", "over", "after", "above",
    "about", "is", "was", "were", "and/or", "e.g", "i.e", "etc",
];

fn articles(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let art = &t.words[w];
        if art.lower != "a" && art.lower != "an" {
            continue;
        }
        // "Vitamin A", "Part A": a capital A in the sentence is a name.
        if art.text == "A" && !art.first {
            continue;
        }
        let Some(next) = t.next(w, 1) else { continue };
        if next.kind == Tk::Object || NOT_AFTER_ARTICLE.contains(&next.lower.as_str()) {
            continue;
        }
        // "a-priori", "a/b", "a = 1"
        if t.after(w).is_some_and(|x| x.kind != Tk::Space) {
            continue;
        }
        let Some(want) = article_for(next.text) else {
            continue;
        };
        if want != art.lower {
            out.add(
                art.start,
                art.end,
                GRAMMAR,
                "en.a_an",
                if want == "an" {
                    format!("Use “an” before a vowel sound: “an {}”", next.text)
                } else {
                    format!("Use “a” before a consonant sound: “a {}”", next.text)
                },
                vec![case_like(art.text, want)],
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Subject and verb

/// Words before a pronoun that make it an object or a question ("make it
/// have", "does he have", "and they are").
const NOT_SUBJECT_AFTER: &[&str] = &[
    "and",
    "or",
    "nor",
    "make",
    "makes",
    "made",
    "making",
    "let",
    "lets",
    "letting",
    "help",
    "helps",
    "helped",
    "helping",
    "see",
    "sees",
    "saw",
    "seen",
    "watch",
    "watched",
    "hear",
    "heard",
    "have",
    "has",
    "had",
    "do",
    "does",
    "did",
    "will",
    "would",
    "can",
    "could",
    "should",
    "may",
    "might",
    "must",
    "shall",
    "to",
    "why",
    "how",
    "where",
    "when",
    "what",
    "which",
    "who",
    "whether",
    "if",
    "though",
    "as",
    "unless",
    "wish",
    "that",
    "than",
    "is",
    "are",
    "was",
    "were",
    "am",
    "doesn't",
    "don't",
    "didn't",
    "won't",
    "wouldn't",
    "can't",
    "couldn't",
    "shouldn't",
    "isn't",
    "aren't",
    "wasn't",
    "weren't",
    "hasn't",
    "haven't",
    "hadn't",
    "suppose",
    "lest",
    "insist",
    "insisted",
    "require",
    "required",
    "demand",
    "recommend",
    "suggest",
    "suggested",
    "important",
    "essential",
];

fn agreement(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let subj = &t.words[w];
        let group = match subj.lower.as_str() {
            "he" | "she" | "it" => 3,
            "i" if subj.text == "I" => 1,
            "we" | "they" | "you" => 2,
            _ => continue,
        };
        let Some(verb) = t.next(w, 1) else { continue };
        if verb.sentence != subj.sentence {
            continue;
        }
        if let Some(p) = t.prev(w)
            && NOT_SUBJECT_AFTER.contains(&p.lower.as_str())
        {
            continue;
        }
        let fix = match (group, verb.lower.as_str()) {
            (3, "have") => "has",
            (3, "do") => "does",
            (3, "don't") => "doesn't",
            (3, "are") => "is",
            (3, "am") => "is",
            (3, "aren't") => "isn't",
            (3, "haven't") => "hasn't",
            (1, "is") | (1, "are") => "am",
            (1, "has") => "have",
            (1, "does") => "do",
            (1, "doesn't") => "don't",
            (1, "hasn't") => "haven't",
            (2, "is") | (2, "am") => "are",
            (2, "was") => "were",
            (2, "has") => "have",
            (2, "does") => "do",
            (2, "doesn't") => "don't",
            (2, "isn't") => "aren't",
            (2, "wasn't") => "weren't",
            (2, "hasn't") => "haven't",
            _ => continue,
        };
        // "it" as an object: "we found it are" never happens, but
        // "I think it do" doesn't either; keep "it" only at a clause start.
        if subj.lower == "it" && t.prev(w).is_some() && !subj.first {
            let p = t.prev(w).map(|p| p.lower.as_str()).unwrap_or("");
            if !matches!(
                p,
                "because"
                    | "but"
                    | "so"
                    | "since"
                    | "while"
                    | "although"
                    | "though"
                    | "when"
                    | "and"
                    | "then"
                    | "now"
            ) {
                continue;
            }
        }
        out.add(
            verb.start,
            verb.end,
            GRAMMAR,
            "en.agreement",
            format!("After “{}”, use “{}”", subj.text, fix),
            vec![case_like(verb.text, fix)],
        );
    }
}

const MODALS: &[&str] = &[
    "can",
    "could",
    "will",
    "would",
    "shall",
    "should",
    "may",
    "might",
    "must",
    "cannot",
    "can't",
    "won't",
    "wouldn't",
    "couldn't",
    "shouldn't",
    "mustn't",
    "mightn't",
];
/// Words before a modal that make it a noun ("the will", "a can").
const MODAL_AS_NOUN: &[&str] = &[
    "the",
    "a",
    "an",
    "his",
    "her",
    "their",
    "its",
    "our",
    "my",
    "your",
    "free",
    "good",
    "own",
    "last",
    "political",
    "this",
    "that",
    "of",
    "tin",
    "trash",
    "watering",
];
/// -s forms after a modal or "doesn't": the base form.
const S_FORMS: &[(&str, &str)] = &[
    ("has", "have"),
    ("does", "do"),
    ("goes", "go"),
    ("makes", "make"),
    ("gets", "get"),
    ("takes", "take"),
    ("shows", "show"),
    ("seems", "seem"),
    ("needs", "need"),
    ("gives", "give"),
    ("finds", "find"),
    ("works", "work"),
    ("uses", "use"),
    ("provides", "provide"),
    ("includes", "include"),
    ("requires", "require"),
    ("becomes", "become"),
    ("allows", "allow"),
    ("means", "mean"),
    ("knows", "know"),
    ("wants", "want"),
    ("comes", "come"),
    ("looks", "look"),
    ("helps", "help"),
    ("leads", "lead"),
    ("depends", "depend"),
    ("contains", "contain"),
    ("affects", "affect"),
    ("increases", "increase"),
    ("reduces", "reduce"),
    ("explains", "explain"),
    ("describes", "describe"),
    ("happens", "happen"),
    ("matters", "matter"),
];
/// Past forms: the base form.
const PAST: &[(&str, &str)] = &[
    ("went", "go"),
    ("came", "come"),
    ("saw", "see"),
    ("took", "take"),
    ("gave", "give"),
    ("made", "make"),
    ("got", "get"),
    ("found", "find"),
    ("thought", "think"),
    ("knew", "know"),
    ("said", "say"),
    ("told", "tell"),
    ("wrote", "write"),
    ("ran", "run"),
    ("began", "begin"),
    ("brought", "bring"),
    ("bought", "buy"),
    ("felt", "feel"),
    ("kept", "keep"),
    ("held", "hold"),
    ("meant", "mean"),
    ("ate", "eat"),
    ("did", "do"),
    ("drove", "drive"),
    ("spoke", "speak"),
    ("broke", "break"),
    ("chose", "choose"),
    ("forgot", "forget"),
    ("grew", "grow"),
    ("threw", "throw"),
    ("flew", "fly"),
    ("drew", "draw"),
    ("sang", "sing"),
    ("swam", "swim"),
    ("stole", "steal"),
    ("froze", "freeze"),
    ("understood", "understand"),
    ("taught", "teach"),
    ("caught", "catch"),
    ("sought", "seek"),
];
/// Past simple used as a participle: "have went" → "have gone".
const PARTICIPLE: &[(&str, &str)] = &[
    ("went", "gone"),
    ("came", "come"),
    ("saw", "seen"),
    ("took", "taken"),
    ("gave", "given"),
    ("ate", "eaten"),
    ("did", "done"),
    ("began", "begun"),
    ("ran", "run"),
    ("wrote", "written"),
    ("drove", "driven"),
    ("spoke", "spoken"),
    ("broke", "broken"),
    ("chose", "chosen"),
    ("forgot", "forgotten"),
    ("knew", "known"),
    ("grew", "grown"),
    ("threw", "thrown"),
    ("flew", "flown"),
    ("drew", "drawn"),
    ("sang", "sung"),
    ("swam", "swum"),
    ("stole", "stolen"),
    ("froze", "frozen"),
    ("fell", "fallen"),
    ("shook", "shaken"),
    ("hid", "hidden"),
    ("rode", "ridden"),
];

fn lookup(list: &[(&'static str, &'static str)], w: &str) -> Option<&'static str> {
    list.iter().find(|(a, _)| *a == w).map(|(_, b)| *b)
}

fn modals(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let m = &t.words[w];
        if !MODALS.contains(&m.lower.as_str()) {
            continue;
        }
        // "May", "Will": names or months in the middle of a sentence.
        if !m.first && m.text.starts_with(char::is_uppercase) {
            continue;
        }
        if t.prev(w)
            .is_some_and(|p| MODAL_AS_NOUN.contains(&p.lower.as_str()))
        {
            continue;
        }
        let Some(v) = t.next(w, 1) else { continue };
        // "Will is my friend": a name at the start of a sentence.
        if m.first
            && m.text.starts_with(char::is_uppercase)
            && matches!(
                v.lower.as_str(),
                "is" | "was" | "has" | "had" | "does" | "did"
            )
        {
            continue;
        }
        let fix: Option<&str> = match v.lower.as_str() {
            "is" | "are" | "was" | "were" | "am" => Some("be"),
            "had" => Some("have"),
            "did" => Some("do"),
            "to" if !matches!(m.lower.as_str(), "will" | "won't") => None,
            other => lookup(S_FORMS, other),
        };
        if v.lower == "to" && !matches!(m.lower.as_str(), "will" | "won't" | "shall") {
            // "must to go" → "must go"
            if let Some(after) = t.next(w, 2) {
                out.add(
                    m.start,
                    after.end,
                    GRAMMAR,
                    "en.modal",
                    format!("No “to” after “{}”", m.text),
                    vec![format!("{} {}", m.text, after.text)],
                );
            }
            continue;
        }
        if let Some(fix) = fix {
            out.add(
                v.start,
                v.end,
                GRAMMAR,
                "en.modal",
                format!("After “{}”, use the base form “{}”", m.text, fix),
                vec![case_like(v.text, fix)],
            );
        }
    }
}

const ADVERBS: &[&str] = &[
    "already", "just", "never", "ever", "not", "always", "also", "recently", "often", "since",
];

fn perfect(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let h = &t.words[w];
        let have = matches!(
            h.lower.as_str(),
            "have" | "has" | "had" | "having" | "haven't" | "hasn't" | "hadn't"
        ) || h.lower.ends_with("'ve");
        if !have {
            continue;
        }
        let mut k = 1;
        if t.next(w, 1)
            .is_some_and(|a| ADVERBS.contains(&a.lower.as_str()))
        {
            k = 2;
        }
        let Some(v) = t.next(w, k) else { continue };
        if let Some(p) = lookup(PARTICIPLE, &v.lower) {
            out.add(
                v.start,
                v.end,
                GRAMMAR,
                "en.participle",
                format!("After “{}”, use “{}”", h.text, p),
                vec![case_like(v.text, p)],
            );
        }
    }
}

fn do_support(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let d = &t.words[w];
        let negative = matches!(
            d.lower.as_str(),
            "didn't" | "doesn't" | "don't" | "didnt" | "doesnt" | "dont"
        );
        let plain = matches!(d.lower.as_str(), "did" | "does" | "do");
        if !negative && !plain {
            continue;
        }
        let mut k = 1;
        let mut neg = negative;
        if plain && t.next(w, 1).is_some_and(|n| n.lower == "not") {
            k = 2;
            neg = true;
        }
        // "Why does it", "did they": only "did not went", "didn't went" and the like.
        if !neg {
            continue;
        }
        let Some(v) = t.next(w, k) else { continue };
        let base = lookup(PAST, &v.lower).or_else(|| lookup(S_FORMS, &v.lower));
        if let Some(base) = base {
            out.add(
                v.start,
                v.end,
                GRAMMAR,
                "en.base_form",
                format!(
                    "After “{}”, use the base form “{}”",
                    t.words[w + k - 1].text,
                    base
                ),
                vec![case_like(v.text, base)],
            );
        } else if v.lower.ends_with("ed")
            && v.lower.chars().count() >= 5
            && !v.lower.ends_with("eed")
            && !matches!(v.lower.as_str(), "embed" | "shred" | "unwed")
        {
            out.add(
                v.start,
                v.end,
                GRAMMAR,
                "en.base_form",
                format!(
                    "After “{}”, use the base form of the verb",
                    t.words[w + k - 1].text
                ),
                Vec::new(),
            );
        }
    }
}

fn comparatives(t: &Text, out: &mut Found) {
    const DOUBLE: &[&str] = &[
        "better", "worse", "easier", "simpler", "harder", "best", "worst", "easiest", "simplest",
        "happier", "likelier", "bigger", "biggest",
    ];
    for w in 0..t.words.len() {
        let m = &t.words[w];
        if m.lower != "more" && m.lower != "most" {
            continue;
        }
        let Some(c) = t.next(w, 1) else { continue };
        if DOUBLE.contains(&c.lower.as_str()) {
            out.add(
                m.start,
                c.end,
                GRAMMAR,
                "en.double_comparative",
                format!("“{}” is already a comparison", c.text),
                vec![case_like(m.text, &c.lower)],
            );
        }
    }
}

/// Nouns whose singular and plural are never verbs (so "these finding are"
/// is clearly wrong, while "these result in" is fine).
const NOUNS: &[(&str, &str)] = &[
    ("finding", "findings"),
    ("method", "methods"),
    ("paper", "papers"),
    ("experiment", "experiments"),
    ("participant", "participants"),
    ("factor", "factors"),
    ("problem", "problems"),
    ("analysis", "analyses"),
    ("approach", "approaches"),
    ("thing", "things"),
    ("student", "students"),
    ("patient", "patients"),
    ("article", "articles"),
    ("author", "authors"),
    ("chapter", "chapters"),
    ("section", "sections"),
    ("variable", "variables"),
    ("parameter", "parameters"),
    ("observation", "observations"),
    ("hypothesis", "hypotheses"),
    ("criterion", "criteria"),
    ("phenomenon", "phenomena"),
    ("respondent", "respondents"),
    ("child", "children"),
    ("woman", "women"),
    ("man", "men"),
    ("person", "people"),
    ("country", "countries"),
    ("year", "years"),
    ("day", "days"),
    ("week", "weeks"),
    ("month", "months"),
    ("example", "examples"),
    ("reason", "reasons"),
    ("idea", "ideas"),
    ("difference", "differences"),
    ("aspect", "aspects"),
    ("dimension", "dimensions"),
    ("theory", "theories"),
    ("concept", "concepts"),
];
/// After a noun that follows "these" etc.: words that show the noun is not
/// a modifier ("these sample sizes" is fine).
const AFTER_NOUN: &[&str] = &[
    "is",
    "are",
    "was",
    "were",
    "have",
    "has",
    "had",
    "in",
    "of",
    "on",
    "at",
    "for",
    "with",
    "from",
    "to",
    "that",
    "which",
    "who",
    "and",
    "or",
    "but",
    "can",
    "could",
    "will",
    "would",
    "should",
    "may",
    "might",
    "must",
    "show",
    "shows",
    "showed",
    "suggest",
    "suggests",
    "indicate",
    "indicates",
    "seem",
    "seems",
    "do",
    "does",
    "did",
];

fn number_agreement(t: &Text, out: &mut Found) {
    let singular = |w: &str| NOUNS.iter().find(|(s, _)| *s == w).map(|(_, p)| *p);
    let plural = |w: &str| NOUNS.iter().find(|(_, p)| *p == w).map(|(s, _)| *s);
    for w in 0..t.words.len() {
        let d = &t.words[w];
        let Some(n) = t.next(w, 1) else { continue };
        // The noun ends the phrase or a function word follows it.
        let noun_ends = t.ends_phrase(w + 1)
            || t.next(w + 1, 1)
                .is_some_and(|a| AFTER_NOUN.contains(&a.lower.as_str()));
        if t.after(w + 1)
            .is_some_and(|x| x.text == "'" || x.text == "’")
        {
            continue; // possessive: "each students' work"
        }
        match d.lower.as_str() {
            "these" | "those" | "many" | "several" | "various" | "numerous" | "multiple"
            | "two" | "three" | "four" | "five" | "six" | "seven" | "eight" | "nine" | "ten" => {
                if let Some(p) = singular(&n.lower)
                    && noun_ends
                {
                    let fix = match d.lower.as_str() {
                        "these" => vec![
                            format!("{} {}", d.text, p),
                            case_like(d.text, &format!("this {}", n.text)),
                        ],
                        "those" => vec![
                            format!("{} {}", d.text, p),
                            case_like(d.text, &format!("that {}", n.text)),
                        ],
                        _ => vec![format!("{} {}", d.text, p)],
                    };
                    out.add(
                        d.start,
                        n.end,
                        GRAMMAR,
                        "en.number",
                        format!("“{}” needs a plural: “{}”", d.text, p),
                        fix,
                    );
                }
            }
            "this" | "each" | "every" | "a" | "an" | "one" => {
                if let Some(sg) = plural(&n.lower)
                    && (d.lower == "this" || noun_ends)
                    && n.lower != "people"
                    && n.lower != "years"
                {
                    let fix = if d.lower == "this" {
                        vec![
                            case_like(d.text, &format!("these {}", n.text)),
                            format!("{} {}", d.text, sg),
                        ]
                    } else {
                        vec![format!("{} {}", d.text, sg)]
                    };
                    out.add(
                        d.start,
                        n.end,
                        GRAMMAR,
                        "en.number",
                        format!("“{}” needs a singular: “{}”", d.text, sg),
                        fix,
                    );
                }
            }
            _ => {}
        }
        // "one of the participant"
        if d.lower == "one"
            && t.next(w, 1).is_some_and(|x| x.lower == "of")
            && t.next(w, 2).is_some_and(|x| x.lower == "the")
            && let Some(n) = t.next(w, 3)
            && let Some(p) = singular(&n.lower)
            && (t.ends_phrase(w + 3)
                || t.next(w + 3, 1)
                    .is_some_and(|a| AFTER_NOUN.contains(&a.lower.as_str())))
        {
            out.add(
                n.start,
                n.end,
                GRAMMAR,
                "en.number",
                format!("After “one of the”, use the plural “{p}”"),
                vec![case_like(n.text, p)],
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Capitals and abbreviations

fn pronoun_i(t: &Text, out: &mut Found) {
    const VERBS: &[&str] = &[
        "am", "have", "had", "was", "will", "would", "think", "believe", "can", "could", "did",
        "do", "don't", "didn't", "know", "want", "found", "feel", "also", "really", "just", "hope",
        "need", "should", "must", "may", "might", "agree", "see", "saw", "wrote", "went", "got",
        "said", "came", "felt", "made", "took", "tried", "wanted", "like", "love", "use", "used",
        "realised", "realized", "noticed", "decided", "started", "always", "never", "still",
        "usually", "often", "guess", "suppose", "mean", "meant", "remember",
    ];
    for w in 0..t.words.len() {
        let i = &t.words[w];
        let contraction = matches!(i.lower.as_str(), "i'm" | "i've" | "i'll" | "i'd");
        if !(i.text == "i" || contraction && i.text.starts_with('i')) {
            continue;
        }
        let before = t.before(w).map(|x| x.text).unwrap_or(" ");
        let after = t.after(w).map(|x| x.text).unwrap_or(" ");
        if matches!(before, "(" | "[" | "." | "-")
            || matches!(after, ")" | "." | "]" | "=" | "-" | "_")
        {
            continue;
        }
        let pronoun = contraction
            || i.first
            || t.next(w, 1)
                .is_some_and(|n| VERBS.contains(&n.lower.as_str()));
        if pronoun {
            out.add(
                i.start,
                i.end,
                GRAMMAR,
                "en.capital_i",
                "“I” is always written with a capital",
                vec![capitalize(i.text)],
            );
        }
    }
}

fn proper_capitals(t: &Text, out: &mut Found) {
    const PROPER: &[&str] = &[
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
        "january",
        "february",
        "april",
        "june",
        "july",
        "september",
        "october",
        "november",
        "december",
        "english",
        "danish",
        "german",
        "french",
        "spanish",
        "italian",
        "swedish",
        "norwegian",
        "dutch",
        "chinese",
        "japanese",
        "american",
        "british",
        "european",
        "african",
        "asian",
        "australian",
        "canadian",
        "scandinavian",
        "latin",
        "greek",
        "christian",
        "muslim",
        "islamic",
        "jewish",
        "arabic",
        "russian",
        "polish",
        "finnish",
        "icelandic",
        "indian",
    ];
    for w in 0..t.words.len() {
        let x = &t.words[w];
        if !PROPER.contains(&x.text) || x.first {
            continue;
        }
        let chunk = t.chunk_before(x.tok);
        let after = t.after(w).map(|a| a.text).unwrap_or(" ");
        if chunk.contains(['/', '@', '_', '.', '\\'])
            || matches!(after, "/" | "_" | "." | "@")
                && t.tokens.get(x.tok + 2).is_some_and(|n| n.kind == Tk::Word)
        {
            continue;
        }
        out.add(
            x.start,
            x.end,
            GRAMMAR,
            "en.proper_capital",
            "Written with a capital letter in English",
            vec![capitalize(x.text)],
        );
    }
}

fn abbreviations(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let x = &t.words[w];
        let after = t.after(w).map(|a| a.text);
        // "etc" and "et al" without the full stop.
        let path = t.before(w).is_some_and(|b| b.text == "/") || after == Some("/");
        if x.lower == "etc" && after != Some(".") && !path {
            out.add(
                x.start,
                x.end,
                GRAMMAR,
                "en.abbreviation",
                "“etc.” has a full stop",
                vec![format!("{}.", x.text)],
            );
        }
        if x.lower == "et"
            && t.next(w, 1).is_some_and(|a| a.lower == "al")
            && t.after(w + 1).map(|a| a.text) != Some(".")
        {
            let a = &t.words[w + 1];
            out.add(
                x.start,
                a.end,
                GRAMMAR,
                "en.abbreviation",
                "“et al.” has a full stop",
                vec![format!("{} {}.", x.text, a.text)],
            );
        }
        // "et. al." → "et al."
        if x.lower == "et"
            && after == Some(".")
            && t.words.get(w + 1).is_some_and(|a| {
                a.lower == "al" && t.tokens[a.tok - 1].kind == Tk::Space && a.tok == x.tok + 3
            })
        {
            let a = &t.words[w + 1];
            let end = if t.after(w + 1).map(|z| z.text) == Some(".") {
                t.tokens[a.tok + 1].end
            } else {
                a.end
            };
            out.add(
                x.start,
                end,
                GRAMMAR,
                "en.abbreviation",
                "Written “et al.”",
                vec![format!("{} al.", x.text)],
            );
        }
        // "e.g" and "i.e" without the last full stop.
        if (x.lower == "e" || x.lower == "i")
            && after == Some(".")
            && let Some(g) = t.words.get(w + 1)
            && g.tok == x.tok + 2
            && ((x.lower == "e" && g.lower == "g") || (x.lower == "i" && g.lower == "e"))
            && t.after(w + 1).map(|a| a.text) != Some(".")
        {
            out.add(
                x.start,
                g.end,
                GRAMMAR,
                "en.abbreviation",
                format!("Written “{}.{}.”", x.text, g.text),
                vec![format!("{}.{}.", x.text, g.text)],
            );
        }
    }
}

// ---------------------------------------------------------------------------
// Commas

/// Opening words and phrases that are followed by a comma.
const INTRO: &[&str] = &[
    "however",
    "therefore",
    "moreover",
    "furthermore",
    "consequently",
    "nevertheless",
    "nonetheless",
    "additionally",
    "conversely",
    "meanwhile",
    "alternatively",
    "unfortunately",
    "fortunately",
    "interestingly",
    "surprisingly",
    "similarly",
    "likewise",
    "in addition",
    "in contrast",
    "in conclusion",
    "in summary",
    "in particular",
    "in other words",
    "for example",
    "for instance",
    "on the other hand",
    "as a result",
    "as a consequence",
    "of course",
    "in fact",
    "to summarise",
    "to summarize",
    "to conclude",
    "that said",
    "by contrast",
    "on the contrary",
    "in short",
    "in brief",
    "to sum up",
];
/// "However much", "However you look at it": no comma.
const NOT_AFTER_HOWEVER: &[&str] = &[
    "much", "many", "long", "large", "small", "hard", "often", "far", "you", "we", "they", "it",
    "i", "he", "she", "one", "good", "bad", "big", "little", "few",
];

fn intro_commas(t: &Text, out: &mut Found) {
    for r in &t.sentences {
        // At the start of a sentence, or after a semicolon.
        let mut starts = vec![r.start];
        for w in r.clone().skip(1) {
            if t.punct_before(w) == Some(";") {
                starts.push(w);
            }
        }
        for &s in &starts {
            for phrase in INTRO {
                let words: Vec<&str> = phrase.split(' ').collect();
                let n = words.len();
                let ok = (0..n).all(|k| {
                    let w = if k == 0 { t.words.get(s) } else { t.next(s, k) };
                    w.is_some_and(|w| w.lower == words[k] && w.sentence == t.words[s].sentence)
                });
                if !ok {
                    continue;
                }
                let last = s + n - 1;
                // A word follows directly, with no comma.
                let Some(next) = t.next(last, 1) else {
                    continue;
                };
                if next.sentence != t.words[s].sentence || next.kind == Tk::Object {
                    continue;
                }
                if words[0] == "however" && NOT_AFTER_HOWEVER.contains(&next.lower.as_str()) {
                    // "However you look at it, …" (a comma follows later) is
                    // "in whatever way"; "However we found …" needs a comma.
                    let pronoun = matches!(
                        next.lower.as_str(),
                        "you" | "we" | "they" | "it" | "i" | "he" | "she" | "one"
                    );
                    if !pronoun || t.comma_between(last, r.end - 1) {
                        continue;
                    }
                }
                // Short phrases in a short sentence ("In fact it is.") are fine either way.
                if r.end - s < n + 3 {
                    continue;
                }
                // "In addition to", "for example in", "as a result of": a phrase, not an opening.
                if matches!(next.lower.as_str(), "to" | "of" | "that" | "with" | "from") {
                    continue;
                }
                let lw = &t.words[last];
                out.add(
                    lw.start,
                    lw.end,
                    GRAMMAR,
                    "en.comma_intro",
                    format!("Add a comma after “{}”", &t.src[t.words[s].start..lw.end]),
                    vec![format!("{},", lw.text)],
                );
            }
        }
    }
}

/// Words that start a clause before the main clause: "If it rains, we stay."
const SUBORDINATORS: &[&str] = &[
    "if", "when", "although", "though", "because", "since", "while", "whereas", "unless", "after",
    "before", "once", "whenever", "wherever",
];
/// Before a pronoun, words that show it is not where the main clause starts.
const NOT_BEFORE_MAIN: &[&str] = &[
    "that",
    "and",
    "or",
    "but",
    "than",
    "as",
    "if",
    "when",
    "because",
    "so",
    "what",
    "which",
    "who",
    "whom",
    "where",
    "whether",
    "how",
    "why",
    "said",
    "think",
    "thought",
    "believe",
    "know",
    "knew",
    "found",
    "find",
    "showed",
    "show",
    "mean",
    "meant",
    "suggest",
    "suggested",
    "assume",
    "assumed",
    "ensure",
    "hope",
    "feel",
    "felt",
    "before",
    "after",
    "until",
    "while",
    "since",
    "unless",
    "once",
    "then",
    "whom",
    "whose",
    "do",
    "did",
    "does",
    "can",
    "could",
    "will",
    "would",
    "should",
    "may",
    "might",
    "must",
    "shall",
    "have",
    "has",
    "had",
    "is",
    "are",
    "was",
    "were",
    "am",
    "be",
    "been",
    "let",
    "make",
    "made",
    "help",
    "see",
    "saw",
    "hear",
    "heard",
    "watch",
    "say",
    "says",
    "tell",
    "told",
    "ask",
    "asked",
    "realise",
    "realize",
    "realised",
    "realized",
    "decide",
    "decided",
    "agree",
    "agreed",
    "notice",
    "noticed",
    "expect",
    "expected",
    "wish",
    "guess",
    "imagine",
    "even",
    "only",
    "where",
    "though",
    "although",
    "whereas",
    "both",
    "either",
    "neither",
    "nor",
];
const QUESTION_AUX: &[&str] = &[
    "do", "does", "did", "is", "are", "was", "were", "can", "could", "will", "would", "should",
    "has", "have", "had", "may", "might", "must", "shall",
];

fn clause_commas(t: &Text, out: &mut Found) {
    for r in &t.sentences {
        let s = r.start;
        let Some(first) = t.words.get(s) else {
            continue;
        };
        let two = |a: &str, b: &str| first.lower == a && t.next(s, 1).is_some_and(|x| x.lower == b);
        let skip = if two("even", "though") || two("even", "if") || two("as", "soon") {
            if two("as", "soon") { 3 } else { 2 }
        } else if SUBORDINATORS.contains(&first.lower.as_str()) {
            1
        } else {
            continue;
        };
        if t.is_question(s)
            || t.next(s, skip)
                .is_some_and(|x| QUESTION_AUX.contains(&x.lower.as_str()))
        {
            continue;
        }
        // The first subject pronoun, two or more words in.
        for w in s + skip + 2..r.end.min(s + 14) {
            let x = &t.words[w];
            let pronoun = matches!(
                x.text,
                "I" | "we" | "they" | "he" | "she" | "We" | "They" | "He" | "She"
            ) || (x.lower == "there"
                && t.next(w, 1).is_some_and(|n| {
                    matches!(
                        n.lower.as_str(),
                        "is" | "are" | "was" | "were" | "will" | "has" | "have" | "seems" | "seem"
                    )
                }));
            if !pronoun {
                continue;
            }
            if t.comma_between(s, w) || !x.joined {
                break;
            }
            let p = &t.words[w - 1];
            if NOT_BEFORE_MAIN.contains(&p.lower.as_str()) || p.kind != Tk::Word {
                break;
            }
            // A verb must follow the pronoun.
            if t.next(w, 1).is_none() {
                break;
            }
            out.add(
                p.start,
                p.end,
                GRAMMAR,
                "en.comma_clause",
                format!(
                    "Add a comma where the main clause starts, after “{}”",
                    p.text
                ),
                vec![format!("{},", p.text)],
            );
            break;
        }
    }
}

fn however(t: &Text, out: &mut Found) {
    const SUBJECTS: &[&str] = &[
        "we", "they", "it", "this", "i", "he", "she", "there", "the", "these", "you",
    ];
    for w in 1..t.words.len() {
        let h = &t.words[w];
        if h.lower != "however" || h.first {
            continue;
        }
        let next = t.next(w, 1);
        let degree = next.is_some_and(|n| {
            NOT_AFTER_HOWEVER.contains(&n.lower.as_str()) && !SUBJECTS.contains(&n.lower.as_str())
        });
        if degree {
            continue;
        }
        match t.punct_before(w) {
            // "..., however we found" → "...; however, we found"
            Some(",") if next.is_some_and(|n| SUBJECTS.contains(&n.lower.as_str())) => {
                let comma = (0..h.tok)
                    .rev()
                    .find(|&i| t.tokens[i].text == ",")
                    .unwrap_or(h.tok);
                out.add(
                    t.tokens[comma].start,
                    h.end,
                    GRAMMAR,
                    "en.comma_however",
                    "When “however” joins two sentences, put a semicolon or full stop before it and a comma after",
                    vec![format!("; {},", h.text), format!(". {},", capitalize(h.text))],
                );
            }
            // "; however we" → "; however, we"
            Some(";") if next.is_some() => {
                out.add(
                    h.start,
                    h.end,
                    GRAMMAR,
                    "en.comma_intro",
                    "Add a comma after “however”",
                    vec![format!("{},", h.text)],
                );
            }
            // "This however is" → "This, however, is"
            None if h.joined && next.is_some() => {
                let p = &t.words[w - 1];
                if p.kind != Tk::Word
                    || matches!(
                        p.lower.as_str(),
                        "and" | "or" | "but" | "that" | "how" | "is" | "was" | "are" | "were"
                    )
                {
                    continue;
                }
                out.add(
                    p.end,
                    h.end,
                    GRAMMAR,
                    "en.comma_however",
                    "Put commas around “however” in the middle of a sentence",
                    vec![format!(", {},", h.text)],
                );
            }
            _ => {}
        }
    }
}

fn but_comma(t: &Text, out: &mut Found) {
    for w in 3..t.words.len() {
        let b = &t.words[w];
        if !(b.lower == "but" || b.lower == "yet") || !b.joined || b.first {
            continue;
        }
        let Some(n) = t.next(w, 1) else { continue };
        let subject = matches!(
            n.text,
            "I" | "we" | "they" | "he" | "she" | "it" | "there" | "this" | "these" | "you"
        );
        if !subject || t.next(w, 2).is_none() {
            continue;
        }
        let r = t.sentence_of(w);
        if w - r.start < 3 {
            continue;
        }
        // "not this but that", "nothing but", "all but"
        let p = &t.words[w - 1];
        let recent: Vec<&str> = (w.saturating_sub(4).max(r.start)..w)
            .map(|k| t.words[k].lower.as_str())
            .collect();
        if recent.contains(&"not")
            || recent.contains(&"n't")
            || recent.iter().any(|x| x.ends_with("n't"))
            || matches!(
                p.lower.as_str(),
                "nothing"
                    | "all"
                    | "anything"
                    | "everything"
                    | "everyone"
                    | "none"
                    | "and"
                    | "or"
                    | "last"
                    | "first"
            )
        {
            continue;
        }
        // "yet" as an adverb: "not yet", "as yet"
        if b.lower == "yet" && matches!(p.lower.as_str(), "as" | "not" | "have" | "has" | "had") {
            continue;
        }
        out.add(
            p.start,
            b.end,
            GRAMMAR,
            "en.comma_but",
            format!("Put a comma before “{}” when it joins two clauses", b.text),
            vec![format!("{}, {}", p.text, b.text)],
        );
    }
}
