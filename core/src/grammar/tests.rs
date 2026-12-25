use super::check;

/// The rules found in `text`, with the text they point at and the first fix.
fn found(lang: &str, text: &str) -> Vec<(String, String, String)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    check(lang, text)
        .into_iter()
        .map(|i| {
            (
                i.rule,
                String::from_utf16_lossy(&units[i.from..i.to]),
                i.suggestions.first().cloned().unwrap_or_default(),
            )
        })
        .collect()
}

fn has(lang: &str, text: &str, rule: &str, at: &str, fix: &str) {
    let f = found(lang, text);
    assert!(
        f.iter().any(|(r, a, s)| r == rule && a == at && s == fix),
        "expected {rule} at {at:?} → {fix:?} in {text:?}, found {f:?}"
    );
}

fn clean(lang: &str, text: &str) {
    let f = found(lang, text);
    assert!(f.is_empty(), "expected nothing in {text:?}, found {f:?}");
}

#[test]
fn english_finds() {
    let en = |t, r, a, s| has("en", t, r, a, s);
    en("This is an test.", "en.a_an", "an", "a");
    en("It took a hour.", "en.a_an", "a", "an");
    en("She is a honest person.", "en.a_an", "a", "an");
    en("We used an unique method.", "en.a_an", "an", "a");
    en("This is a MRI scan.", "en.a_an", "a", "an");
    en("It was a 8% increase.", "en.a_an", "a", "an");
    en(
        "We could of done it.",
        "en.phrase",
        "could of",
        "could have",
    );
    en("Their is a problem.", "en.phrase", "Their is", "There is");
    en(
        "The model is better then the old one.",
        "en.phrase",
        "better then",
        "better than",
    );
    en(
        "The tree lost it's own leaves.",
        "en.phrase",
        "it's own",
        "its own",
    );
    en("He have a car.", "en.agreement", "have", "has");
    en("They was late.", "en.agreement", "was", "were");
    en("It don't matter.", "en.agreement", "don't", "doesn't");
    en("We is ready.", "en.agreement", "is", "are");
    en("We should has known.", "en.modal", "has", "have");
    en("It can is done.", "en.modal", "is", "be");
    en("You must to go.", "en.modal", "must to go", "must go");
    en("They have went home.", "en.participle", "went", "gone");
    en(
        "She had already wrote it.",
        "en.participle",
        "wrote",
        "written",
    );
    en("He didn't went home.", "en.base_form", "went", "go");
    en("It doesn't works.", "en.base_form", "works", "work");
    en(
        "This is more better.",
        "en.double_comparative",
        "more better",
        "better",
    );
    en(
        "These finding are new.",
        "en.number",
        "These finding",
        "These findings",
    );
    en(
        "This findings are new.",
        "en.number",
        "This findings",
        "These findings",
    );
    en(
        "One of the participant was ill.",
        "en.number",
        "participant",
        "participants",
    );
    en("Then i went home.", "en.capital_i", "i", "I");
    en("We met on monday.", "en.proper_capital", "monday", "Monday");
    en(
        "Apples, pears etc are fruit.",
        "en.abbreviation",
        "etc",
        "etc.",
    );
    en(
        "As shown by Smith et al (2020).",
        "en.abbreviation",
        "et al",
        "et al.",
    );
    en("Fruit, e.g apples.", "en.abbreviation", "e.g", "e.g.");
    en(
        "However we found no effect.",
        "en.comma_intro",
        "However",
        "However,",
    );
    en(
        "For example the results show this.",
        "en.comma_intro",
        "example",
        "example,",
    );
    en(
        "If the test fails we try again.",
        "en.comma_clause",
        "fails",
        "fails,",
    );
    en(
        "Although it rained heavily they went out.",
        "en.comma_clause",
        "heavily",
        "heavily,",
    );
    en(
        "The test failed, however we tried again.",
        "en.comma_however",
        ", however",
        "; however,",
    );
    en(
        "This however is not true.",
        "en.comma_however",
        " however",
        ", however,",
    );
    en(
        "The method is simple but it works well.",
        "en.comma_but",
        "simple but",
        "simple, but",
    );
    en("This is is wrong.", "repeated_word", "is is", "is");
    en(
        "The the results are clear.",
        "repeated_word",
        "The the",
        "The",
    );
    en("It is good .", "space_before_punctuation", " .", ".");
    en(
        "Words,without space.",
        "space_after_punctuation",
        ",without",
        ", without",
    );
    en("Two  spaces here.", "spaces", "  ", " ");
    en("A list,, with a typo.", "doubled_punctuation", ",,", ",");
    en("We found it (see below.", "brackets", "(", "");
    en("It works. it is good.", "sentence_capital", "it", "It");
    en(
        "We do this in order to win.",
        "en.wordy",
        "in order to",
        "to",
    );
    en(
        "Due to the fact that it rained, we stayed.",
        "en.wordy",
        "Due to the fact that",
        "Because",
    );
    en(
        "The end result was good.",
        "en.redundant",
        "end result",
        "result",
    );
    en(
        "Please revert back soon.",
        "en.redundant",
        "revert back",
        "revert",
    );
    en(
        "We discussed about the results.",
        "en.phrase",
        "discussed about",
        "discussed",
    );
    en(
        "It depends of the weather.",
        "en.phrase",
        "depends of",
        "depends on",
    );
    en(
        "We have lived here since three years.",
        "en.phrase",
        "since three years",
        "for three years",
    );
    en(
        "The informations were useful.",
        "en.phrase",
        "informations",
        "information",
    );
    en(
        "There is many reasons.",
        "en.phrase",
        "There is many",
        "There are many",
    );
}

#[test]
fn english_stays_quiet() {
    for t in [
        "This is a test of a university, a European study and an hour.",
        "An MRI and a PDF were used, and an X-ray; a NASA report too.",
        "The results, however, were clear. However, we found no effect.",
        "However much we tried, it failed.",
        "If it rains, we stay at home.",
        "When did they arrive?",
        "Because of this, we stopped.",
        "He has gone home, and they have come back.",
        "They had had enough; that that was true is clear.",
        "We let it have its way, and we made it do the work.",
        "Does he have a car? Did they see it?",
        "If he were here, he would help.",
        "You and I are friends, and she and he are too.",
        "The will to live is strong, and the can is empty.",
        "In May we start. Will is my friend.",
        "These sample sizes are small, and these results are new.",
        "This results in a better model.",
        "Each student's work was graded, and each of the students passed.",
        "The value is 3.5 and the total is 1,000 people (approx. 20%).",
        "See Fig. 3 and Table 2, e.g. the first column, i.e. the mean.",
        "Smith et al. (2020) showed this, as did J. R. Tolkien.",
        "Use file.docx or www.example.com, not user@mail.dk.",
        "We compared the options: (a) first, (b) second, and c) third.",
        "It was simple, but it worked. It was not cheap but fast.",
        "We did it in 2019. The study was published in 2020.",
        "The variable i is an index, and x is a value.",
        "It is not only fast but also cheap.",
        "In addition to the data, we used surveys.",
        "Our approach is new. Its main idea is simple.",
        "Their own results were better than ours.",
        "A model with a 1:2 ratio was used, at 10:30 in the morning.",
        "The mean was 5 mm. Next, we measured again.",
        "He said that it was true. I think so too.",
        "",
    ] {
        clean("en", t);
    }
}

#[test]
fn danish_finds() {
    let da = |t, r, a, s| has("da", t, r, a, s);
    da(
        "Jeg prøvede at spiser det.",
        "da.infinitive",
        "spiser",
        "spise",
    );
    da(
        "Vi kan laver det i morgen.",
        "da.infinitive",
        "laver",
        "lave",
    );
    da("Det er svært at har tid.", "da.infinitive", "har", "have");
    da("Jeg spise ofte fisk.", "da.present", "spise", "spiser");
    da("Vi skrive en opgave.", "da.present", "skrive", "skriver");
    da("Jeg talte med de.", "da.object", "de", "dem");
    da(
        "Han kom sammen med jeg og Peter.",
        "da.object",
        "jeg",
        "mig",
    );
    da(
        "Det er mere bedre.",
        "da.double_comparative",
        "mere bedre",
        "bedre",
    );
    da("Vi mødes på Mandag.", "da.lowercase", "Mandag", "mandag");
    da("Vi ses idag.", "da.spacing", "idag", "i dag");
    da(
        "Det gør vi ihvertfald.",
        "da.spacing",
        "ihvertfald",
        "i hvert fald",
    );
    da("Frugt, f.eks æbler.", "da.abbreviation", "f.eks", "f.eks.");
    da("Det er dvs en fejl.", "da.abbreviation", "dvs", "dvs.");
    da("Vi stoppede pga. af regnen.", "da.abbreviation", " af", "");
    da(
        "Når han kommer går vi.",
        "da.comma_clause",
        "kommer",
        "kommer,",
    );
    da(
        "Hvis du vil kan du komme.",
        "da.comma_clause",
        "vil",
        "vil,",
    );
    da(
        "Selvom det regnede gik vi en tur.",
        "da.comma_clause",
        "regnede",
        "regnede,",
    );
    da(
        "Han kom men hun gik.",
        "da.comma_men",
        "kom men",
        "kom, men",
    );
    da(
        "Derfor, er det vigtigt.",
        "da.comma_adverb",
        "Derfor,",
        "Derfor",
    );
    da(
        "For eksempel, kan man se det.",
        "da.comma_adverb",
        "eksempel,",
        "eksempel",
    );
    da(
        "Hvis at det regner, bliver vi hjemme.",
        "da.phrase",
        "Hvis at",
        "Hvis",
    );
    da(
        "Vi skal ligge mærke til det.",
        "da.phrase",
        "ligge mærke",
        "lægge mærke",
    );
}

#[test]
fn danish_words_split_in_two() {
    let da = |t, a, s| has("da", t, "da.split", a, s);
    da(
        "Hver patient gruppe blev fulgt.",
        "patient gruppe",
        "patientgruppe",
    );
    da(
        "Patient grupperne var ens.",
        "Patient grupperne",
        "Patientgrupperne",
    );
    da(
        "Vi lavede en spørgeskema undersøgelse.",
        "spørgeskema undersøgelse",
        "spørgeskemaundersøgelse",
    );
    da(
        "Alle behandlings forløb blev set.",
        "behandlings forløb",
        "behandlingsforløb",
    );
    da(
        "Det er en stor risiko faktor.",
        "risiko faktor",
        "risikofaktor",
    );
    da(
        "Et population studie viste det.",
        "population studie",
        "populationsstudie",
    );
    da("Hans blod tryk var højt.", "blod tryk", "blodtryk");
    da(
        "Vi går, med mindre det regner.",
        "med mindre det",
        "medmindre det",
    );
}

#[test]
fn danish_present_tense() {
    let p = |t, a, s| has("da", t, "da.present", a, s);
    p(
        "Patienter, der modtage behandling, lever længere.",
        "modtage",
        "modtager",
    );
    p("Tal, som ikke indgå i analysen.", "indgå", "indgår");
    p("Resultaterne indikere en effekt.", "indikere", "indikerer");
    p(
        "Disse studier er små. Undersøgelserne medføre det samme.",
        "medføre",
        "medfører",
    );
    p(
        "I dag analysere vi data, og vi randomisere patienterne.",
        "randomisere",
        "randomiserer",
    );
    has(
        "da",
        "For at analyserer data.",
        "da.infinitive",
        "analyserer",
        "analysere",
    );
    has(
        "da",
        "Vi vil randomiserer dem.",
        "da.infinitive",
        "randomiserer",
        "randomisere",
    );
}

#[test]
fn danish_articles_and_phrases() {
    let da = |t, r, a, s| has("da", t, r, a, s);
    da("Vi lavede en studie.", "da.article", "en", "et");
    da("Dette undersøgelse er ny.", "da.article", "Dette", "Denne");
    da("Et analyse af data.", "da.article", "Et", "En");
    da("Tag én af gangen.", "da.phrase", "af gangen", "ad gangen");
    da(
        "Den ligger vægt på det.",
        "da.phrase",
        "ligger vægt på",
        "lægger vægt på",
    );
    da(
        "Den er større ind før.",
        "da.phrase",
        "større ind",
        "større end",
    );
    da(
        "Vi kom ihenhold til loven.",
        "da.spacing",
        "ihenhold",
        "i henhold",
    );
}

#[test]
fn danish_stays_quiet() {
    for t in [
        "Når han kommer, går vi.",
        "Jeg ved, at han kommer i morgen.",
        "Jeg ved at han kommer i morgen.",
        "Han kom, men hun gik.",
        "Det er ikke rødt men blåt.",
        "Ikke kun hurtigt men også billigt.",
        "Derfor er det vigtigt at læse teksten.",
        "Kan du hjælpe mig? Skal vi gå?",
        "Han siger, at de nye tal er gode.",
        "For de store virksomheder er det svært.",
        "Vi går, for jeg er træt.",
        "Det er det, det handler om.",
        "Den mand, der der står, er min far.",
        "Siden 2010 har vi boet her.",
        "Da var det for sent.",
        "Om morgenen går vi en tur.",
        "Den 1. januar starter vi, og den 3. maj slutter vi.",
        "Se f.eks. kapitel 2, bl.a. afsnit 3, dvs. side 10 osv.",
        "Undersøgelsen viser, at mange studerende bruger tid på at læse.",
        "Mandag mødes vi. I går var vi i Aarhus.",
        "Resultaterne er vist i tabel 2 og figur 3.",
        "Vi har lagt mærke til, at prøver tager tid.",
        "Lad os se på det. Vil du se det?",
        "De vise mænd kom med gaver, og de få deltagere svarede.",
        // Words that belong apart.
        "Dokumentets størrelse og patientens forløb blev vurderet.",
        "En behandlings effekt afhænger af dosis.",
        "Vi gav patienter data om et antal patienter og en gruppe patienter.",
        "Den ene gruppe fik medicin, og kontrol af data er vigtig.",
        // An infinitive is right here.
        "Der kan være tal, der skal analysere sig selv.",
        "Vi lod computeren vurdere det, og der må ikke modtage nogen noget.",
        "Vi ser patienterne modtage behandling.",
        "Hurtigere og billigere metoder, der senere blev brugt.",
        "Forskere som diabetikere og klinikere deltog.",
        // Articles that go with a later noun.
        "Vi brugte en resultat- og procesmodel samt en niveau 3-overskrift.",
        "Det tog 5 min interval for interval.",
        "Den er større ind mod kysten.",
        "Hen ad vejen gik det bedre, og vi tog to ad gangen.",
        "Ifølge lægen, eller i følge andre, er det indimellem svært.",
        "",
    ] {
        clean("da", t);
    }
}

#[test]
fn utf16_positions() {
    // "😀" is two UTF-16 units: "an" starts at 11.
    let i = check("en", "😀 This is an test.");
    let a = i.iter().find(|i| i.rule == "en.a_an").unwrap();
    assert_eq!((a.from, a.to), (11, 13));
}

#[test]
fn objects_are_not_words() {
    clean("en", "As shown by \u{FFFC}, a \u{FFFC} is used.");
    clean("en", "We found \u{FFFC} and an \u{FFFC} in the data.");
}

#[test]
fn english_mixed_up_words() {
    let mut missed = Vec::new();
    for (text, word, fix) in [
        ("The affect of age was small.", "affect", "effect"),
        ("Smoking may effect the results.", "effect", "affect"),
        (
            "Patients were effected by the change.",
            "effected",
            "affected",
        ),
        ("Data were obtained form the registry.", "form", "from"),
        ("This is a new from of treatment.", "from", "form"),
        ("It is cheaper then the other one.", "then", "than"),
        ("The samples were than frozen at once.", "than", "then"),
        ("The drug lost it's effect.", "it's", "its"),
        ("I think its important to rest.", "its", "it's"),
        ("They improved there health.", "there", "their"),
        ("We hope their going to win.", "their", "they're"),
        ("Call us if your a new patient.", "your", "you're"),
        ("Bring you're own food.", "you're", "your"),
        ("A man who's name is known.", "who's", "whose"),
        ("They loose weight fast.", "loose", "lose"),
        ("The mean weight lost was 5 kg.", "lost", "loss"),
        (
            "All scores, accept those from Oslo, improved.",
            "accept",
            "except",
        ),
        ("We advice patients to rest.", "advice", "advise"),
        ("They followed medical advise on diet.", "advise", "advice"),
        ("We examined weather it helped.", "weather", "whether"),
        (
            "We used principle component analysis.",
            "principle",
            "principal",
        ),
        (
            "This was, in principal, possible.",
            "principal",
            "principle",
        ),
        ("This has lead to a debate.", "lead", "led"),
        ("Stress can led to illness.", "led", "lead"),
        ("It grew in the passed ten years.", "passed", "past"),
        ("The groups are quiet similar.", "quiet", "quite"),
        ("The samples where analysed in Oslo.", "where", "were"),
        ("The dose was to high for them.", "to", "too"),
        ("It is due too the weather.", "too", "to"),
        ("This is true to some extend.", "extend", "extent"),
        ("It is a common believe that it works.", "believe", "belief"),
        ("We belief that it works.", "belief", "believe"),
        ("It is hard to proof that it works.", "proof", "prove"),
        ("It affects their quality of live.", "live", "life"),
        ("They had to chose a side.", "chose", "choose"),
        ("We analysis the data twice.", "analysis", "analyse"),
        (
            "There was no significant different between them.",
            "different",
            "difference",
        ),
        (
            "The groups were very difference from ours.",
            "difference",
            "different",
        ),
        (
            "The important of sleep is clear.",
            "important",
            "importance",
        ),
        ("It works in the present of light.", "present", "presence"),
        ("It works in the absent of light.", "absent", "absence"),
        ("Many changed in respond to this.", "respond", "response"),
        (
            "A statically significant change.",
            "statically",
            "statistically",
        ),
        ("It has a casual effect on mood.", "casual", "causal"),
        (
            "The 95% confident interval was wide.",
            "confident",
            "confidence",
        ),
        ("We access the effect of sleep.", "access", "assess"),
        ("They have excess to clean water.", "excess", "access"),
        ("Averse events were rare.", "Averse", "Adverse"),
        ("Age was a discreet variable.", "discreet", "discrete"),
        (
            "A complimentary approach was used.",
            "complimentary",
            "complementary",
        ),
        ("It was a clinical trail in Oslo.", "trail", "trial"),
        ("The treatment regiment was simple.", "regiment", "regimen"),
        ("He has prostrate cancer.", "prostrate", "prostate"),
        ("Most patience were women.", "patience", "patients"),
        ("A perspective study of diet.", "perspective", "prospective"),
        ("The system as a hole works.", "hole", "whole"),
        ("It is a peace of cake.", "peace", "piece"),
        ("Of coarse it works.", "coarse", "course"),
        ("It is know as asthma.", "know", "known"),
        ("I don't now how it works.", "now", "know"),
        ("It plays an important roll in health.", "roll", "role"),
        ("It give raise to doubt.", "raise", "rise"),
        ("It does not make since to me.", "since", "sense"),
        ("Even tough it rained, we ran.", "tough", "though"),
        ("They went threw the data.", "threw", "through"),
        ("It is a week association.", "week", "weak"),
        ("We defiantly need more data.", "defiantly", "definitely"),
        ("The results may very between sites.", "very", "vary"),
        ("Bare in mind that it is old.", "Bare", "Bear"),
    ] {
        let f = found("en", text);
        if !f
            .iter()
            .any(|(r, a, s)| r.starts_with("en.mixed.") && a == word && s == fix)
        {
            missed.push((text, word, fix, f));
        }
    }
    assert!(missed.is_empty(), "missed {missed:#?}");
}

#[test]
fn english_right_words_stay_quiet() {
    for t in [
        "Positive affect and negative affect were measured.",
        "This had no effect on sleep, and it did not affect mood.",
        "They tried to effect a change in the law.",
        "The cells form the outer layer, and the data form the basis.",
        "It came from the lab in the form of a powder.",
        "We measured it first, then the others.",
        "It's a good idea, and it's been tested. Its effect is known.",
        "There are many reasons, and their results are there.",
        "The screws were loose, so they lose their grip.",
        "The weight lost in the first year came back.",
        "We accept that the plan failed, except in one case.",
        "The bad weather decided whether they went.",
        "The principal investigator explained the principle.",
        "Lead is toxic. Factors that lead to illness were found.",
        "In the past year, she passed the test.",
        "The quiet room was quite small.",
        "The places where we were working are closed.",
        "We went to two sites, and they were too far away.",
        "It applies to small groups and to many people.",
        "The first analysis was simple, but later analyses were not.",
        "He is known for this. As far as we know, it is now closed.",
        "They had a casual conversation about causal effects.",
        "He bought it by the river, and she will buy one too.",
        "The course was held on coarse sand.",
        "She is conscious of it and has a clear conscience.",
        "The patients had little patience.",
        "The film was thorough, and we went through it twice.",
        "She thought about it, though not for long.",
        "The weak link broke last week.",
        "The latter was found later.",
        "The angle was wide, and the angel was gold.",
        "We cite the paper from this site.",
        "LED lamps were used, and WHO's advice was followed.",
    ] {
        let f = found("en", t);
        let f: Vec<_> = f
            .iter()
            .filter(|(r, _, _)| r.starts_with("en.mixed.") || r == "en.phrase")
            .collect();
        assert!(f.is_empty(), "expected nothing in {t:?}, found {f:?}");
    }
}
