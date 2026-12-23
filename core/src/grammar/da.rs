//! Danish rules. The comma rules follow Dansk Sprognævn: a comma after a
//! subordinate clause that opens the sentence and between main clauses is
//! always needed; the comma before a subordinate clause (startkomma) is
//! optional, so it is never asked for and never taken away.

use std::sync::OnceLock;

use super::da_nouns;
use super::{Found, GRAMMAR, Phrase, Phrases, STYLE, Text, Tk, case_like};

pub(crate) fn check(t: &Text, out: &mut Found) {
    static PHRASES: OnceLock<Phrases> = OnceLock::new();
    PHRASES
        .get_or_init(|| Phrases::new(PHRASE_LIST))
        .check(t, out);
    verb_forms(t, out);
    relative_verbs(t, out);
    ere_verbs(t, out);
    da_nouns::split_words(t, out);
    da_nouns::articles(t, out);
    object_pronouns(t, out);
    comparatives(t, out);
    lowercase_names(t, out);
    abbreviations(t, out);
    clause_comma(t, out);
    men_comma(t, out);
    adverb_comma(t, out);
}

const fn g(pat: &'static str, rep: &'static str, msg: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: GRAMMAR,
        rule: "da.phrase",
        msg,
    }
}
const fn sp(pat: &'static str, rep: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: GRAMMAR,
        rule: "da.spacing",
        msg: "Written as separate words in Danish",
    }
}
const fn s(pat: &'static str, rep: &'static str, msg: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: STYLE,
        rule: "da.style",
        msg,
    }
}

const PHRASE_LIST: &[Phrase] = &[
    // Written apart
    sp("idag", "i dag"),
    sp("imorgen", "i morgen"),
    sp("igår", "i går"),
    sp("iaften", "i aften"),
    sp("inat", "i nat"),
    sp("iøvrigt", "i øvrigt"),
    sp("ihvertfald", "i hvert fald"),
    sp("ihvertilfælde", "i hvert tilfælde"),
    sp("iforvejen", "i forvejen"),
    sp("istedet", "i stedet"),
    sp("istedetfor", "i stedet for"),
    sp("iforhold", "i forhold"),
    sp("ialt", "i alt"),
    sp("iorden", "i orden"),
    sp("tilsidst", "til sidst"),
    sp("tilgengæld", "til gengæld"),
    sp("foreksempel", "for eksempel"),
    sp("påtrods", "på trods"),
    sp("pånær", "på nær"),
    sp("hvadenten", "hvad enten"),
    sp("udfra", "ud fra"),
    sp("forøvrigt", "for øvrigt"),
    sp("tilstede", "til stede"),
    sp("efterhinanden", "efter hinanden"),
    sp("ihenhold", "i henhold"),
    sp("imodsætning", "i modsætning"),
    sp("iforbindelse", "i forbindelse"),
    sp("påbaggrund", "på baggrund"),
    sp("pågrund", "på grund"),
    sp("vedhjælp", "ved hjælp"),
    sp("medhenblik", "med henblik"),
    sp("såvidt", "så vidt"),
    sp("tildels", "til dels"),
    sp("vedsiden", "ved siden"),
    sp("idetmindste", "i det mindste"),
    sp("ihvert", "i hvert"),
    sp("ligenu", "lige nu"),
    // One word
    one("så ledes", "således"),
    one("lige ledes", "ligeledes"),
    one("der ud over", "derudover"),
    one("her ud over", "herudover"),
    one("med mindre at|du|vi|man|de|der|det|den", "medmindre $3"),
    one("hoved parten", "hovedparten"),
    one("største delen", "størstedelen"),
    one("er|blev|har|blevet på vist", "$1 påvist"),
    // Mix-ups
    g("af gangen", "ad gangen", "The phrase is “ad gangen”"),
    g(
        "ind af døren|vinduet",
        "ind ad $3",
        "“Ind ad døren”: through it",
    ),
    g(
        "ud af døren|vinduet",
        "ud ad $3",
        "“Ud ad døren”: through it",
    ),
    g(
        "hen af vejen",
        "hen ad vejen",
        "The phrase is “hen ad vejen”",
    ),
    g(
        "ligge vægt på",
        "lægge vægt på",
        "“Lægge vægt på” (to stress)",
    ),
    g(
        "ligger vægt på",
        "lægger vægt på",
        "“Lægge vægt på” (to stress)",
    ),
    g("lå vægt på", "lagde vægt på", "“Lægge vægt på” (to stress)"),
    g(
        "ligger op til",
        "lægger op til",
        "“Lægge op til” (to invite, to suggest)",
    ),
    g(
        "der|som lægger til grund",
        "$1 ligger til grund",
        "Something “ligger til grund for” something",
    ),
    g("nogen gange", "nogle gange", "“Nogle” means some, several"),
    g(
        "har|have|havde blevet",
        "er blevet|var blevet",
        "“Blive” takes “er” or “var”",
    ),
    g(
        "jeg|han|hun|vi|man|det|der|de kunde",
        "$1 kunne",
        "“Kunne” (could); “kunde” is a customer",
    ),
    g(
        "mere|mindre|større|højere|lavere|flere|færre|bedre|ældre|yngre|længere|kortere|hyppigere|oftere|dårligere ind !i|til|på|mod|under|over|ad|fra|for|med|og|på",
        "$1 end",
        "Comparisons use “end”",
    ),
    g(
        "afhængig|afhængigt|afhængige på",
        "$1 af",
        "The phrase is “afhængig af”",
    ),
    g(
        "interesseret|interesserede for",
        "$1 i",
        "The phrase is “interesseret i”",
    ),
    g(
        "statistik signifikant|signifikante",
        "statistisk $2",
        "“Statistisk” describes “signifikant”",
    ),
    g(
        "relativ højere|lavere|større|mindre|flere|færre|bedre|dårligere",
        "relativt $2",
        "Describing how much, it is “relativt”",
    ),
    g(
        "ligge mærke",
        "lægge mærke",
        "“Lægge mærke til” (to notice)",
    ),
    g(
        "ligger mærke",
        "lægger mærke",
        "“Lægge mærke til” (to notice)",
    ),
    g("lå mærke", "lagde mærke", "“Lægge mærke til” (to notice)"),
    g(
        "ligget mærke",
        "lagt mærke",
        "“Lægge mærke til” (to notice)",
    ),
    g("hvis at", "hvis", "“Hvis” needs no “at”"),
    g("når at", "når", "“Når” needs no “at”"),
    g("mens at", "mens", "“Mens” needs no “at”"),
    g("idet at", "idet", "“Idet” needs no “at”"),
    g("eftersom at", "eftersom", "“Eftersom” needs no “at”"),
    g("selvom at", "selvom", "“Selvom” needs no “at”"),
    g("fordi at", "fordi", "“Fordi” needs no “at”"),
    g("i forhold til til", "i forhold til", "“til” twice"),
    g("på grund af af", "på grund af", "“af” twice"),
    g(
        "sidst men ikke mindst",
        "sidst, men ikke mindst",
        "A comma before “men” here",
    ),
    // Style
    s(
        "på nuværende tidspunkt",
        "nu|i øjeblikket",
        "Wordy: “nu” or “i øjeblikket”",
    ),
    s(
        "det er vigtigt at bemærke at",
        "",
        "Often the sentence is as clear without it",
    ),
    s("som følge af det faktum at", "fordi", "Wordy: “fordi”"),
    s("på grund af det faktum at", "fordi", "Wordy: “fordi”"),
    s("med henblik på at", "for at", "Wordy: “for at”"),
    s(
        "det skal bemærkes at",
        "",
        "Often the sentence is as clear without it",
    ),
    s(
        "foretog en undersøgelse af",
        "undersøgte",
        "Wordy: “undersøgte”",
    ),
    s("foretage en analyse af", "analysere", "Wordy: “analysere”"),
    s(
        "foretog en analyse af",
        "analyserede",
        "Wordy: “analyserede”",
    ),
    s("på trods af det faktum at", "selvom", "Wordy: “selvom”"),
    s("på trods af at", "selvom", "Wordy: “selvom”"),
    s("i det tilfælde at", "hvis", "Wordy: “hvis”"),
    s("gøre brug af", "bruge", "Wordy: “bruge”"),
    s("gør brug af", "bruger", "Wordy: “bruger”"),
    s("gjorde brug af", "brugte", "Wordy: “brugte”"),
    s(
        "foretage en undersøgelse af",
        "undersøge",
        "Wordy: “undersøge”",
    ),
    s(
        "foretager en undersøgelse af",
        "undersøger",
        "Wordy: “undersøger”",
    ),
    s("i tilfælde af at", "hvis", "Wordy: “hvis”"),
    s("et stort antal", "mange", "Wordy: “mange”"),
    s(
        "vende tilbage igen",
        "vende tilbage",
        "Says the same thing twice",
    ),
    s("gentage igen", "gentage", "Says the same thing twice"),
    s("gentager igen", "gentager", "Says the same thing twice"),
    s(
        "samarbejde sammen",
        "samarbejde",
        "Says the same thing twice",
    ),
    s(
        "samarbejder sammen",
        "samarbejder",
        "Says the same thing twice",
    ),
    s("fremtidige planer", "planer", "Says the same thing twice"),
];

/// One word, wrongly written as two.
const fn one(pat: &'static str, rep: &'static str) -> Phrase {
    Phrase {
        pat,
        rep,
        kind: GRAMMAR,
        rule: "da.split",
        msg: "Written as one word in Danish",
    }
}

/// Infinitive and present tense of common verbs.
const VERBS: &[(&str, &str)] = &[
    ("være", "er"),
    ("have", "har"),
    ("gøre", "gør"),
    ("sige", "siger"),
    ("komme", "kommer"),
    ("blive", "bliver"),
    ("finde", "finder"),
    ("give", "giver"),
    ("bruge", "bruger"),
    ("spise", "spiser"),
    ("skrive", "skriver"),
    ("læse", "læser"),
    ("gå", "går"),
    ("se", "ser"),
    ("stå", "står"),
    ("forstå", "forstår"),
    ("tænke", "tænker"),
    ("høre", "hører"),
    ("køre", "kører"),
    ("sidde", "sidder"),
    ("ligge", "ligger"),
    ("lægge", "lægger"),
    ("sætte", "sætter"),
    ("kende", "kender"),
    ("købe", "køber"),
    ("betale", "betaler"),
    ("undersøge", "undersøger"),
    ("mene", "mener"),
    ("vælge", "vælger"),
    ("lave", "laver"),
    ("tro", "tror"),
    ("bo", "bor"),
    ("arbejde", "arbejder"),
    ("studere", "studerer"),
    ("analysere", "analyserer"),
    ("beskrive", "beskriver"),
    ("diskutere", "diskuterer"),
    ("konkludere", "konkluderer"),
    ("vise", "viser"),
    ("tage", "tager"),
    ("få", "får"),
    ("hedde", "hedder"),
    ("føle", "føler"),
    ("prøve", "prøver"),
    ("spørge", "spørger"),
    ("svare", "svarer"),
    ("bede", "beder"),
    ("snakke", "snakker"),
    ("tale", "taler"),
    ("hjælpe", "hjælper"),
    ("begynde", "begynder"),
    ("forklare", "forklarer"),
    ("anvende", "anvender"),
    ("udvikle", "udvikler"),
    ("påvirke", "påvirker"),
    ("bidrage", "bidrager"),
    ("opleve", "oplever"),
    ("vurdere", "vurderer"),
    ("sammenligne", "sammenligner"),
    ("undgå", "undgår"),
    ("opnå", "opnår"),
    ("fortælle", "fortæller"),
    ("huske", "husker"),
    ("glemme", "glemmer"),
    ("elske", "elsker"),
    ("ønske", "ønsker"),
    ("håbe", "håber"),
    ("kalde", "kalder"),
    ("leve", "lever"),
    ("løse", "løser"),
    ("lære", "lærer"),
    ("åbne", "åbner"),
    ("lukke", "lukker"),
    ("hente", "henter"),
    ("sende", "sender"),
    ("vente", "venter"),
    ("modtage", "modtager"),
    ("indgå", "indgår"),
    ("foreslå", "foreslår"),
    ("indeholde", "indeholder"),
    ("angive", "angiver"),
    ("fremgå", "fremgår"),
    ("opstå", "opstår"),
    ("bestå", "består"),
    ("omfatte", "omfatter"),
    ("måle", "måler"),
    ("teste", "tester"),
    ("indsamle", "indsamler"),
    ("behandle", "behandler"),
    ("medføre", "medfører"),
    ("udføre", "udfører"),
    ("gennemføre", "gennemfører"),
    ("øge", "øger"),
    ("mindske", "mindsker"),
    ("forbedre", "forbedrer"),
    ("overveje", "overvejer"),
    ("antage", "antager"),
    ("forvente", "forventer"),
    ("understøtte", "understøtter"),
    ("bekræfte", "bekræfter"),
    ("afhænge", "afhænger"),
    ("udgøre", "udgør"),
    ("afgøre", "afgør"),
    ("forekomme", "forekommer"),
    ("stige", "stiger"),
    ("falde", "falder"),
    ("ryge", "ryger"),
    ("dø", "dør"),
];
/// Present forms that are also nouns ("en lærer", "prøver" = tests), not
/// used after "at" or a modal verb.
const ALSO_NOUNS: &[&str] = &[
    "lærer", "prøver", "hjælper", "lever", "tager", "løser", "dør",
];
/// Infinitives that are also nouns or adjectives, not used after a subject.
const INF_ALSO_OTHER: &[&str] = &[
    "tro", "bo", "se", "få", "tage", "vise", "lave", "arbejde", "leve", "have", "prøve", "tale",
];
/// The infinitive marker and modal verbs: an infinitive follows them.
const BEFORE_INFINITIVE: &[&str] = &[
    "at", "kan", "kunne", "skal", "skulle", "vil", "ville", "må", "måtte", "bør", "burde", "lad",
    "tør", "turde", "gider", "gad",
];
/// Personal pronouns as subjects (a present-tense verb follows).
const SUBJECTS: &[&str] = &["jeg", "du", "han", "hun", "vi", "man"];

fn verb_forms(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let a = &t.words[w];
        let Some(b) = t.next(w, 1) else { continue };
        // "at spiser", "kan laver" → infinitive
        if BEFORE_INFINITIVE.contains(&a.lower.as_str())
            && !ALSO_NOUNS.contains(&b.lower.as_str())
            && let Some((inf, _)) = VERBS.iter().find(|(_, p)| *p == b.lower)
        {
            // "at" can also be "that": "Han siger, at er det …" is not Danish,
            // so the rule holds; but "må" also means "may": "Det må være".
            out.add(
                b.start,
                b.end,
                GRAMMAR,
                "da.infinitive",
                format!("After “{}”, use the infinitive “{}”", a.text, inf),
                vec![case_like(b.text, inf)],
            );
            continue;
        }
        // "jeg spise" → "jeg spiser"
        if SUBJECTS.contains(&a.lower.as_str())
            && !INF_ALSO_OTHER.contains(&b.lower.as_str())
            && let Some((_, pres)) = VERBS.iter().find(|(i, _)| *i == b.lower)
        {
            // "kan jeg spise", "lad os se", "at vi gå" stays unchecked when a
            // modal comes first.
            let after_modal = w > 0
                && t.prev(w).is_some_and(|p| {
                    BEFORE_INFINITIVE.contains(&p.lower.as_str())
                        || matches!(
                            p.lower.as_str(),
                            "lader" | "lod" | "får" | "fik" | "ser" | "så" | "hører" | "hørte"
                        )
                });
            if after_modal {
                continue;
            }
            out.add(
                b.start,
                b.end,
                GRAMMAR,
                "da.present",
                format!("After “{}”, use the present tense “{}”", a.text, pres),
                vec![case_like(b.text, pres)],
            );
        }
    }
}

/// A modal verb, "at", or a verb that takes an infinitive, among the few
/// words before `w` in its sentence: an infinitive is then right.
fn wants_infinitive(t: &Text, w: usize, back: usize) -> bool {
    let from = t.sentence_of(w).start.max(w.saturating_sub(back));
    (from..w).any(|k| {
        let l = t.words[k].lower.as_str();
        BEFORE_INFINITIVE.contains(&l)
            || matches!(
                l,
                "lader"
                    | "lod"
                    | "lade"
                    | "ladet"
                    | "får"
                    | "fik"
                    | "ser"
                    | "så"
                    | "hører"
                    | "hørte"
                    | "ses"
                    | "burde"
                    | "behøver"
                    | "kunnet"
                    | "skullet"
                    | "villet"
            )
    })
}

/// The present tense of a verb in the list, for its infinitive; or of any
/// verb in -ere (randomisere → randomiserer).
fn present_of(inf: &str) -> Option<String> {
    if INF_ALSO_OTHER.contains(&inf) || matches!(inf, "være" | "have" | "dø") {
        return None;
    }
    if let Some((_, p)) = VERBS.iter().find(|(i, _)| *i == inf) {
        return Some(p.to_string());
    }
    is_ere_verb(inf).then(|| format!("{inf}r"))
}

/// Verbs made with -ere: analysere, randomisere, indikere. (Comparatives
/// such as "hurtigere" and "billigere" end the same way.)
fn is_ere_verb(word: &str) -> bool {
    const ENDINGS: &[&str] = &[
        "isere", "icere", "ificere", "ikere", "ulere", "inere", "tere", "dere", "sere", "nere",
        "lere", "kere", "vere", "udere", "mere", "pere",
    ];
    /// Not verbs, or also something else.
    const NOT: &[&str] = &[
        "senere",
        "yderligere",
        "tidligere",
        "nærmere",
        "videre",
        "flere",
        "mere",
        "værre",
        "lettere",
        "nemmere",
        "pænere",
        "renere",
        "bredere",
        "oftere",
        "tættere",
        "kortere",
        "stærkere",
        "svagere",
        "dybere",
        "blødere",
        "hårdere",
        "koldere",
        "mildere",
        "sundere",
        "rundere",
        "smallere",
        "ringere",
        "friskere",
        "klogere",
        "glattere",
        "hvidere",
        "lysere",
        "mørkere",
        "løsere",
        "tykkere",
        "tyndere",
        "slankere",
        "enklere",
        "ædlere",
        "simplere",
        "dansere",
        "kunstnere",
        "partnere",
        "designere",
        "trænere",
        "lærere",
        "forskere",
        "læsere",
        "brugere",
        "ledere",
        "ydere",
        "indere",
        "medlemmere",
        "løbere",
        "varmere",
        "langsommere",
        "voldsommere",
        "sammere",
        "tommere",
        "kønnere",
        "sikrere",
        "blankere",
        "flinkere",
        "smukkere",
        "kvikkere",
        "stejlere",
        "dyrere",
        "federe",
        "mættere",
        "slettere",
        "tørrere",
        "vådere",
        "bedre",
        "besværligere",
        "ledigere",
        "arbejdere",
        "modstandere",
        "udlændere",
        "englændere",
        "hollændere",
        "islændere",
        "spillere",
        "handlere",
        "udviklere",
        "rejsere",
        "vindere",
        "sendere",
        "hackere",
        "bankere",
        "musikere",
        "politikere",
        "teknikere",
        "mekanikere",
        "kritikere",
        "alkoholikere",
        "diabetikere",
        "klinikere",
        "statistikere",
        "akademikere",
        "matematikere",
        "containere",
        "computere",
        "printere",
        "scannere",
        "routere",
        "filtere",
        "katetere",
        "parametere",
        "plastere",
        "klistere",
        "ministere",
        "registere",
    ];
    word.chars().count() >= 8
        && ENDINGS.iter().any(|e| word.ends_with(e))
        && !NOT.contains(&word)
        // Comparatives: -tigere, -ligere, -sommere, -ere of -ende.
        && !word.ends_with("igere")
        && !word.ends_with("sommere")
        && !word.ends_with("ikere")
        && !word.ends_with("holdere")
        || matches!(
            word,
            "indikere"
                | "estimere"
                | "vurdere"
                | "studere"
                | "justere"
                | "fungere"
                | "variere"
                | "eksistere"
                | "kontrollere"
                | "præsentere"
                | "rapportere"
                | "inkludere"
        )
}

/// "patienter, der modtage" → "der modtager", "som indikere" → "som
/// indikerer".
fn relative_verbs(t: &Text, out: &mut Found) {
    for w in 0..t.words.len() {
        let a = &t.words[w];
        if a.first || !matches!(a.lower.as_str(), "der" | "som") {
            continue;
        }
        let Some(mut v) = t.next(w, 1) else { continue };
        let mut at = w + 1;
        // "der ikke modtage", "som ofte vise"
        if matches!(
            v.lower.as_str(),
            "ikke" | "ofte" | "også" | "aldrig" | "altid" | "typisk" | "kun"
        ) && let Some(n) = t.next(w, 2)
        {
            v = n;
            at = w + 2;
        }
        let Some(pres) = present_of(&v.lower) else {
            continue;
        };
        if wants_infinitive(t, at, 6) {
            continue;
        }
        out.add(
            v.start,
            v.end,
            GRAMMAR,
            "da.present",
            format!("After “{}”, use the present tense “{}”", a.text, pres),
            vec![case_like(v.text, &pres)],
        );
    }
}

/// Verbs in -ere: "at analyserer" → "analysere", "vi analysere" →
/// "analyserer", "Resultaterne indikere" → "indikerer".
fn ere_verbs(t: &Text, out: &mut Found) {
    for w in 1..t.words.len() {
        let v = &t.words[w];
        let Some(a) = t.prev(w) else { continue };
        if v.text != v.lower {
            continue;
        }
        if let Some(inf) = v.lower.strip_suffix('r')
            && inf.ends_with("ere")
            && is_ere_verb(inf)
            && BEFORE_INFINITIVE.contains(&a.lower.as_str())
        {
            out.add(
                v.start,
                v.end,
                GRAMMAR,
                "da.infinitive",
                format!("After “{}”, use the infinitive “{}”", a.text, inf),
                vec![inf.to_string()],
            );
            continue;
        }
        let Some(pres) = present_of(&v.lower) else {
            continue;
        };
        let pronoun = SUBJECTS.contains(&a.lower.as_str()) && is_ere_verb(&v.lower);
        // A plural with "the" that opens the sentence is its subject.
        let r = t.sentence_of(w);
        let l = a.lower.as_str();
        let opens = w == r.start + 1
            || w == r.start + 2
                && matches!(t.words[r.start].lower.as_str(), "disse" | "alle" | "begge");
        let noun = opens
            && l.chars().count() >= 7
            && (l.ends_with("erne") || l.ends_with("ene") || l.ends_with("elsen"));
        if !(pronoun || noun) || wants_infinitive(t, w, 5) {
            continue;
        }
        out.add(
            v.start,
            v.end,
            GRAMMAR,
            "da.present",
            format!("After “{}”, use the present tense “{}”", a.text, pres),
            vec![pres],
        );
    }
}

const PREPOSITIONS: &[&str] = &[
    "med", "af", "til", "for", "om", "på", "hos", "mod", "fra", "uden", "over", "under", "efter",
    "mellem", "blandt", "imod", "omkring", "bag", "foran", "ved", "end",
];

/// "med de." → "med dem."; "til jeg." → "til mig."
fn object_pronouns(t: &Text, out: &mut Found) {
    for w in 1..t.words.len() {
        let x = &t.words[w];
        let obj = match x.lower.as_str() {
            "de" => "dem",
            "jeg" => "mig",
            "han" => "ham",
            "hun" => "hende",
            "vi" => "os",
            _ => continue,
        };
        let Some(p) = t.prev(w) else { continue };
        if !PREPOSITIONS.contains(&p.lower.as_str()) || p.lower == "end" {
            continue;
        }
        // Only when the pronoun ends the phrase: "for de store" is fine,
        // "for jeg kom" is "because I came".
        let ends = t.ends_phrase(w)
            || t.next(w, 1).is_some_and(|n| {
                matches!(n.lower.as_str(), "og" | "eller" | "selv" | "alle" | "begge")
            });
        if !ends {
            continue;
        }
        // "de(t) valgte afsnit"
        if t.after(w).is_some_and(|a| a.text == "(") {
            continue;
        }
        out.add(
            x.start,
            x.end,
            GRAMMAR,
            "da.object",
            format!("After “{}”, use “{}”", p.text, obj),
            vec![case_like(x.text, obj)],
        );
    }
}

fn comparatives(t: &Text, out: &mut Found) {
    const DOUBLE: &[&str] = &[
        "bedre", "større", "værre", "nemmere", "lettere", "sværere", "højere", "lavere", "bedst",
        "størst", "mindst", "værst", "nemmest", "lettest", "sværest", "ældre", "yngre",
    ];
    for w in 0..t.words.len() {
        let m = &t.words[w];
        if m.lower != "mere" && m.lower != "mest" {
            continue;
        }
        let Some(c) = t.next(w, 1) else { continue };
        if DOUBLE.contains(&c.lower.as_str()) {
            out.add(
                m.start,
                c.end,
                GRAMMAR,
                "da.double_comparative",
                format!("“{}” is already a comparison", c.text),
                vec![case_like(m.text, &c.lower)],
            );
        }
    }
}

/// Days and months are written with a small letter in Danish.
fn lowercase_names(t: &Text, out: &mut Found) {
    const NAMES: &[&str] = &[
        "Mandag",
        "Tirsdag",
        "Onsdag",
        "Torsdag",
        "Fredag",
        "Lørdag",
        "Søndag",
        "Januar",
        "Februar",
        "Marts",
        "April",
        "Juni",
        "Juli",
        "August",
        "September",
        "Oktober",
        "November",
        "December",
    ];
    for w in 0..t.words.len() {
        let x = &t.words[w];
        if x.first || !NAMES.contains(&x.text) {
            continue;
        }
        // "Langfredag", headings and names like "Fredag Bar" are left alone:
        // only when a small-letter word comes before.
        if !t
            .prev(w)
            .is_some_and(|p| p.text.starts_with(char::is_lowercase))
        {
            continue;
        }
        out.add(
            x.start,
            x.end,
            GRAMMAR,
            "da.lowercase",
            "Days and months have a small letter in Danish",
            vec![x.text.to_lowercase()],
        );
    }
}

/// Abbreviations with their full stops: "f.eks.", "dvs.", "pga." … and
/// "pga. af" → "pga.".
fn abbreviations(t: &Text, out: &mut Found) {
    const DOTTED: &[&str] = &[
        "dvs", "osv", "mht", "pga", "evt", "ift", "inkl", "ekskl", "vedr", "jf", "hhv", "mv",
    ];
    const TWO: &[(&str, &str)] = &[
        ("f", "eks"),
        ("bl", "a"),
        ("m", "fl"),
        ("o", "l"),
        ("m", "m"),
    ];
    for w in 0..t.words.len() {
        let x = &t.words[w];
        let after = t.after(w).map(|a| a.text);
        if DOTTED.contains(&x.lower.as_str())
            && after != Some(".")
            && x.text.chars().all(char::is_lowercase)
        {
            out.add(
                x.start,
                x.end,
                GRAMMAR,
                "da.abbreviation",
                format!("“{}.” has a full stop", x.text),
                vec![format!("{}.", x.text)],
            );
        }
        if after == Some(".")
            && let Some(y) = t.words.get(w + 1)
            && y.tok == x.tok + 2
            && TWO.iter().any(|(a, b)| *a == x.lower && *b == y.lower)
            && t.after(w + 1).map(|a| a.text) != Some(".")
        {
            out.add(
                x.start,
                y.end,
                GRAMMAR,
                "da.abbreviation",
                format!("Written “{}.{}.”", x.text, y.text),
                vec![format!("{}.{}.", x.text, y.text)],
            );
        }
        // "pga. af", "mht. til", "ift. til": the abbreviation already says it.
        let extra = match x.lower.as_str() {
            "pga" => "af",
            "mht" | "ift" => "til",
            _ => continue,
        };
        if after == Some(".")
            && let Some(y) = t.words.get(w + 1)
            && y.lower == extra
            && y.tok == x.tok + 3
            && t.tokens[x.tok + 2].kind == Tk::Space
        {
            out.add(
                t.tokens[x.tok + 1].end,
                y.end,
                GRAMMAR,
                "da.abbreviation",
                format!("“{}.” already includes “{}”", x.text, extra),
                vec![String::new()],
            );
        }
    }
}

/// Finite verbs that start a main clause after an opening subordinate
/// clause: "Når han kommer, går vi."
const FINITE: &[&str] = &[
    "er", "var", "har", "havde", "kan", "kunne", "skal", "skulle", "vil", "ville", "må", "måtte",
    "bør", "burde", "bliver", "blev", "får", "fik", "går", "gik", "kommer", "kom", "ser", "giver",
    "gav", "tager", "tog", "finder", "fandt", "viser", "viste", "synes", "mener", "gør", "gjorde",
    "tror", "troede", "vidste", "plejer", "begynder", "starter", "sætter", "satte", "står", "stod",
    "sidder", "sad", "ligger", "lå",
];
/// Pronouns that can only be subjects (never objects). "de" is left out
/// because it is also the article ("de nye tal").
const SUBJECT_ONLY: &[&str] = &["jeg", "du", "han", "hun", "vi", "man"];
const SUBORDINATORS: &[&str] = &[
    "når",
    "hvis",
    "fordi",
    "selvom",
    "da",
    "mens",
    "eftersom",
    "skønt",
    "inden",
    "før",
    "idet",
    "medmindre",
    "såfremt",
    "hvorimod",
    "efterhånden",
    "imens",
    "om",
];
/// After the subordinator, the clause starts with a subject.
const CLAUSE_START: &[&str] = &[
    "jeg", "du", "han", "hun", "vi", "de", "man", "det", "den", "der", "dette", "denne", "disse",
    "en", "et", "min", "mit", "mine", "vores", "jeres", "deres", "hans", "hendes", "sin", "sit",
    "sine", "alle", "mange", "nogle", "flere", "folk", "ingen",
];

/// "Når han kommer går vi" → "Når han kommer, går vi". The main clause after
/// an opening subordinate clause starts with its verb and then the subject.
fn clause_comma(t: &Text, out: &mut Found) {
    for r in &t.sentences {
        let s = r.start;
        let Some(first) = t.words.get(s) else {
            continue;
        };
        let two = |a: &str, b: &str| first.lower == a && t.next(s, 1).is_some_and(|x| x.lower == b);
        let skip = if two("selv", "om") || two("efter", "at") {
            2
        } else if SUBORDINATORS.contains(&first.lower.as_str()) {
            1
        } else {
            continue;
        };
        let Some(subj) = t.next(s, skip) else {
            continue;
        };
        let named = subj.text.starts_with(char::is_uppercase) && subj.kind == Tk::Word;
        if !CLAUSE_START.contains(&subj.lower.as_str()) && !named {
            continue;
        }
        // "Om" at the start is a question ("Om det virker?") or a preposition.
        if first.lower == "om" && t.is_question(s) {
            continue;
        }
        for w in s + skip + 2..r.end.min(s + 16) {
            let v = &t.words[w];
            if t.comma_between(s, w) || !v.joined {
                break;
            }
            if !FINITE.contains(&v.lower.as_str()) {
                continue;
            }
            // "så" also starts the main clause: "Når han kommer, så går vi."
            let Some(n) = t.next(w, 1) else { break };
            if !SUBJECT_ONLY.contains(&n.lower.as_str()) {
                continue;
            }
            let p = &t.words[w - 1];
            if p.kind != Tk::Word
                || matches!(
                    p.lower.as_str(),
                    "at" | "som" | "der" | "og" | "eller" | "men"
                )
            {
                break;
            }
            out.add(
                p.start,
                p.end,
                GRAMMAR,
                "da.comma_clause",
                format!("A comma ends the opening clause, after “{}”", p.text),
                vec![format!("{},", p.text)],
            );
            break;
        }
    }
}

/// "Han kom men hun gik" → "Han kom, men hun gik".
fn men_comma(t: &Text, out: &mut Found) {
    for w in 2..t.words.len() {
        let m = &t.words[w];
        if m.lower != "men" || !m.joined || m.first {
            continue;
        }
        let Some(n) = t.next(w, 1) else { continue };
        let subject = SUBJECT_ONLY.contains(&n.lower.as_str())
            || matches!(n.lower.as_str(), "de" | "det" | "der" | "den" | "dette");
        // A verb follows the subject.
        if !subject || t.next(w, 2).is_none() {
            continue;
        }
        let r = t.sentence_of(w);
        if w - r.start < 2 {
            continue;
        }
        // "ikke kun A men også B", "ikke rød men blå"
        let recent: Vec<&str> = (w.saturating_sub(5).max(r.start)..w)
            .map(|k| t.words[k].lower.as_str())
            .collect();
        if recent.contains(&"ikke") || recent.contains(&"aldrig") {
            continue;
        }
        let p = &t.words[w - 1];
        out.add(
            p.start,
            m.end,
            GRAMMAR,
            "da.comma_men",
            "A comma before “men” between two clauses",
            vec![format!("{}, {}", p.text, m.text)],
        );
    }
}

/// "Derfor, er det" → "Derfor er det": in Danish an opening adverb is not
/// followed by a comma.
fn adverb_comma(t: &Text, out: &mut Found) {
    const ADVERBS: &[&str] = &[
        "derfor",
        "desuden",
        "dog",
        "imidlertid",
        "endvidere",
        "derudover",
        "herudover",
        "samtidig",
        "dermed",
        "således",
        "afslutningsvis",
        "dernæst",
        "herefter",
        "derefter",
        "efterfølgende",
        "hermed",
        "ydermere",
        "yderligere",
        "alligevel",
        "ligeledes",
        "heldigvis",
        "desværre",
        "faktisk",
        "endelig",
        "først",
        "sidst",
        "også",
        "nu",
        "her",
        "der",
        "så",
        "typisk",
        "generelt",
        "overordnet",
        "i dag",
        "for eksempel",
        "til sidst",
        "med andre ord",
        "kort sagt",
        "i praksis",
        "til gengæld",
        "på den anden side",
        "i modsætning hertil",
        "som følge heraf",
        "på den måde",
        "i stedet",
        "i det hele taget",
    ];
    for r in &t.sentences {
        let s = r.start;
        for a in ADVERBS {
            let words: Vec<&str> = a.split(' ').collect();
            let n = words.len();
            let ok = (0..n).all(|k| {
                let w = if k == 0 { t.words.get(s) } else { t.next(s, k) };
                w.is_some_and(|w| w.lower == words[k] && w.sentence == t.words[s].sentence)
            });
            if !ok {
                continue;
            }
            let last = s + n - 1;
            let lw = &t.words[last];
            // A comma right after the adverb, then a finite verb and its subject.
            let comma = t.tokens.get(lw.tok + 1).filter(|c| c.text == ",");
            let Some(comma) = comma else { continue };
            let Some(v) = t.words.get(last + 1) else {
                continue;
            };
            if v.sentence != lw.sentence || !FINITE.contains(&v.lower.as_str()) {
                continue;
            }
            if !t.next(last + 1, 1).is_some_and(|x| {
                CLAUSE_START.contains(&x.lower.as_str()) || x.text.starts_with(char::is_uppercase)
            }) {
                continue;
            }
            out.add(
                lw.start,
                comma.end,
                GRAMMAR,
                "da.comma_adverb",
                format!(
                    "No comma after “{}” in Danish",
                    &t.src[t.words[s].start..lw.end]
                ),
                vec![lw.text.to_string()],
            );
        }
    }
}
