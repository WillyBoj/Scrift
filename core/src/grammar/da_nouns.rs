//! Danish nouns: words wrongly split in two ("patient gruppe") and the
//! wrong article ("en studie"). Both work from lists, so that they stay
//! quiet about anything else.

use super::{Found, GRAMMAR, Text, Tk, capitalize, case_like};

/// First parts that are followed by a word from `SECOND` only when the two
/// are one word. Not here: words that can stand before a noun on their own,
/// such as names of amounts ("en gruppe patienter", "et antal").
const FIRST: &[&str] = &[
    "patient",
    "kontrol",
    "risiko",
    "hjerte",
    "lunge",
    "blod",
    "kræft",
    "cancer",
    "hjerne",
    "nyre",
    "lever",
    "diabetes",
    "insulin",
    "alkohol",
    "medicin",
    "lægemiddel",
    "sygehus",
    "hospital",
    "register",
    "kohorte",
    "spørgeskema",
    "interview",
    "litteratur",
    "population",
    "statistik",
    "følsomheds",
    "aften",
    "dødeligheds",
    "køns",
    "alders",
    "sundheds",
    "livs",
    "arbejds",
    "sygdoms",
    "helbreds",
    "universitets",
    "befolknings",
    "gennemsnits",
    "opfølgnings",
    "forsknings",
    "uddannelses",
    "projekt",
    "studie",
    "intervention",
    "placebo",
    "vaccine",
    "infektion",
    "overlevelses",
    "sammenlignings",
    "stikprøve",
    "eksperiment",
    "problem",
    "metode",
    "teori",
    "artikel",
];

/// Endings of a first part joined by -s-: "behandlings", "sundheds",
/// "kvalitets", "infektions". Alone they would be a genitive without an
/// article, which is rare.
const FIRST_ENDINGS: &[&str] = &["ings", "heds", "itets", "tions", "sions", "skabs", "doms"];

/// Second parts, with their endings.
const SECOND: &[(&str, &[&str])] = &[
    ("gruppe", &["", "n", "r", "rne"]),
    ("studie", &["", "t", "r", "rne"]),
    ("analyse", &["", "n", "r", "rne"]),
    ("undersøgelse", &["", "n", "r", "rne"]),
    ("faktor", &["", "en", "er", "erne"]),
    ("data", &[""]),
    ("sygdom", &["", "men", "me", "mene"]),
    ("behandling", &["", "en", "er", "erne"]),
    ("forløb", &["", "et", "ene"]),
    ("periode", &["", "n", "r", "rne"]),
    ("interval", &["", "let", "ler", "lerne"]),
    ("niveau", &["", "et", "er", "erne"]),
    ("tryk", &["", "ket"]),
    ("prøve", &["", "n", "r", "rne"]),
    ("metode", &["", "n", "r", "rne"]),
    ("område", &["", "t", "r", "rne"]),
    ("resultat", &["", "et", "er", "erne"]),
    ("forskel", &["", "len", "le", "lene"]),
    ("fordeling", &["", "en", "er", "erne"]),
    ("vurdering", &["", "en", "er", "erne"]),
    ("indsats", &["", "en", "er", "erne"]),
    ("personale", &["", "t"]),
    ("væsen", &["", "et"]),
    ("system", &["", "et", "er", "erne"]),
    ("model", &["", "len", "ler", "lerne"]),
    ("kvalitet", &["", "en"]),
    ("spørgsmål", &["", "et", "ene"]),
    ("formulering", &["", "en", "er", "erne"]),
    ("afsnit", &["", "tet", "tene"]),
    ("gennemgang", &["", "en"]),
    ("søgning", &["", "en", "er", "erne"]),
    ("liste", &["", "n", "r", "rne"]),
    ("guide", &["", "n", "r"]),
    ("person", &["", "en", "er", "erne"]),
    ("deltager", &["", "en", "e", "ne"]),
    ("beregning", &["", "en", "er", "erne"]),
    ("størrelse", &["", "n", "r", "rne"]),
    ("test", &["", "en", "s", "ene"]),
    ("indlæggelse", &["", "n", "r", "rne"]),
    ("diagnose", &["", "n", "r", "rne"]),
    ("afdeling", &["", "en", "er", "erne"]),
    ("forbrug", &["", "et"]),
    ("sukker", &["", "et"]),
    ("infarkt", &["", "et", "er"]),
    ("svigt", &["", "et"]),
    ("stil", &["", "en"]),
    ("vilkår", &["", "ene"]),
    ("plan", &["", "en", "er", "erne"]),
    ("projekt", &["", "et", "er", "erne"]),
    ("spredning", &["", "en"]),
    ("rate", &["", "n", "r", "rne"]),
    ("kriterie", &["", "t", "r", "rne"]),
    ("protokol", &["", "len", "ler"]),
    ("effekt", &["", "en", "er", "erne"]),
    ("varighed", &["", "en"]),
];

/// First parts that take an -s- when joined to a second: "population" +
/// "studie" is "populationsstudie".
const TAKES_S: &[&str] = &["population", "intervention", "infektion", "hospital"];

/// Second parts after which "en behandlings …" can be a real genitive:
/// "en behandlings effekt", "en sygdoms varighed".
const OF_A: &[&str] = &["effekt", "varighed", "resultat", "forløb", "kvalitet"];
const ARTICLES: &[&str] = &[
    "en", "et", "hver", "enhver", "ethvert", "hvert", "denne", "dette",
];

fn second(word: &str) -> Option<&'static str> {
    SECOND
        .iter()
        .find(|(stem, ends)| word.strip_prefix(stem).is_some_and(|e| ends.contains(&e)))
        .map(|(stem, _)| *stem)
}

/// "patient gruppe" → "patientgruppe".
pub(super) fn split_words(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let a = &t.words[w];
        let Some(b) = t.next(w, 1) else { continue };
        if a.kind != Tk::Word || b.kind != Tk::Word || b.text.starts_with(char::is_uppercase) {
            continue;
        }
        let Some(stem) = second(&b.lower) else {
            continue;
        };
        let by_ending =
            a.lower.chars().count() > 6 && FIRST_ENDINGS.iter().any(|e| a.lower.ends_with(e));
        if !by_ending && !FIRST.contains(&a.lower.as_str()) {
            continue;
        }
        // A heading or name: "Hjerte Lunge Afdeling".
        if a.text.starts_with(char::is_uppercase) && !a.first {
            continue;
        }
        if a.lower.ends_with('s')
            && OF_A.contains(&stem)
            && t.prev(w).is_some_and(|p| {
                ARTICLES.contains(&p.lower.as_str()) || !p.lower.ends_with(['n', 't', 'e'])
            })
        {
            continue;
        }
        let link = if TAKES_S.contains(&a.lower.as_str()) {
            "s"
        } else {
            ""
        };
        let joined = format!("{}{link}{}", a.text, b.lower);
        out.add(
            a.start,
            b.end,
            GRAMMAR,
            "da.split",
            "Written as one word in Danish",
            vec![joined],
        );
    }
}

/// Nouns that take "et".
const NEUTER: &[&str] = &[
    "studie",
    "resultat",
    "forsøg",
    "interval",
    "konfidensinterval",
    "niveau",
    "problem",
    "hospital",
    "sygehus",
    "spørgeskema",
    "spørgsmål",
    "svar",
    "projekt",
    "eksempel",
    "afsnit",
    "kapitel",
    "datasæt",
    "register",
    "område",
    "system",
    "program",
    "dokument",
    "forløb",
    "symptom",
    "infarkt",
    "endepunkt",
    "tidspunkt",
    "synspunkt",
    "udgangspunkt",
    "universitet",
    "samfund",
    "hold",
    "hus",
    "land",
    "barn",
    "menneske",
    "forhold",
    "formål",
    "argument",
    "kriterium",
    "kriterie",
    "estimat",
    "gennemsnit",
    "interview",
    "lægemiddel",
    "præparat",
    "besøg",
    "ambulatorium",
    "center",
    "fund",
    "kohortestudie",
    "registerstudie",
    "behandlingsforløb",
    "bidrag",
    "billede",
    "begreb",
    "emne",
    "speciale",
];
/// Nouns that take "en".
const COMMON: &[&str] = &[
    "undersøgelse",
    "analyse",
    "metode",
    "model",
    "patient",
    "deltager",
    "læge",
    "sygeplejerske",
    "behandling",
    "sygdom",
    "diagnose",
    "risiko",
    "faktor",
    "effekt",
    "forskel",
    "sammenhæng",
    "gruppe",
    "kontrolgruppe",
    "periode",
    "opgave",
    "artikel",
    "rapport",
    "tabel",
    "figur",
    "hypotese",
    "teori",
    "konklusion",
    "diskussion",
    "observation",
    "intervention",
    "population",
    "kohorte",
    "stikprøve",
    "variabel",
    "måling",
    "test",
    "værdi",
    "kvinde",
    "mand",
    "person",
    "infektion",
    "operation",
    "dosis",
    "bivirkning",
    "indlæggelse",
    "fordeling",
    "procentdel",
    "andel",
    "stigning",
    "udvikling",
    "vurdering",
    "beslutning",
    "forklaring",
    "årsag",
    "tendens",
    "association",
    "korrelation",
    "svaghed",
    "styrke",
    "begrænsning",
    "fordel",
    "ulempe",
];

/// "en studie" → "et studie", "dette undersøgelse" → "denne undersøgelse".
pub(super) fn articles(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let a = &t.words[w];
        let (right, neuter) = match a.lower.as_str() {
            "en" => ("et", true),
            "denne" => ("dette", true),
            "min" => ("mit", true),
            "et" => ("en", false),
            "dette" => ("denne", false),
            "mit" => ("min", false),
            _ => continue,
        };
        let Some(b) = t.next(w, 1) else { continue };
        let list = if neuter { NEUTER } else { COMMON };
        if !list.contains(&b.lower.as_str()) || b.text != b.lower {
            continue;
        }
        // "en tabel- eller figurtekst", "en niveau 3-overskrift": the noun
        // that decides comes later.
        let more = t.after(w + 1).is_some_and(|k| matches!(k.text, "-" | "/"))
            || t.next(w, 2)
                .is_some_and(|n| n.kind == Tk::Number || n.text.contains('-'));
        if more {
            continue;
        }
        // "min" is also short for minutes: "5 min interval".
        if a.lower == "min" && t.prev(w).is_some_and(|p| p.kind != Tk::Word) {
            continue;
        }
        // "en test metode": the noun decides, and it comes last.
        if t.next(w, 2).is_some_and(|n| second(&n.lower).is_some()) {
            continue;
        }
        let gender = if neuter { "et" } else { "en" };
        out.add(
            a.start,
            a.end,
            GRAMMAR,
            "da.article",
            format!("It is “{gender} {}” in Danish", b.lower),
            vec![if a.first {
                capitalize(right)
            } else {
                case_like(a.text, right)
            }],
        );
    }
}
