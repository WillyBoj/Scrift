//! English words that are easily mixed up: *affect* and *effect*, *form* and
//! *from*, *casual* and *causal*. Both words of a pair are spelled right, so
//! the spell checker can't see the mistake. The words around them show which
//! one is meant.
//!
//! Each pair has a list of contexts where the word is clearly the wrong one.
//! Anywhere else nothing is said: "positive affect" is right in psychology,
//! and "a casual relationship" can be meant.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{Found, GRAMMAR, Text, Tk, Word, case_like};

/// One word that is written instead of another.
///
/// A context is a row of words around the marked word, which is written `_`:
/// "in the _ of". Its elements are:
///
/// - `a|b`: one of these words; `x*` and `*x`: a word that starts or ends so;
///   `#`: a number; `@name`: one of the words in [`class`];
/// - `!a|b`: not one of these (nothing at all is fine too);
/// - `a|b?`: may be there or not;
/// - `^` before the first word: the start of the sentence; `$` after the
///   last: the phrase ends there.
struct Mixed {
    /// For "Ignore rule", so that ignoring one pair keeps the others.
    rule: &'static str,
    wrong: &'static str,
    /// What is meant; `|` separates alternatives.
    right: &'static str,
    msg: &'static str,
    /// Contexts where `wrong` is wrong.
    when: &'static [&'static str],
    /// ... except in these.
    unless: &'static [&'static str],
}

const fn m(
    rule: &'static str,
    wrong: &'static str,
    right: &'static str,
    msg: &'static str,
    when: &'static [&'static str],
    unless: &'static [&'static str],
) -> Mixed {
    Mixed {
        rule,
        wrong,
        right,
        msg,
        when,
        unless,
    }
}

/// Groups of words used in many contexts.
fn class(name: &str) -> &'static [&'static str] {
    match name {
        "art" => &["a", "an", "the"],
        "det" => &[
            "a", "an", "the", "this", "that", "these", "those", "my", "your", "his", "her", "its",
            "our", "their", "some", "any", "each", "every", "no", "another", "both", "all",
        ],
        "poss" => &["my", "your", "his", "her", "its", "our", "their"],
        "pron" => &["i", "you", "he", "she", "it", "we", "they"],
        "obj" => &["me", "you", "him", "her", "it", "us", "them"],
        "modal" => &[
            "can",
            "could",
            "will",
            "would",
            "may",
            "might",
            "must",
            "shall",
            "should",
            "cannot",
            "can't",
            "couldn't",
            "won't",
            "wouldn't",
            "shouldn't",
            "didn't",
            "doesn't",
            "don't",
        ],
        "be" => &[
            "is", "are", "was", "were", "be", "been", "being", "am", "isn't", "aren't", "wasn't",
            "weren't", "it's", "i'm", "we're", "they're", "you're", "he's", "she's",
        ],
        "have" => &[
            "have", "has", "had", "having", "haven't", "hasn't", "hadn't", "i've", "we've",
            "they've", "you've",
        ],
        "prep" => &[
            "of", "in", "on", "at", "by", "with", "for", "from", "into", "through", "between",
            "within", "about", "under", "over", "during", "without", "to", "among", "across",
            "against", "towards", "toward", "around",
        ],
        "adv" => &[
            "not",
            "also",
            "often",
            "always",
            "never",
            "only",
            "directly",
            "significantly",
            "strongly",
            "negatively",
            "positively",
            "adversely",
            "potentially",
            "likely",
            "further",
            "greatly",
            "really",
            "still",
            "even",
            "just",
            "probably",
            "seriously",
        ],
        // Things that belong to someone, and are not verbs or endings of
        // "it's ..." ("it's time", "it's work").
        "owned" => &[
            "effect",
            "effects",
            "ability",
            "abilities",
            "impact",
            "impacts",
            "role",
            "name",
            "names",
            "size",
            "shape",
            "origin",
            "origins",
            "members",
            "users",
            "performance",
            "properties",
            "property",
            "structure",
            "function",
            "functions",
            "content",
            "contents",
            "purpose",
            "application",
            "applications",
            "advantages",
            "disadvantages",
            "limitations",
            "strengths",
            "weaknesses",
            "importance",
            "relationship",
            "predecessor",
            "successor",
            "history",
            "features",
            "components",
            "parts",
            "value",
            "values",
            "children",
            "parents",
            "father",
            "mother",
            "family",
            "families",
            "husband",
            "wife",
            "brother",
            "sister",
            "friends",
            "lives",
            "life",
            "career",
            "homes",
            "house",
            "houses",
            "jobs",
            "job",
            "findings",
            "results",
            "opinion",
            "opinions",
            "behaviour",
            "behavior",
            "health",
            "beliefs",
            "attitudes",
            "feelings",
            "thoughts",
            "knowledge",
            "skills",
            "experience",
            "experiences",
            "needs",
            "goals",
            "study",
            "paper",
            "research",
            "work",
            "treatment",
            "symptoms",
            "body",
            "bodies",
            "mind",
            "minds",
            "hands",
            "hand",
            "head",
            "face",
            "eyes",
            "voice",
            "language",
            "culture",
            "country",
            "neighbours",
            "neighbors",
            "colleagues",
            "peers",
            "teachers",
            "students",
            "patients",
            "customers",
            "employees",
            "clients",
            "partners",
            "ages",
            "identity",
            "money",
            "car",
            "dog",
            "surroundings",
        ],
        // Things there are several of in a study.
        "things" => &[
            "groups",
            "studies",
            "methods",
            "variables",
            "conditions",
            "models",
            "types",
            "sets",
            "samples",
            "categories",
            "approaches",
            "countries",
            "parts",
            "levels",
            "factors",
            "patients",
            "participants",
            "authors",
            "tests",
            "measures",
            "scales",
            "items",
            "datasets",
            "years",
            "weeks",
            "days",
            "months",
            "hours",
            "times",
            "options",
            "questions",
            "chapters",
            "sections",
            "cases",
            "populations",
            "treatments",
            "sides",
        ],
        "count" => &[
            "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
            "several", "many", "few",
        ],
        // "*ed" words, and participles with another ending.
        "done" => &[
            "*ed",
            "done",
            "found",
            "made",
            "taken",
            "given",
            "seen",
            "shown",
            "known",
            "chosen",
            "written",
            "kept",
            "held",
            "drawn",
            "built",
            "sent",
            "told",
            "taught",
            "born",
            "put",
            "understood",
            "brought",
        ],
        "more" => &[
            "more", "less", "fewer", "better", "worse", "greater", "larger", "smaller", "higher",
            "lower", "faster", "slower", "longer", "shorter", "bigger", "easier", "harder",
            "older", "younger", "earlier", "later", "stronger", "weaker", "cheaper", "closer",
            "deeper", "wider", "heavier", "lighter", "simpler", "sooner", "farther", "further",
            "richer", "poorer", "safer", "smarter", "taller", "thicker", "thinner", "newer",
            "happier", "warmer", "colder", "stricter",
        ],
        _ => &[],
    }
}

const MIXED: &[Mixed] = &[
    // -- affect / effect ----------------------------------------------------
    m(
        "en.mixed.affect_effect",
        "affect",
        "effect",
        "“Effect” is the result (an effect on); “affect” is the verb",
        &[
            "*ic|*al|this|an|no|treatment|temperature|protective _ of|on|was|is|were|estimates|size|sizes|$",
            "* _ size|sizes|of",
            "a|an|no|any|significant|adverse|side|main|major|minor|large|small|big|little|strong|direct|indirect|overall|same|opposite|treatment|beneficial|harmful|causal|long-term|desired|greenhouse|placebo _ on|of|in|for|size|sizes|that|was|is|$",
            "the|an|no _ of|on",
            "have|has|had|having an|no|some|any|little _",
            "cause and _",
            "take|takes|took|taking|taken|into|in _ $|on|in|from|until",
        ],
        &[
            "positive|negative|emotional|flat|blunted|depressed|general|social|trait|state|facial|momentary|parental|maternal|infant|expressed|core|psychological|normal|integral|incidental|labile|pleasant|unpleasant|anticipatory|musical|pathological|racial|political|* _ $|was|is|were",
            "positive|negative|core|labile|flat|blunted|depressed|expressed|social|parental|infant|maternal|emotional _",
            "_ regulation|dysregulation|scale|theory|recognition",
        ],
    ),
    m(
        "en.mixed.affect_effect",
        "affects",
        "effects",
        "“Effects” are results (the effects of); “affects” is the verb",
        &[
            "the|these|those|no|any|many|several|side|adverse|main|significant|different|health|harmful|beneficial|long-term|negative|positive _ of|on|in|that|were|are|$",
            "side|adverse _",
        ],
        &[],
    ),
    m(
        "en.mixed.affect_effect",
        "effect",
        "affect",
        "“Affect” is the verb (to have an effect on)",
        &[
            "@modal|not _ *",
            "to|often|*tly|*ally|also _ @det|*ing|*s",
            "to|@modal @adv? _ @det|@obj|how|both|people|patients|participants|children|health|performance",
            "not|negatively|adversely _ @det|@obj",
            "factors|variables that|which _ @det|@obj",
        ],
        // "To effect a change" is right.
        &[
            "_ the coup|reaction|release|return|rescue",
            "_ @det * * removal|change|changes",
            "_ size|sizes|of|on|in|estimate*|a|an|and|or|modif*|model*|was|is",
            "@modal|not _ change*",
            "due|related|compared|similar|equal|*ed|*ive|as|respect|relative|contrast|according|cause|exposure|response|close|leading|up|next|leads|led|lead|prior|down to _",
            "not|also|only _ @det? *s? $",
            "not only _",
            "_ @det change*|transition|repair*|cure|reform*|improvement*|transfer|reconciliation|escape|rescue|release|union",
            "_ @det * change*|transition|repair*|reform*|improvement*",
            "_ @det * response|removal|change|*ment|*tion",
        ],
    ),
    m(
        "en.mixed.affect_effect",
        "effects",
        "affects",
        "“Affects” is the verb (it has an effect on)",
        &[
            "*ly|also|this|it|which|that|and _ @det|*s",
            "*ion|this|it|disease|treatment _ a|the|how|both|not|at|about|people|patients|women|children|females|males",
            "it|which|also|directly|negatively|adversely|significantly|often _ @det|how|both|people",
            "how|whether this|it|that _ @det|@obj",
        ],
        &[
            "mediation|indirect|direct _",
            "_ at",
            "on|of|in|with|to|for|by|whether|if|as|under|from|* which|that|this|it _",
            "the|a|of|and|side|adverse|treatment *ion|treatment _ the|both|at|not|a",
            "these|those * _",
            "and|*ly|that _ *s",
            "in|of|for|to|with|by|on which _",
            "it|which _ how",
        ],
    ),
    m(
        "en.mixed.affect_effect",
        "effected",
        "affected",
        "“Affected” means influenced",
        &[
            "@be @adv? _ by",
            "most|worst|severely|badly|adversely|negatively|significantly|strongly|greatly|heavily _",
            "@have @adv? _ my|your|his|her|our|their|me|us|them|people|how",
            "the _ people|patients|areas|area|person|side|leg|arm|children|individuals|population|families",
        ],
        &["_ by *? cross-validation|means|changing|adding|removing"],
    ),
    // -- form / from --------------------------------------------------------
    m(
        "en.mixed.form_from",
        "form",
        "from",
        "“From” tells where something comes from; “form” is a shape or a document",
        &[
            "derived|obtained|collected|extracted|excluded|removed|recruited|retrieved|resulting|resulted|ranging|ranged|arising|arises|arise|differs|differ|differed|suffer|suffers|suffering|suffered|benefit|benefits|benefited|originate|originates|originated|stems|stem|apart|aside|away|received|downloaded|adapted|separated|isolated|selected|inherited|borrowed|prevent|prevents|prevented|came|comes|coming|graduated _ !of|and|or|$|is|was",
            "different _ the|those|that|other|what|each",
            "data|results|information|evidence|people|patients|participants|samples|far|back|up|down|out _ @poss|which|where|whom|all|both|other|these|this|different|several|many|two|three",
            "_ @year to|until|through|onwards",
            "_ which|where|whom @art|@pron",
            "_ time to",
            "it|this|that is|was|are clear|evident|apparent|known|seen _",
        ],
        &[
            "combined|helped|together _",
            "cells|proteins|data * _ a|an|the",
            "to|will|would|can|could|may|that|which _",
            "helped|helps|help|combined|together _",
            "the|a|this|in|and _",
            "_ @year $",
        ],
    ),
    m(
        "en.mixed.form_from",
        "form",
        "from",
        "“From” tells where something comes from; “form” is a shape or a document",
        &[
            "*ed|@be _ @det|#|both|which|patients|two|three",
            "_ # to|and|until|through",
            "away|far|apart|ideas|protests|people|crew|contribution|distance|obtained|data _ @det|#",
            "*ion|*ions|*s _ #",
            "@det * _ @det * to",
        ],
        &[
            "*thing|being|during|using _ @det|#",
            "the|a|an|this|that|which|in|to|and|or|can|will|not|combined|fixed|modified|simplified|reduced|condensed|written|closed|this * _ of",
            "a|an|the|this|its|their|in * _ @det|which|#",
            "_ # *mer*",
            "may|can|to|do|not *ly _",
        ],
    ),
    m(
        "en.mixed.form_from",
        "from",
        "form",
        "“Form” is a shape or a document; “from” tells where something comes from",
        &[
            "a|an|the|this new|mild|severe|special|simple|common|rare|certain|specific|particular|different|written|oral _ of",
            "the|a|an|another|this|some|any|one|every|each|different|common|simplest|pure _ of",
            "the|a|an|this|consent|registration|application|online|questionnaire _ $",
            "to|will|would|can|could|may _ a|an new|part|single|stable|complex|group|layer|basis|bond|coherent|line|team",
            "in|on the|a _ of",
        ],
        &["different|one|each|some _ of *ing"],
    ),
    // -- then / than --------------------------------------------------------
    m(
        "en.mixed.then_than",
        "then",
        "than",
        "Comparisons use “than”; “then” is about time",
        &[
            "stronger|weaker|cheaper|closer|deeper|wider|heavier|lighter|simpler|sooner|safer|taller|thicker|thinner|newer|warmer|colder|stricter _",
            "@be|a|an|the|much|far|even|significantly|slightly more|less * _ a|an|the|that|those|in|any|other|expected|ever|previous|previously|before|their|our|my|his|her|its|for|with|when",
            "more|less|fewer _ #|half|one|two|three|four|five|six|ten|a|an|the|twice|just|ever",
            "no|nothing|anything|anyone|everyone|someone|something else|other _",
            "rather|other _",
            "no later|sooner|longer|more|less _",
        ],
        &["and|but|, _"],
    ),
    m(
        "en.mixed.then_than",
        "than",
        "then",
        "“Then” is about time or what follows; “than” compares",
        &[
            "^_ @pron|the|there|this|a|we",
            "and|but|since|until|by|back|just|every|now _ @pron|the|there|a|to|*ed|went|came|again",
            "and _ $",
            "since|until|by|back _ $",
        ],
        &["more|less|better|worse|rather|other and|but _"],
    ),
    m(
        "en.mixed.then_than",
        "than",
        "then",
        "“Then” is about time or what follows; “than” compares",
        &[
            "@be|and|we|which|who|they|he|she|i|it _ *ed",
            "and|which|who|we|she|he _ *s|went|goes|the|a|came|did|made|took|gave|got|became|into|to",
            "were|was|are|is _ *en|to|re-*",
        ],
        &[
            "@more|other|rather|greater @pron|and|who|which _",
            "@more|other * @pron|and|who|which|@be _",
            "more|less|better|worse|*er|rather|greater|other *? *? @be|@pron|and|which|who _",
        ],
    ),
    // -- its / it's, their / there / they're, your / you're, whose / who's --
    m(
        "en.mixed.its_it's",
        "it's",
        "its",
        "“Its” (belonging to it) has no apostrophe; “it’s” means it is",
        &[
            "made|given|gives|lost|loses|losing|reached|has|had|have|having|took|takes|shows|showed|increases|reduces|improves|uses|used|affects|changed|changes|maintains|achieved|completed|celebrated|activates|owes|praised|noting|inside|after|while|against|onto|behind|toward|towards|along|around|among|between|near|and|made|gets|got|keeps|kept|including _ !a|an|the|not|been|just|very|all|too|so|*ing|time|only|more|also|really|my|his|her|important|quite|still|pretty|no|nothing|always|never|even|hard|easy|difficult|worth|like|in|on|at|about|that|what|like|of|for|to|from|with|by|well|one|actually|almost|true|clear|possible|likely|better|best|good|bad|great|funny|sad|fun|up|here|there|as|because|if|when|*ed|*ly|some|this|these|probably|much|such|far|interesting|nice|hilarious|over|over|okay|ok|now|full|yet|both|certain|something|kind|sort|due|most|less",
            "and|with|for|all _ own|first|second|main|effect|effects|use|value|role|members|success|sequel|symptoms|name|title|surroundings",
            "_ @owned $|and|on|of|in|to|is|was|are|were|for|with|as|by|from|at",
            "of|in|on|to|by|with|from|within|through|under|despite|during|at|into|throughout _ !a|an|the|not|been|just|very|all|too|so|*ing|time|only|more|also|really|my|his|her|own|important|quite|still|pretty",
            "due to|for|of _ high|low|large|small|long|short|unique|ability",
        ],
        &[
            "and|while|after|has|had|made|used|like|got|get _ !own|first|second|main|effect|effects|use|value|role|members|success|sequel|symptoms|name|title|surroundings|existence|rapid|existing|debut|popularity|activity|structure|potential",
            "and|while|after|for _ first|main|second *|and",
            "_ work|time to",
            "think|that|because|but|and|if|when|what _",
        ],
    ),
    m(
        "en.mixed.its_it's",
        "its",
        "it's",
        "“It’s” (it is) is meant here; “its” means belonging to it",
        &[
            "_ the|very|so|too|really|quite|always|never|still|all|only|probably|now|what|like|because|that|about @art|@adv|*|that",
            "_ important|possible|impossible|difficult|hard|easy|necessary|better|best|clear|likely|true|obvious|interesting|good to|that|if|for",
            "_ going to",
            "^_ time to|for|that",
        ],
        &[
            "@prep _",
            "_ very|only|now|still|always|all|never|best|like *",
            "_ most|own",
        ],
    ),
    m(
        "en.mixed.its_it's",
        "its",
        "it's",
        "“It’s” (it is) is meant here; “its” means belonging to it",
        &[
            "_ still|sure|hard|just|also|even|not|been|over|clear|fun|agreed|because|probably|gonna|actually|basically|definitely|obviously|certainly *|$",
            "that|think|because|if|when|but|although|though|know|say|so|while|since|believe|however|like|guess _ a|an|the|very|not|hard|easy|good|great|fun|pretty|just|still|sure|clear|only|all|no|worth|true|difficult|important|over|always|never|more|too",
        ],
        &[
            "_ still|just|even|clear|sure|hard|very|great|fun|good|pretty|only|all|more|difficult|actually|over *? *? *s|*ion|*ity|*ment|way|use|of",
            "_ *ly *",
            "* _ great|good|pretty|clear|hard|more|only|fun|easy|important|difficult|true|over *",
            "like|so|since|while _",
        ],
    ),
    m(
        "en.mixed.their_there",
        "there",
        "their",
        "“Their” means belonging to them; “there” is a place or “there is”",
        &[
            "@prep|and|that|about|because|when|if|how|as|improve|improved|change|changed|express|expressed|share|shared|lost|lose|use|used|increase|reduce|have|had|has|give|gave|take|took|describe|described|report|reported|rate|rated|meet|spend|spent|do|did|doing|make|making|made|see|manage|leave|left _ @owned !is|are|was|were|and|came|went|we|they",
        ],
        &[
            "is|are|was|were|be|been|from|out|over|up|in|get|go|got|went _",
            "_ patients|students|children|results|work|value|values|life|needs",
        ],
    ),
    m(
        "en.mixed.their_there",
        "there",
        "their",
        "“Their” means belonging to them; “there” is a place or “there is”",
        &[
            "of|with|by|through|into|under|within|improve|during|between|among|overcome|express|reflect|indicate|indicating|increase|describe|change|using|including|against|losing|affect _ *",
            "on|at|to|for|about|and|from|in _ own|first|second|best|health|respective|current|potential|therapeutic|effect|effects|clinical|social|use|performance|lives|homes|parents|children|families|work|ability|relationship|attitude|attitudes|understanding|opinion|hands|knees|way",
        ],
        &[
            "_ is|are|was|were|being|has|have|had|to|and|or|will|would|can|may|might|must|should|could|in|on|at|for|as|by|with|until|when|before|after|since|because|who|that|a|an|the|must|isn't|aren't|wasn't|weren't|exists|exist|remains|seems|appears|existed|comes|came|than|then|now|if|we|he|she|they|i|it|you|but|so|did|does|do|too|also|from|existing|remained|used|still|just|were|every|all|both|not|only|always|never|first|lies|emerged|arose",
            "over|out|in|up|from _",
            "@prep _ first|second",
        ],
    ),
    m(
        "en.mixed.their_there",
        "their",
        "there",
        "“There” is used here; “their” means belonging to them",
        &[
            "_ isn't|aren't|wasn't|weren't|seems|seem|exists|exist|appears",
            "_ has|have|had|may|might|must|should|can|could|would|cannot be|been|not",
            "over|out|in|up|go|went|going|get|been|from _ $",
            "is|are|was|were _ any|a|an|no|evidence",
        ],
        &["_ may|might|will|can|have|must be|been $"],
    ),
    m(
        "en.mixed.their_there",
        "their",
        "they're",
        "“They’re” (they are) is meant here; “their” means belonging to them",
        &[
            "_ going|trying|supposed|unable|able|likely|willing|allowed to",
            "_ not a|an|the|going|sure|in|as|able|very|really|only",
            "_ all|both|just|also|always|really a|an|the|very|so|in|going",
            "^_ in|on|at|doing|just|very|so",
        ],
        &[],
    ),
    m(
        "en.mixed.their_there",
        "there",
        "they're",
        "“They’re” (they are) is meant here",
        &["_ going|trying|supposed|unable|able|willing|likely to"],
        &[
            "sat|stand|stood|sit|sitting|standing|soldiers|people|*s _",
            "@be|will|get|got|go|went|from|out|was|over|in|people|those|who|up _",
            "just _",
        ],
    ),
    m(
        "en.mixed.their_there",
        "they're",
        "their",
        "“Their” means belonging to them; “they’re” means they are",
        &[
            "_ @owned $|and|in|of|on|to|is|was|are|were|with|for|as|at",
            "of|in|on|with|for|from|by|to|about|into|improve|change|share|lose|use _ @owned",
        ],
        &[
            "_ family|friends|students|patients|parents|children|partners|colleagues|peers|customers|employees|teachers|members|users|parts|money",
        ],
    ),
    m(
        "en.mixed.their_there",
        "they're",
        "there",
        "“There” is used here; “they’re” means they are",
        &[
            "_ is|are|was|were|isn't|aren't|has|have|will",
            "over|in|out _ $",
        ],
        &[],
    ),
    m(
        "en.mixed.your_you're",
        "your",
        "you're",
        "“You’re” (you are) is meant here; “your” means belonging to you",
        &[
            "_ a|an|the|so|too|really|just|always|never|also|still|probably *",
            "_ going|trying|supposed|allowed|likely|unable|required|expected|willing to",
            "_ looking|getting|talking|making|working|having|using|welcome|lucky|kidding|interested|ready|right|wrong|correct|gonna|in $|for|about|at|a|an|the|to|it|that|if|in|on|with",
        ],
        &[
            "_ very|always|just|so|too|still|never own|first|best|last",
            "_ a|the|an level|game|team|b|c",
            "of|in|for|on|with|to|from|at|by _ right|wrong|making|working|welcome|looking|in|getting",
            "_ right to|in|of",
        ],
    ),
    m(
        "en.mixed.your_you're",
        "you're",
        "your",
        "“Your” means belonging to you; “you’re” means you are",
        &[
            "_ own",
            "_ @owned $|and|in|of|on|to|is|was|are|were|with|for|as|at",
            "of|with|for|from|by|to|at|about|into|on|in _ !a|an|the|not|*ing|so|in|on|at|very|all|just|really|too|only|allowed|supposed|gonna|always|still|there|here|right|sure|able|*ed",
        ],
        &[
            "_ family|friends|students|patients|parents|money|customers",
            "what|who|thing|things|where|movie|film|state|place _",
        ],
    ),
    m(
        "en.mixed.whose_who's",
        "who's",
        "whose",
        "“Whose” means belonging to whom; “who’s” means who is",
        &[
            "_ @owned",
            "in|of|with|for|by|on|from|to _ !been|*ing|the|a|an|not|who",
        ],
        &["_ family|friends|patients|parents"],
    ),
    m(
        "en.mixed.whose_who's",
        "whose",
        "who's",
        "“Who’s” (who is or who has) is meant here; “whose” means belonging to whom",
        &[
            "_ been|gone|got|going|coming|trying|not|a|an|the|always|never|also|now|already|just|very|really *",
        ],
        &[
            "_ coming|very|always|now * *",
            "_ coming|going|very|now|not|always",
            "_ a|an|the|also *",
        ],
    ),
    // -- lose / loose / loss / lost ------------------------------------------
    m(
        "en.mixed.lose_loose",
        "loose",
        "lose",
        "“Lose” is the verb; “loose” means not tight",
        &[
            "@pron|who|not|people|patients|never|cannot|don't|didn't|doesn't|won't|should|must|shall _ weight|control|interest|money|sight|track|focus|hope|power|time|@poss|the|it|all|a|some|patience|confidence",
            "_ weight|sight|interest|patience|confidence|money|my|your|his|her|their|our|control",
        ],
        &["a|the|on|break|broke|let|cut|too|and|came|come|hung|with|of|is|are|was|were _"],
    ),
    m(
        "en.mixed.lose_loose",
        "looses",
        "loses",
        "“Loses” comes from “lose”; “loose” means not tight",
        &["_"],
        &[],
    ),
    m(
        "en.mixed.lose_loose",
        "loosing",
        "losing",
        "“Losing” comes from “lose”; “loose” means not tight",
        &["_"],
        &[],
    ),
    m(
        "en.mixed.lose_loose",
        "lose",
        "loose",
        "“Loose” means not tight; “lose” is the verb",
        &[
            "too|very|a|came|come|comes|break|broke|cut|let|tie _ $|clothes|clothing|ends|end|definition|soil|connection|tooth|and|from|on",
        ],
        &["_ and|on|from *"],
    ),
    m(
        "en.mixed.loss_lost",
        "lost",
        "loss",
        "“Loss” is the noun (a loss of); “lost” is the verb or adjective",
        &[
            "the|a|total|significant|complete|great|severe|any|no|with|to|and _ of",
            "weight|hair|blood|hearing|memory|bone|vision|sight|job|heat|muscle _ $|is|and|are|due",
            "at a _ $|for",
        ],
        &[
            "the|a|*ed|total|mean weight|blood _ in|during|by|from|after",
            "@be|@have * _",
            "@be|@have|get|got|to _",
            "the|half|total|more *? _ *",
            "the|of|that|less * _",
        ],
    ),
    m(
        "en.mixed.loss_lost",
        "lost",
        "loss",
        "“Loss” is the noun (a loss of); “lost” is the verb or adjective",
        &[
            "_ of",
            "weight|hearing|appetite|hair|bone|blood|visual|vision|memory|packet|job _ $|was|is|can|than|due|and|from|to|after|has|may",
            "differential|total|overall|with|to|of _ to|of follow-up|followup",
        ],
        &["time|he|she|they|we|i|have|has|had|much|money|all|what|is|was|are|were _ of"],
    ),
    m(
        "en.mixed.loss_lost",
        "loss",
        "lost",
        "“Lost” is the verb (we lost); “loss” is the noun",
        &[
            "@pron|who|team|has|had|@be|eventually|also|then|never|recently|nearly|almost|only _ @poss|all|only|*ly|both|some|significance|money|due|because|three|two|four|five|parents|weight|contact|confidence|interest|power|control|consciousness",
            "he|she|they|we|i|who _",
            "@have|he|she|we|they|who|i @adv? _ @det|@obj|weight|interest|money|control|contact",
            "were|was|are|been _ to follow-up|followup",
        ],
        &[
            "as|was|is|are|were|than|by|to|from|of|this|that|it|about|over _ *",
            "@be _ @poss|all|only|both|some|weight|control|due|power|*ly",
            "having|have|had|has|it _ of|in",
            "@have _ a|an|no|weight|interest|money",
        ],
    ),
    // -- who asks and what is accepted ----------------------------------------
    m(
        "en.mixed.accept_except",
        "accept",
        "except",
        "“Except” means apart from; “accept” is to say yes to",
        &[
            ", _ for|in|that|when|where|those|one|after|during|with|at|on|as|if|to|by",
            "*s|all|none|same _ in|for|when|those|where|after|during",
            ", _ *s $",
            "all|everyone|everybody|everything|everywhere|nothing|nobody|anything|anyone|any|none|always|never _ for|in|when|that|the|from|on|with|where|one|by",
        ],
        &[
            "to|and|you|we|they|i|not|will|would|could|should|must|can|people|patients|countries|parents|users|others|participants|individuals|companies|women|men|students _",
            "@modal|to * _",
            "_ that|in|with|by|on|at the|a|this|their|it|they|we",
            "all|never|always|none|anyone _ the|that|one",
            "@modal|to|we|they|i|you all|always|never _",
            "_ in|on|by|with *",
        ],
    ),
    m(
        "en.mixed.accept_except",
        "except",
        "accept",
        "“Accept” is to say yes to; “except” means apart from",
        &[
            "to|@modal|we|they|you @adv? _ @det|@obj|payment*|responsibility|invitations|new|change|changes|patients",
            "to|will|would|cannot|can't _ $",
        ],
        &[
            "not|to|do|don't _ in|on|for|by|with|to|as|when|if|that|the|a|this|those|these|my|his|her",
            "you|they|we|it _",
        ],
    ),
    m(
        "en.mixed.accept_except",
        "excepted",
        "accepted|expected",
        "“Accepted” means agreed to; “excepted” means left out",
        &[
            "widely|generally|commonly|universally|largely|well|be|been|is|was|were|are|we|i|they|he|she _",
        ],
        &[],
    ),
    m(
        "en.mixed.accept_except",
        "expect",
        "except",
        "“Except” means apart from; “expect” is to think something will happen",
        &[
            "all|everyone|everybody|everything|everywhere|nothing|nobody|none|anything _ for|in|when|the|from|on|with|where|one|by",
            ", _ for|in|when",
            "^_ for|when|in",
        ],
        &[
            "all|nothing|everything _ the|from|one",
            "to|@modal|@pron all _",
            "_ in|on|when *",
        ],
    ),
    m(
        "en.mixed.advice_advise",
        "advice",
        "advise",
        "“Advise” is the verb; “advice” is the noun",
        &[
            "i|we|they|would|should|will|can|strongly|not|must|please|may|could|doctors|cannot @adv? _ @det|@obj|that|against|patients|people|to|on|readers|anyone|caution",
        ],
        &["i|we|they _ that|on|to|the|a|this|all|against", "not _"],
    ),
    m(
        "en.mixed.advice_advise",
        "adviced",
        "advised",
        "The verb is “advise”, so it is “advised”",
        &["_"],
        &[],
    ),
    m(
        "en.mixed.advice_advise",
        "advise",
        "advice",
        "“Advice” is the noun; “advise” is the verb",
        &[
            "give|gave|given|gives|giving|seek|sought|seeking|provide|provided|provides|providing|medical|legal|expert|professional|dietary|take|took|taking|follow|followed|following|offer|offers|offered|ask|asked|asking|get|got|receive|received|for|of|the|this|that|any|no|much|more|with|on _ !@obj|@det|that|against|patients|people|caution",
            "the|this|any|some _ of|from|given|on|about|to|is|was",
        ],
        &[
            "_ people|the|a|that",
            "that|ask|asked|for|of|on|the _ and|or",
            "offer|follow|provide and|or _",
        ],
    ),
    m(
        "en.mixed.whether_weather",
        "weather",
        "whether",
        "“Whether” is used for a choice or a question; “weather” is rain and sun",
        &[
            "determine|determined|determining|know|knew|known|see|decide|decided|deciding|ask|asked|asking|investigate|investigated|examine|examined|test|tested|assess|assessed|evaluate|evaluated|wonder|wondered|explore|explored|clear|unclear|unknown|understand|question|discuss|consider|considered|check|checked|sure|matter|depending on? _",
            "_ it|they|he|she|there|you|we|i @modal|@have|*s|are|were|do|did|need|want",
            "_ this|these|that|or @modal|is|was|are|were|has|have|not",
            "as to|of|on|about|or _ or|the|a|it|they|we|he|she|there|this|these|you",
            "_ or not",
        ],
        &[
            "to|can|could|will _ the|this|these",
            "of|on|about|or _ or|the|a|we|he|she",
            "the|bad|good|hot|cold|severe|this|to|and|space|local|in|by|with|wet|dry|warm _",
            "test|see|consider|check|understand|know|discuss _ !it|they|he|she|there|or|a|the|we|you|this|these",
        ],
    ),
    m(
        "en.mixed.whether_weather",
        "weather",
        "whether",
        "“Whether” is used for a choice or a question; “weather” is rain and sun",
        &[
            "_ they|it|he|she|we|there|or|patients|participants|differences|*ing|increased",
            "determines|defined|decides|indicate|indicates|demonstrate|predicting|predict|tracked|depend|track|study|identify|establish|verify|confirm|analyzed|analysed|testing|assessing|determined on|by|if? _",
            "to|of|and|on|by|about|as _ the|a|an|these|this * *? *? *s|is|was|were|are|has|have|had|can|would|could|will",
            "although|also _",
        ],
        &[
            "the|bad|good|cold|hot|this|with|in|when|because|rough|severe|poor|if|unless|how _ they|it|he|she|we|there|or",
            "to|can|could _ the|a|this|these|it",
            "_ patients|*ing|increased",
            "@prep|and|study _ *",
        ],
    ),
    m(
        "en.mixed.whether_weather",
        "whether",
        "weather",
        "“Weather” is rain and sun; “whether” is used for a choice",
        &[
            "the|bad|cold|hot|severe|extreme|warm|wet|dry|good|nice|rainy|sunny|windy|adverse|stormy|winter|summer _ $|conditions|forecast*|was|is|and|events|station*|patterns|data|report*",
            "_ forecast*|station|stations|report",
        ],
        &[
            "_ report|data|conditions|events|patterns is|was|were|are|from|of|can|have|on",
            "good|the _ data|events|patterns",
        ],
    ),
    // -- principal, lead, passed ----------------------------------------------
    m(
        "en.mixed.principal_principle",
        "principle",
        "principal",
        "“Principal” means main; a “principle” is a rule or an idea",
        &[
            "_ component*|investigator*|axis|axes|cause|causes|reason|source|aim|role|author*|findings|finding|outcome|diagnosis|objective|coordinate*|curvature*|stratum|stresses|mechanism|types|components",
        ],
        &["in|this|a|first|the _ role|mechanism|cause", "in _"],
    ),
    m(
        "en.mixed.principal_principle",
        "principal",
        "principle",
        "A “principle” is a rule or an idea; “principal” means main",
        &[
            "in _ $|be|it|the|this|we|they|a|all|any|possible|and",
            "basic|guiding|underlying|moral|ethical|precautionary|scientific|theoretical|general|design|working|uncertainty _ $|of|is|was|that|behind|for|in|and",
            "the|this|a _ behind|that",
        ],
        &[],
    ),
    m(
        "en.mixed.principal_principle",
        "principals",
        "principles",
        "“Principles” are rules or ideas; “principals” are heads of schools",
        &[
            "basic|guiding|underlying|moral|ethical|scientific|theoretical|general|design|key|core|fundamental|first|legal|same _",
            "_ of good|the|design|science|physics|biology|justice|equality|democracy|management|ethics|care",
        ],
        &["_ of the", "key|core|general|same|first _ !of|for|behind|$"],
    ),
    m(
        "en.mixed.lead_led",
        "lead",
        "led",
        "The past of “lead” is “led”",
        &[
            "has|have|had|was|were|been|having|is|are @adv? _ to|by|into",
            "has|have|had @adv? _ a|an|the|us|them|many|some|researchers|me|him",
            "^this|it|he|she _ to|the|a",
            "study|trial|team|project|group|research _ by",
        ],
        &[
            "have|has|had|having the|a _",
            "it|he|she _ the|a|to",
            "have|had _ a",
            "^* it|he|she _",
        ],
    ),
    m(
        "en.mixed.lead_led",
        "lead",
        "led",
        "The past of “lead” is “led”",
        &[
            "^this|the|their|its|his|her|*ion *ion|*ment|*ity|*ness|*ism|discovery|study|finding|approach|popularity|process|success|change|loss|deletion|treatment _ to",
            "that|which|it|this *ly _ to",
            "he|she|it _ to|the",
        ],
        &[
            "*s|and|of|or|can|may|will|could|would|to|might|did|does|do *? *? _",
            "that|which *ly _",
            "make|makes|made|let|lets|help|helped|have|had he|she|it _",
        ],
    ),
    m(
        "en.mixed.lead_led",
        "led",
        "lead",
        "The base form is “lead”; “led” is the past",
        &[
            "to|may|might|can|could|will|would|should|must|cannot|not|did|didn't|doesn't|don't|does also? _ to|the|a|an|in|@obj|people",
        ],
        &[
            "also|not _",
            "due|compared|similar|according|belonging|related|contrast to _",
            "to _ in",
        ],
    ),
    m(
        "en.mixed.past_passed",
        "passed",
        "past",
        "“Past” is about time or place; “passed” is the verb",
        &[
            "in|over|during|for|from|throughout|within|of the _ @count|#|year|years|decade|decades|century|week|weeks|month|months|few|couple|half|$",
            "go|goes|went|going|walk|walked|walking|drove|drive|ran|run|look|looked|get|got|moved|half|just|way|far _ the|a|@poss|that|this|it|me|him|them",
            "in the _ $|and",
        ],
        &["just|got|get _"],
    ),
    m(
        "en.mixed.past_passed",
        "past",
        "passed",
        "“Passed” is the verb; “past” is about time or place",
        &[
            "has|have|had|having|was|were|be|been|he|she|they|we|i|who @adv? _ away|the|by|on|through|to|over|down|his|her|their|out|since|a|my",
            "_ away",
        ],
        &[
            "was|were|be|been|have|had|has|is|well|and _ the|his|her|their|by|a|my|on|to|down",
            "@pron _ the|by|a|to",
        ],
    ),
    m(
        "en.mixed.quiet_quite",
        "quiet",
        "quite",
        "“Quite” means rather; “quiet” means without noise",
        &[
            "@be|also|does|look|looks|seems|seem|appears|was|found-to-be _ *ly|limited|high|homogeneous|wide|flawed|true|predictable|gentle|amazing|*al|*ive|*ous|*able|*ic|*ing|*ful|*ed",
            "_ *ly|like|limited|high|a|an|the",
            "actually|i|to|also _ *ed|*ly",
            "@be|not|also|still|and|has|have|become|seems|seem|looks|with|become|it _ a|an|the|different|similar|good|well|often|high|low|large|small|common|easy|difficult|clear|interesting|important|simple|sure|possible|some|likely|complex|long|short|few|significant|useful|strong|obvious|expensive|new|popular|old|hard",
            "_ a few|bit|lot|while|number|good",
            "_ different|similar|often|difficult|likely|obvious|significant|sure|interesting|easy|complex",
        ],
        &[
            "to _",
            "_ *ly? and|but",
            "the|a|its|his|her|very|too|so|and|more|with|,|in|of _",
            "_ during|evening*|morning*|moving|living|*ing",
            "keep|kept|stay|stays|stayed|be _",
            "@be|look|looks _ the|a|an|*ed",
            "the|and|a _ a|an|the|old|new|good|strong|small|simple|long|few|interesting|difficult",
        ],
    ),
    m(
        "en.mixed.quiet_quite",
        "quite",
        "quiet",
        "“Quiet” means without noise; “quite” means rather",
        &[
            "be|keep|kept|stay|stayed|very|too|so|peace|remain|remained and? _ $|place|room|and",
            "a|the _ place|room|area|life|street|moment|night|environment|neighbourhood|neighborhood|corner|voice",
        ],
        &["a _ life|night|moment *"],
    ),
    // -- were / where / wear ---------------------------------------------------
    m(
        "en.mixed.were_where",
        "where",
        "were",
        "“Were” is the past of “are”; “where” is about a place",
        &[
            "they|we|you|there|which|who|these|those|that _ @done|not|also|no|then|in|at|a|all|significantly|only|given",
            "patients|participants|results|data|samples|groups|patients|subjects|students|children|women|men|people|respondents|mice|cells|studies|differences|variables|interviews|questionnaires|measurements|values|analyses|tests|models|experiments|criteria|outcomes|levels|articles|findings _ *ed|not|also|then|found|taken|given|significantly|excluded",
        ],
        &[
            "findings|results|studies _ increased|decreased|reduced|elevated|added *",
            "_ needed|applicable|possible|indicated|required|specified|noted|stated|desired|applied|used $",
            "_ *ed *s|*ion|*ment",
            "* _ *ed @things|by|participants|samples|to|in|with|and|as|from|for|data",
            "there|this|those|that|you|we|they|these|which|who|results|data _ all|in|at|a|no|only|not|also|then|given",
            "know|knew|see|sure _",
        ],
    ),
    m(
        "en.mixed.were_where",
        "where",
        "were",
        "“Were” is the past of “are”; “where” is about a place",
        &[
            "*s _ *ed|not|also|taken|found|then|significantly $|in|by|with|for|to|from|using|at|as|and|on|that|*ed",
            "*s _ simply|then|previously|subsequently|randomly|significantly|further *ed",
            "tissues|cells|costs|images|tests|measures|traits|we|they|differences _ not|also",
            "was|is|and|which|but|significant|no *? *? *? _ obtained|observed|performed|calculated|used|collected|recorded|measured|analyzed|analysed|assessed|included|excluded|conducted",
        ],
        &[
            "_ *ed|not|also|taken|found *s|*ion|*ment",
            "this|is|was|always|cases|case|areas|places|regions|countries|settings|situations|instances|circumstances|sites|conditions|contexts|points|others|scenes|scenarios|locations|parts|has|us _",
            "_ also|not|then|found|*ly the|a|*ed|to",
        ],
    ),
    m(
        "en.mixed.were_where",
        "were",
        "where",
        "“Where” is about a place; “were” is the past of “are”",
        &[
            "* _ @pron *ed|*s|was|were|can|could|will|would|had|have|has|are|is|should|must|may|do|did",
            "area|place|point|case|situation|region|country|city|house|setting|setup|stage|position|location|site|step|world|society|town _ it|they|we|he|she|there|you|i|people|the|a|each|both",
            "know|knew|wonder|wondered|see|show|decide|find|exactly|everywhere|anywhere|somewhere|explain|describe _ it|they|we|he|she|the|you|i|to|this",
            "^_ is|are|was|does|do|did|can|have|has",
        ],
        &[
            "as|nor|neither|so|than|how|what|who|if|only|or|and|why|when|that|which _",
            "^_ *",
            "* _ the|a|both|each|people",
            "find|show|see|describe _ the",
            "^_ it|they|we|the",
        ],
    ),
    m(
        "en.mixed.were_where",
        "where",
        "wear",
        "“Wear” is to have clothes on; “where” is about a place",
        &[
            "to|must|should|can|will|always|not|they|we|people|i|you|patients|who _ a? mask|masks|glasses|clothes|clothing|shoes|gloves|uniforms|uniform|helmet|helmets|jewellery|jewelry|hat",
        ],
        &[],
    ),
    // -- to / too / two ----------------------------------------------------------
    m(
        "en.mixed.to_too",
        "to",
        "too",
        "“Too” means more than enough, or also; “to” is a direction or goes with a verb",
        &[
            "way _ much|many|long|late|early|far|seriously|big|expensive",
            "still|bit|few|it's|little|far|appears|appear|seems|seem|considered|not|just|also _ limited|small|large|high|low|long|big|late|early|difficult|hard|easy|expensive|complex|complicated|weak|strong|old|young|good|bad|many|seriously",
            "@be _ high|low|long|short|slow $|for",
            "@be _ limited|small|large|big|late|difficult|expensive|complex|complicated|weak|strong|old|young|bad|early|far|broad",
            "_ much|many times|for|of",
            "is|are|was|were|be|been|far|way|much|it's|it|not|seems|become|becomes|became|just _ small|large|high|low|long|short|big|late|early|difficult|hard|easy|expensive|complex|complicated|weak|strong|old|young|slow|fast|few|many|heavy|narrow|broad|often $|to|for",
            "far|way|there|are|is|was|were|have|has|had|not|takes|took|with|spend|spent|using|it's _ much|many|few|little",
            "^_ much|many|few|often|little",
            "me|you|them|him|her|us _ $",
            "_ much|many|little time|money|information|work|noise|people|things|data|space|attention|effort",
        ],
        &[
            "but|and also _",
            "also _ high|low|large|small",
            "_ large|small|high|low|great|limited|strong|weak|early|late|old|young|good|bad|difficult|complex extent|degree|and|or|*s|in|than|population*|*ion|*ing",
            "due|leading|according|*ing _ low|high|small|large|early|late|good|long|bad|weak|strong|limited|complex|difficult|heavy|old|young|near|many",
            "from *? *? _",
            "_ much|many of|for|times",
            "me|you|them|him|her|us _",
            "is|are|was|were|due|compared|leads|led|lead|applied|have|has|had|related|not _ many|much|few|little",
            "_ much|many people|data|work|things|attention",
            "*er|more|from _",
            "low|high|small|large|easy|moderate|medium|weak _",
            "up|down|close|due|as * _",
        ],
    ),
    m(
        "en.mixed.to_too",
        "too",
        "to",
        "“To” is used here; “too” means more than enough, or also",
        &[
            "due|according|compared|able|unable|want|wants|wanted|need|needs|needed|order|going|used|try|tried|trying|ought|related|refers|refer|leads|lead|led|likely|supposed|begin|began|decided|relative|respect|addition|contrast|allowed|possible|important|necessary|difficult|useful|similar|corresponding|contribute|contributes|listen|go|went|come|came|return|returned _ !much|many|few|little|far|late|early|long|often|high|low|soon|quickly|hard|fast|deep|deeply|close|heavily|*ly|bad|and|but|as|in|for|when|with|if|because|big|small|strongly|$|good|well|easy|easily",
            "_ be|get|find|make|ensure|determine|avoid|provide|obtain|understand|show|improve|reduce|increase|achieve",
        ],
        &[
            "_ its|it's",
            "_ dramatic|dramatically|much|further",
            "@pron|they|that|this|these|those|people|can|could|will|should|must|may|which|who|there _ be|get|find|make|show|the|provide|improve|increase|reduce|avoid|achieve|understand",
            "likely|similar|difficult|possible|important|useful|led|needed|went|came|come _",
        ],
    ),
    m(
        "en.mixed.to_too",
        "too",
        "to",
        "“To” is used here; “too” means more than enough, or also",
        &[
            "*ed|*able|*s|*ion|*ing|*ity|equally|prior|close|next|up|mice|visits|patients|access|time _ the|@poss|a|an|be|this|these|*ed|reach|help|antagonize|assess|test|identify|make|do|have|which|other|another|patients|all",
        ],
        &[
            "@pron|this|that|so|note|those|is|was|others|patients|has|as|men|women|times|always|sometimes|here|works|*ing _",
            "_ a|have|make|do",
            "_ *ed",
            "access|time|children|mice _ be|do",
        ],
    ),
    m(
        "en.mixed.to_too",
        "to",
        "two",
        "“Two” is the number",
        &[
            "the|these|those|our|of|between|all|other|first|last|only|following|and _ groups|studies|methods|variables|conditions|types|sets|samples|categories|approaches|datasets|countries|authors|scales|main|different|independent",
            "one or _ $|of|@things",
            "_ or three",
            "_ hundred|thousand|million",
        ],
        &[
            "*ty _ hundred|thousand|million",
            "sixty|twenty|fifty|thirty|forty _",
            "only|of|first|last|other|and|all|following|those|our|between _ groups|studies|methods|variables|conditions|types|sets|samples|different|independent|main|categories|countries|datasets|approaches|authors|scales",
            "*ed|#|hundred|thousand|million|up|from|from|close|equal|amounted|due|next|down _ hundred|thousand|million",
            "#|one|two|thousand|million _",
        ],
    ),
    m(
        "en.mixed.to_too",
        "too",
        "two",
        "“Two” is the number",
        &[
            "the|these|those|our|of|between|all|in|by|for|at _ @things",
            "one or _ $|of",
            "_ or three",
            "_ of the|these|them|our",
            "_ hundred|thousand|weeks|years|months|days|hours",
        ],
        &[],
    ),
];

/// More pairs, where a few contexts say it all.
const MORE: &[Mixed] = &[
    m(
        "en.mixed.extent_extend",
        "extend",
        "extent",
        "“Extent” is the noun (to some extent); “extend” is the verb",
        &[
            "to what|some|which|this|that|certain _",
            "to a|an|the some|certain|large|great|greater|lesser|limited|same|full|considerable|significant _",
            "the|full|large|great|greater|certain|what|some _ of|that|$",
            "the _ to which|what",
        ],
        &[],
    ),
    m(
        "en.mixed.extent_extend",
        "extent",
        "extend",
        "“Extend” is the verb; “extent” is the noun",
        &["to|@modal|we _ @det|beyond|from|our|over|previous|existing|further"],
        &[],
    ),
    m(
        "en.mixed.belief_believe",
        "believe",
        "belief",
        "“Belief” is the noun; “believe” is the verb",
        &[
            "the|a|my|his|this|common|religious|strong|general|widespread|firm|popular|personal|false|our _ that|is|was|of|system|systems|$",
            "their|your|her _ is|was|system|systems|$",
        ],
        &[
            "make|makes|made|making|let|lets|do|does|did * _",
            "do|does|did the|a * _",
        ],
    ),
    m(
        "en.mixed.belief_believe",
        "belief",
        "believe",
        "“Believe” is the verb; “belief” is the noun",
        &[
            "we|they|i|you|who|not|don't|didn't|doesn't|@modal|strongly|firmly _ that|in|it|this|the|they|we|he|she|there|these",
        ],
        &[],
    ),
    m(
        "en.mixed.belief_believe",
        "believes",
        "beliefs",
        "“Beliefs” is the noun; “believes” is the verb",
        &[
            "their|these|those|our|my|your|religious|cultural|political|personal|false|health|traditional|core _ $|that|about|and|in|are|were|on|or|of|regarding",
        ],
        &[],
    ),
    m(
        "en.mixed.proof_prove",
        "proof",
        "prove",
        "“Prove” is the verb; “proof” is the noun",
        &[
            "to|can|will|cannot|could|not|must|would|may|might|should|can't|we|they|don't|didn't _ that|@det|it|to|otherwise|useful|difficult|beneficial|effective|how|whether",
        ],
        &["due|as|close|similar|related|contrast|addition to _"],
    ),
    m(
        "en.mixed.proof_prove",
        "prove",
        "proof",
        "“Proof” is the noun; “prove” is the verb",
        &[
            "the|a|no|any|scientific|clear|sufficient|final|living|formal|mathematical|more|enough _ of|that|$|is|was|for",
        ],
        &[],
    ),
    m(
        "en.mixed.life_live",
        "live",
        "life",
        "“Life” is the noun; “live” is the verb",
        &[
            "daily|everyday|my|his|her|their|our|your|whole|private|normal|married|adult|working|student|social _ $|is|was|expectancy|satisfaction|quality|and|as",
            "quality of _ $|in|and|is|was|for|among|after",
        ],
        &[
            "letting|let|*ing her|him|his _ $",
            "help|helps|let|make|see|made|watch|her|him|to|we|they|people|you|i my|his|her|their|our|your _",
        ],
    ),
    m(
        "en.mixed.life_live",
        "life",
        "live",
        "“Live” is the verb; “life” is the noun",
        &["we|they|i|you|people|who|patients _ in|with|at|near|on|under|alone|together|longer"],
        &["to|for|gave|give|gives|of|in you|people|patients _"],
    ),
    m(
        "en.mixed.choice_choose",
        "choose",
        "choice",
        "“Choice” is the noun; “choose” is the verb",
        &[
            "the|a|no|his|my|this|good|best|first|another|our|difficult|personal _ of|$|is|was|between|for|to",
        ],
        &["let|made|make|help|and|or|can|did|do|does|should|would|will the|this|my|his|a *? _"],
    ),
    m(
        "en.mixed.choice_choose",
        "choose",
        "chosen",
        "After “have” or “be”, use “chosen”",
        &["has|had|was|were|been|have @adv? _ @det|by|as|for|because|to|not|based|randomly"],
        &[],
    ),
    m(
        "en.mixed.choice_choose",
        "chose",
        "choose",
        "“Choose” is the base form; “chose” is the past",
        &[
            "to|will|can|could|would|did|didn't|don't|doesn't|not|may|should|must|might|cannot @adv? _",
        ],
        &[],
    ),
    m(
        "en.mixed.analysis_analyse",
        "analysis",
        "analyse|analyze",
        "“Analyse” (or “analyze”) is the verb; “analysis” is the noun",
        &["to|we|can|will|then|could|must _ the|this|these|our|whether"],
        &[
            "due|prior|according|subjected|similar|compared|addition|contrast|relation|respect|related|applied|back|subject|used|submitted|next|central|key|contribute|contributed|relevant to _",
        ],
    ),
    m(
        "en.mixed.analysis_analyses",
        "analyses",
        "analysis",
        "“Analyses” is the plural; here it is one “analysis”",
        &[
            "a|an *al|*ed|*ing|*ive|*ic|*ion|data|statistical _",
            "a|an|another|each|every statistical|further|additional|detailed|separate|thorough|new|thematic|regression? _ $|of|was|is|to|in|with|for|that|and",
        ],
        &["_ *ed|were|are|have"],
    ),
    m(
        "en.mixed.different_difference",
        "different",
        "difference",
        "“Difference” is the noun; “different” is the adjective",
        &[
            "the|a|no|any|big|main|only|major|large|clear|statistical|slight significant|statistical|clear|big|major|main? _ between",
            "the|a|no|any|big|main|only|major|large|clear significant|main|major|big|clear? _ in the|terms|means|mean",
            "no|any significant _ was|were|$",
            "no|any _ was|were",
            "the|only|main _ is|was that|the",
        ],
        &[],
    ),
    m(
        "en.mixed.different_difference",
        "difference",
        "different",
        "“Different” is the adjective; “difference” is the noun",
        &[
            "two|many|several|various|completely|totally|very|slightly _ *s",
            "very|completely|quite|totally|entirely|slightly|significantly|markedly _ from|$|than",
            "is|are|was|were not|significantly? _ from|than",
            "many|several|two|three|four|these|of|in|for|at|with _ types|kinds|ways|groups|methods|countries|levels|approaches|categories|models|parts|people|ages|studies|times|areas|aspects|languages|cultures",
        ],
        &["_ is|was|has|as|across|versus"],
    ),
    m(
        "en.mixed.importance_important",
        "importance",
        "important",
        "“Important” is the adjective; “importance” is the noun",
        &[
            "very|really|extremely|therefore|equally|particularly|especially|so|is|are|it's _ to|that|for|because|in",
            "very|really|extremely|also|therefore _ $",
            "an|most|more|less _ role|part|factor|aspect|thing|point|question|issue|step",
        ],
        &["is _ of"],
    ),
    m(
        "en.mixed.importance_important",
        "important",
        "importance",
        "“Importance” is the noun; “important” is the adjective",
        &[
            "the|utmost|clinical|relative|increasing|growing|vital _ of",
            "is|are|was|were|be of great|particular|high|utmost|major? _ $|to|for|in|because",
        ],
        &[
            "one|some|all|many|most|because of _",
            "is|are|was|were of _",
        ],
    ),
    m(
        "en.mixed.presence_present",
        "present",
        "presence",
        "“Presence” is the noun; “present” means here or now",
        &[
            "the|by _ of a|an|the|these|this|such|any|other|both|high|low|many|several",
            "in|by the _ of",
        ],
        &["at the _ of"],
    ),
    m(
        "en.mixed.absence_absent",
        "absent",
        "absence",
        "“Absence” is the noun; “absent” is the adjective",
        &["the|an|complete|in|by|to _ of"],
        &[],
    ),
    m(
        "en.mixed.independent_independence",
        "independence",
        "independent",
        "“Independent” is the adjective; “independence” is the noun",
        &[
            "an|two|three|is|are|were|was|as _ variable|variables|predictor*|factor*|sample*|t-test*|study|studies|reviewers|risk|of|from",
        ],
        &["is|was|are|were|an|as _ of|from"],
    ),
    m(
        "en.mixed.evidence_evident",
        "evident",
        "evidence",
        "“Evidence” is the noun; “evident” is the adjective",
        &[
            "no|strong|little|some|any|sufficient|enough|limited|further|scientific|clinical|empirical|the _ that|of|for|to|suggests|suggest|shows|supports|supporting|is|on|from",
        ],
        &["clinical _ in|to|from"],
    ),
    m(
        "en.mixed.response_respond",
        "respond",
        "response",
        "“Response” is the noun; “respond” is the verb",
        &[
            "in _ to",
            "the|a|no|an|immune|dose|treatment|inflammatory|stress _ $|to|rate|rates|was|of|variable|time|times",
        ],
        &["make|let|help|did|do|does|have|how the|a|immune|stress *? _"],
    ),
    m(
        "en.mixed.response_respond",
        "response",
        "respond",
        "“Respond” is the verb; “response” is the noun",
        &[
            "to|@modal|not|who|patients|people|they|we @adv? _ to|positively|differently|well|quickly|appropriately",
        ],
        &[
            "related|due|similar|compared|relation|relative|leading|regard|addition|contribute|contributes|linked|leads|lead|led|respect|corresponding|contrast|according|associated|prior|*ing|specific|*ed to _",
            "to|patients|not|people @adv? _ to",
        ],
    ),
    m(
        "en.mixed.success_succeed",
        "success",
        "succeed",
        "“Succeed” is the verb; “success” is the noun",
        &[
            "will|can|could|would|must|didn't|cannot|may|might|don't|not|doesn't @adv? _ in|at|with|$",
            "able|want|wants|wanted|likely|trying|failed|hope|need|order to _",
        ],
        &[],
    ),
    m(
        "en.mixed.statistical_statistically",
        "statistical",
        "statistically",
        "Before an adjective, write “statistically”",
        &["_ significant|different|equivalent|insignificant"],
        &[],
    ),
    m(
        "en.mixed.statistical_statistically",
        "statically",
        "statistically",
        "“Statically” means without moving; “statistically” is about statistics",
        &["_ significant|different|insignificant|analysed|analyzed"],
        &[],
    ),
    m(
        "en.mixed.causal_casual",
        "casual",
        "causal",
        "“Causal” is about causes; “casual” means relaxed or not planned",
        &[
            "_ inference|inferences|effect|effects|link|links|pathway|pathways|mechanism|mechanisms|factor|factors|association|associations|model|models|agent|role|diagram*|chain|estimate*|variant*|gene|genes|interpretation|direction|estimand*",
            "_ relationship|relationships|relation|relations between|of|cannot|could|can",
        ],
        &[],
    ),
    m(
        "en.mixed.causal_casual",
        "causal",
        "casual",
        "“Casual” means relaxed or not planned; “causal” is about causes",
        &[
            "_ clothes|clothing|dress|sex|wear|conversation|dining|worker*|labour|leave|partner*|encounter*",
        ],
        &[],
    ),
    m(
        "en.mixed.confidence_confident",
        "confident",
        "confidence",
        "“Confidence” is the noun, as in “confidence interval”",
        &["_ interval|intervals|level|levels|limit|limits|region"],
        &[],
    ),
    m(
        "en.mixed.confident_confidant",
        "confidant",
        "confident",
        "“Confident” means sure; a “confidant” is someone you trust with secrets",
        &[
            "@be|more|very|feel|feels|felt|not|quite|so|less _ !of|to|for|and",
            "_ that",
        ],
        &[],
    ),
    m(
        "en.mixed.incidence_incidents",
        "incidents",
        "incidence",
        "“Incidence” is how often something happens; “incidents” are events",
        &[
            "_ rate|rates",
            "high|higher|low|lower|increased|increasing|decreased|cumulative|annual|overall|the _ of cancer|diabetes|disease|stroke|infection|infections|complications|obesity|asthma|dementia|depression|adverse",
        ],
        &[],
    ),
    m(
        "en.mixed.instance_incidence",
        "incidence",
        "instance",
        "“For instance” means for example",
        &["^for _"],
        &[],
    ),
    m(
        "en.mixed.access_assess",
        "access",
        "assess",
        "“Assess” is to judge or measure; “access” is to get to something",
        &[
            "to|we|will|further @adv? _ whether|how|if|efficacy|validity|differences",
            "to|we|will|further @adv? _ the effect|effects|impact|impacts|efficacy|relationship|association|validity|quality|risk|risks|severity|reliability|influence|effectiveness|role|extent|degree|differences|performance|feasibility|safety|correlation|significance|suitability|accuracy|contribution|prevalence",
        ],
        &["_ if|how *", "barrier|barriers to _"],
    ),
    m(
        "en.mixed.access_assess",
        "asses",
        "assess",
        "“Assess” is written with two double s’s",
        &[
            "to|we|will|can|could|also|not|should|they|may|that|which|and|must|would|then|i|better|further _",
        ],
        &[],
    ),
    m(
        "en.mixed.access_excess",
        "excess",
        "access",
        "“Access” is the way in; “excess” is too much",
        &[
            "have|has|had|having|gain|gained|gaining|get|got|easy|open|free|internet|equal|unlimited|better|direct _ to",
        ],
        &[],
    ),
    m(
        "en.mixed.access_excess",
        "access",
        "excess",
        "“In excess of” means more than",
        &["in _ of"],
        &[],
    ),
    m(
        "en.mixed.adverse_averse",
        "averse",
        "adverse",
        "“Adverse” means harmful; “averse” means unwilling",
        &[
            "_ effect|effects|event|events|reaction|reactions|outcome|outcomes|impact|impacts|drug|weather|condition*|consequence*",
        ],
        &[],
    ),
    m(
        "en.mixed.adverse_averse",
        "adverse",
        "averse",
        "“Averse” means unwilling; “adverse” means harmful",
        &[
            "risk|loss _ $|and|individuals|people|investors|to|than|behaviour|behavior",
            "@be not? _ to *ing|risk|risks",
        ],
        &[],
    ),
    m(
        "en.mixed.elicit_illicit",
        "illicit",
        "elicit",
        "“Elicit” is to bring out; “illicit” means illegal",
        &["to|@modal|not|which|also _ @det|response*|information|strong|different|similar"],
        &["_ @det drug*"],
    ),
    m(
        "en.mixed.elicit_illicit",
        "elicit",
        "illicit",
        "“Illicit” means illegal; “elicit” is to bring out",
        &["_ drug|drugs|substance|substances|trade|trafficking|affair|activities|opioid*"],
        &["to|not|can|could|which|may|will|and|that|or|also _"],
    ),
    m(
        "en.mixed.discrete_discreet",
        "discreet",
        "discrete",
        "“Discrete” means separate; “discreet” means careful not to attract attention",
        &[
            "_ value|values|variable|variables|step|steps|event|events|unit|units|category|categories|data|time|choice|element|elements|distribution*|mathematics|points|groups|entities|stages|set|sets|model|models|random|state|states|number|numbers",
        ],
        &[],
    ),
    m(
        "en.mixed.discrete_discreet",
        "discrete",
        "discreet",
        "“Discreet” means careful not to attract attention; “discrete” means separate",
        &[
            "be|very|more|was|is|remain|being _ about",
            "a _ inquiry|enquiry|manner",
        ],
        &[],
    ),
    m(
        "en.mixed.complementary_complimentary",
        "complimentary",
        "complementary",
        "“Complementary” means going well together; “complimentary” means praising or free",
        &[
            "_ medicine|therapy|therapies|approach|approaches|method|methods|information|role|roles|strengths|skills|dna|sequence*|to|analysis|analyses|data|function*|angle*|colour*|color*",
            "_ and alternative",
        ],
        &[],
    ),
    m(
        "en.mixed.complementary_complimentary",
        "complementary",
        "complimentary",
        "“Complimentary” means free or praising; “complementary” means going well together",
        &["_ breakfast|drink|drinks|ticket|tickets|copy|wifi|wi-fi|remarks|coffee"],
        &[],
    ),
    m(
        "en.mixed.complementary_complimentary",
        "compliment",
        "complement",
        "“Complement” is to complete; “compliment” is to praise",
        &[
            "_ each other",
            "to|which|that|@modal|also|results|findings|methods|they|data _ existing|previous|current|traditional",
            "to|can|will|results|findings|data|methods _ the|these|this|our results|findings|data|analysis|analyses|existing|quantitative|qualitative",
        ],
        &[],
    ),
    m(
        "en.mixed.complementary_complimentary",
        "complement",
        "compliment",
        "“Compliment” is praise; “complement” completes something",
        &["pay|paid|pays|paying a|me|him|her? a|the? _"],
        &[],
    ),
    m(
        "en.mixed.trial_trail",
        "trail",
        "trial",
        "“Trial” is a test; a “trail” is a path",
        &[
            "clinical|randomised|randomized|controlled|pilot|crossover|cross-over|multicentre|multicenter|double-blind|placebo-controlled|phase _",
            "_ and error",
            "phase i|ii|iii|iv|1|2|3 _",
        ],
        &[],
    ),
    m(
        "en.mixed.trial_trail",
        "trails",
        "trials",
        "“Trials” are tests; “trails” are paths",
        &[
            "clinical|randomised|randomized|controlled|crossover|cross-over|drug|vaccine|cancer|treatment _",
        ],
        &[],
    ),
    m(
        "en.mixed.regimen_regiment",
        "regiment",
        "regimen",
        "A “regimen” is a plan of treatment; a “regiment” is soldiers",
        &[
            "treatment|dosing|dose|dosage|exercise|drug|chemotherapy|training|medication|therapeutic|antibiotic|insulin|fitness _",
        ],
        &[],
    ),
    m(
        "en.mixed.regimen_regiment",
        "regiments",
        "regimens",
        "“Regimens” are plans of treatment; “regiments” are soldiers",
        &[
            "treatment|dosing|dose|dosage|exercise|drug|chemotherapy|training|medication|therapeutic|antibiotic|insulin _",
        ],
        &[],
    ),
    m(
        "en.mixed.mucous_mucus",
        "mucus",
        "mucous",
        "“Mucous” is the adjective (mucous membrane); “mucus” is the noun",
        &["_ membrane|membranes"],
        &[],
    ),
    m(
        "en.mixed.prostate_prostrate",
        "prostrate",
        "prostate",
        "The “prostate” is a gland; “prostrate” means lying flat",
        &["_ cancer|gland|specific|biopsy|surgery|carcinoma|tissue|volume"],
        &[],
    ),
    m(
        "en.mixed.personal_personnel",
        "personnel",
        "personal",
        "“Personal” means belonging to a person; “personnel” are the staff",
        &[
            "_ opinion|opinions|life|preference|preferences|reasons|hygiene|belongings|relationship|relationships|computer|beliefs",
        ],
        &[],
    ),
    m(
        "en.mixed.personal_personnel",
        "personal",
        "personnel",
        "“Personnel” are the staff; “personal” means belonging to a person",
        &[
            "medical|military|healthcare|security|nursing|trained|qualified|hospital|laboratory|technical|skilled _ $|are|were|was|who|to|working|at",
        ],
        &[],
    ),
    m(
        "en.mixed.patients_patience",
        "patience",
        "patients",
        "“Patients” are people in treatment; “patience” is being able to wait",
        &[
            "the|these|those|all|of|most|some|many|in|for|among|both|elderly|older|# _ are|were|who|had|have|received|undergoing|treated|diagnosed|aged",
            "among|these|most|many|elderly|older|# _ with",
            "number|percent|proportion|majority|group|cohort|% of _",
        ],
        &[],
    ),
    m(
        "en.mixed.patients_patience",
        "patients",
        "patience",
        "“Patience” is being able to wait; “patients” are people in treatment",
        &[
            "you for your _",
            "run|running|ran out of _",
            "have|had|having no|little|more|the _ for|to|with",
        ],
        &["have|had|having no|little|more|the _ for|to|with"],
    ),
    m(
        "en.mixed.perspective_prospective",
        "perspective",
        "prospective",
        "“Prospective” means looking ahead; a “perspective” is a point of view",
        &["_ study|cohort|trial|trials|randomized|randomised|observational|longitudinal"],
        &[],
    ),
    m(
        "en.mixed.perspective_prospective",
        "prospective",
        "perspective",
        "A “perspective” is a point of view; “prospective” means looking ahead",
        &[
            "from|my|different|another|historical|theoretical|broader|global _ $|of|on",
            "from a|the|this|their|his|her|our|my *? _ $|of|on",
        ],
        &[],
    ),
    m(
        "en.mixed.moral_morale",
        "moral",
        "morale",
        "“Morale” is the spirit of a group; “moral” is about right and wrong",
        &[
            "staff|team|employee|employees|troop|low|boost|boosts|boosted|boosting _ $|and|of|among|was|is",
        ],
        &[],
    ),
    m(
        "en.mixed.moral_morale",
        "morale",
        "moral",
        "“Moral” is about right and wrong; “morale” is the spirit of a group",
        &[
            "_ values|value|standards|principles|obligation*|dilemma*|support|judgement*|judgment*|reasoning|compass|philosophy|code|responsibility|duty",
            "the _ of the|this story|tale|film|fable",
        ],
        &[],
    ),
    m(
        "en.mixed.whole_hole",
        "hole",
        "whole",
        "“Whole” means all of it; a “hole” is an opening",
        &[
            "as a _",
            "the|my|your|our|a _ time|thing|world|population|process|group|day|family|body|country|story|year|life|sample|period|system|idea|project|movie|film|book|dataset",
        ],
        &[],
    ),
    m(
        "en.mixed.whole_hole",
        "whole",
        "hole",
        "A “hole” is an opening; “whole” means all of it",
        &[
            "a _ in the",
            "drill|drilled|dig|dug|punch|drilling|digging a _",
        ],
        &[],
    ),
    m(
        "en.mixed.piece_peace",
        "peace",
        "piece",
        "A “piece” is a part; “peace” is the opposite of war",
        &["a|another|every|each|one|small|important|single|final|this _ of !mind|and"],
        &[],
    ),
    m(
        "en.mixed.piece_peace",
        "piece",
        "peace",
        "“Peace” is the opposite of war; a “piece” is a part",
        &[
            "_ treaty|talks|agreement|process|negotiations|movement|corps",
            "world|inner _ $",
            "_ and quiet",
            "@poss|the|of|for|give _ of mind",
        ],
        &[],
    ),
    m(
        "en.mixed.break_brake",
        "brake",
        "break",
        "A “break” is a pause; a “brake” stops a car",
        &[
            "take|took|taking|have|had|having|need a|the short|quick|long|little|lunch|coffee|tea|well-deserved? _",
            "lunch|coffee|summer|winter|spring|christmas|tea|short _",
            "_ up|even|the law|rules|ice|silence|news|bank|cycle|habit|with|$",
        ],
        &[],
    ),
    m(
        "en.mixed.break_brake",
        "break",
        "brake",
        "A “brake” stops a car; a “break” is a pause",
        &[
            "_ pedal|pedals|pads|disc|discs|fluid|light|lights|lever",
            "hand|parking _",
        ],
        &[],
    ),
    m(
        "en.mixed.buy_by",
        "buy",
        "by",
        "“By” is the preposition; “buy” is to pay for",
        &[
            "caused|made|written|followed|used|done|affected|provided|given|shown|supported|published|created|measured|developed|conducted|performed|defined|described|influenced|led|determined|inspired|directed|produced|played|replaced|surrounded|divided|increased|reduced|decreased|explained|obtained|accompanied|driven _",
            "step|one _ step|one",
            "_ using|means|contrast|definition|far|chance|default|mistake",
        ],
        &[],
    ),
    m(
        "en.mixed.buy_by",
        "by",
        "buy",
        "“Buy” is to pay for; “by” is the preposition",
        &[
            "want|wants|wanted|able|afford|like|decided|planning|money to _ !*ing",
            "to|can|could|would|will|people|customers|consumers|we|you|they|i _ a|an|some|the|my new|car|house|book|ticket|laptop|computer|phone|gift",
        ],
        &[],
    ),
    m(
        "en.mixed.course_coarse",
        "coarse",
        "course",
        "“Course” is a class, a direction or “of course”; “coarse” means rough",
        &[
            "of _ $|the|we|it|not|there|this|you|i|he|they|she",
            "the|during|over|language|golf|university|online|statistics|training _ of",
        ],
        &[],
    ),
    m(
        "en.mixed.course_coarse",
        "course",
        "coarse",
        "“Coarse” means rough; a “course” is a class or a direction",
        &["_ grain|grained|sand|fraction|particle|particles|hair|gravel|mesh"],
        &[],
    ),
    m(
        "en.mixed.conscious_conscience",
        "conscience",
        "conscious",
        "“Conscious” means aware; the “conscience” tells right from wrong",
        &[
            "@be|not|fully|more|health|self|environmentally|socially|cost|very|became|become|half _ of|about|that",
            "a|the|make|made|any _ decision|decisions|effort|choice|choices|experience|awareness",
        ],
        &[],
    ),
    m(
        "en.mixed.conscious_conscience",
        "conscious",
        "conscience",
        "The “conscience” tells right from wrong; “conscious” means aware",
        &["guilty|clear|clean|bad _ $|about|and|is"],
        &[],
    ),
    m(
        "en.mixed.council_counsel",
        "counsel",
        "council",
        "A “council” is an assembly; “counsel” is advice or a lawyer",
        &[
            "city|town|county|student|security|municipal|parish|district|borough|regional _",
            "_ of europe|ministers|elders",
        ],
        &[],
    ),
    m(
        "en.mixed.council_counsel",
        "council",
        "counsel",
        "“Counsel” is advice or a lawyer; a “council” is an assembly",
        &["legal|defence|defense|wise|seek|sought _ $|for|to|from|and"],
        &[],
    ),
    m(
        "en.mixed.desert_dessert",
        "desert",
        "dessert",
        "A “dessert” is eaten after dinner; a “desert” is dry land",
        &[
            "for _ $|and|we|i",
            "chocolate|sweet|favourite|favorite|delicious|frozen _",
            "_ menu|wine|spoon|recipe*",
        ],
        &[],
    ),
    m(
        "en.mixed.desert_dessert",
        "dessert",
        "desert",
        "A “desert” is dry land; a “dessert” is eaten after dinner",
        &[
            "_ island|sand|sands|climate|region|storm|landscape|heat",
            "sahara|gobi|arabian|mojave|sonoran|kalahari|atacama|hot|dry _",
        ],
        &[],
    ),
    m(
        "en.mixed.device_devise",
        "device",
        "devise",
        "“Devise” is the verb (to plan); a “device” is a tool",
        &[
            "to|we|they|could|must|help @adv? _ a|an|new|better|strategies|methods|ways|solutions|plans|effective|interventions",
        ],
        &[],
    ),
    m(
        "en.mixed.device_devise",
        "devise",
        "device",
        "A “device” is a tool; “devise” is the verb (to plan)",
        &[
            "a|an|the|medical|this|mobile|electronic|each|storage|measuring|tracking|wearable|digital|smart _",
        ],
        &["and * _"],
    ),
    m(
        "en.mixed.device_devise",
        "devises",
        "devices",
        "“Devices” are tools; “devises” is the verb",
        &["medical|these|mobile|electronic|storage|measuring|wearable|digital|smart _"],
        &[],
    ),
    m(
        "en.mixed.ensure_insure",
        "insure",
        "ensure",
        "“Ensure” is to make certain; “insure” is about insurance",
        &[
            "to|@modal|and|helps|help _ that|adequate|proper|quality|consistency|accuracy|compliance|good|reliable|optimal",
            "to|@modal _ the best|quality|safety|validity|reliability|proper|accuracy|highest|correct|success|integrity|survival",
        ],
        &[],
    ),
    m(
        "en.mixed.formerly_formally",
        "formally",
        "formerly",
        "“Formerly” means earlier; “formally” means officially",
        &["_ known as"],
        &[],
    ),
    m(
        "en.mixed.here_hear",
        "here",
        "hear",
        "“Hear” is what ears do; “here” is about a place",
        &[
            "to|can|could|cannot|can't|couldn't|will _ about|voices|music|sounds|sound|noise",
            "look|looking|glad|happy|sorry|nice|pleased|want forward? to _ $|that|from|about",
            "to|soon _ from you|them|him|her|us",
        ],
        &[],
    ),
    m(
        "en.mixed.here_hear",
        "hear",
        "here",
        "“Here” is about a place; “hear” is what ears do",
        &[
            "we|i _ show|report|present|describe|propose|demonstrate|use|provide|investigate|focus|consider|examine|study|introduce|investigated|studied|used",
            "*ed _ $|in|is|as|we|was|are",
            "over|right|out|around|stay|live|lives|lived|come|came|arrive|arrived|shown|presented|described|reported|studied|proposed|considered|discussed|applied|is|are|was|were|am|been _ $|in|is|are|we|at|on|for|because",
            "^_ is|are|we",
        ],
        &["needed|wanted|expected|supposed|liked _"],
    ),
    m(
        "en.mixed.new_knew",
        "knew",
        "new",
        "“New” is the opposite of old; “knew” is the past of “know”",
        &[
            "a|any|two|three|several|its|our|completely|entirely _ *",
            "the _ *ion|*ment|*ing|*al",
            "a|the|some|many|these|brand|several|this|two|three|completely|entirely _ *s|idea|model|method|approach|way|system|one|drug|treatment|study|technology|car|house|job|life|world|year|era|type|kind|data|information|research|knowledge|people|version|generation|product|insight",
        ],
        &[
            "_ that|how|what|about|the|it|him|her|each|*ed|when|of|from|this",
            "the|this|these|some|many|two|three _ this|his|its|theirs|ours|things|was|is|does",
        ],
    ),
    m(
        "en.mixed.new_knew",
        "new",
        "knew",
        "“Knew” is the past of “know”; “new” is the opposite of old",
        &[
            "i|he|she|we|they|who|never|nobody|everyone|everybody|already|you _ that|how|what|about|it|him|her|them|exactly|nothing|something|better|why|where",
        ],
        &[],
    ),
    m(
        "en.mixed.know_now",
        "now",
        "know",
        "“Know” is to have learnt something; “now” is about time",
        &[
            "don't|didn't|doesn't|should|want-to _ that|how|what|if|about|why|whether|where|exactly|much",
            "let me|us|you _ that|how|what|why|whether|if|when|about",
            "i|we|you|they _ how|what|why|whether",
            "to _ how|why|whether|exactly",
        ],
        &["up to _", "let you _"],
    ),
    m(
        "en.mixed.know_now",
        "know",
        "now",
        "“Now” is about time; “know” is to have learnt something",
        &[
            "@modal _ be",
            "is|are|has|have _ be|been|being|become|a|an|more|only|time|also",
            "right|until|till _ $|on|and|we|the",
            "up to _ $",
            "is|are|has|have _ *ing|possible|available|widely|used|considered|more",
        ],
        &["to|you|we|they|people @modal|have _"],
    ),
    m(
        "en.mixed.know_known",
        "know",
        "known",
        "After “is” or “are”, write “known”",
        &[
            "is|are|was|were|been|also|well|commonly|widely|generally|previously|formerly|otherwise _ as|to|for|about|that",
        ],
        &[
            "also _ about|that",
            "@modal|people|we|they|you also|well|generally _",
            "what|all * is|was _",
        ],
    ),
    m(
        "en.mixed.know_no",
        "no",
        "know",
        "“Know” is to have learnt something; “no” is the opposite of yes",
        &[
            "we|i|you|they|even|really _ @det|@pron|that|how|what|why|which|who|something|everything|nothing|neither|each|exactly|this|each|in|about|when|if|where",
            "not|don't|didn't|doesn't|won't|wouldn't|to _ this|that|what|how|which|whether|each|why|him|her|it|them|exactly|$",
            "to _ whether|which|each|what|how|why",
            "one _ why|what|how|that",
            "@pron|never _ $",
            "i|you|we|they|don't|didn't|doesn't _ that|how|what|if|about|why|whether|where|who",
        ],
        &[
            "to|or|yes|say|says|said _ $",
            "even|really _ one|a|the|in|about|that|this|when|*ing",
            "@pron _ $|a|the|one|in",
            "_ the|a|this $",
            "is|was|are|were|*ing|there|have|had|with it|you|them|him|her _",
        ],
    ),
    m(
        "en.mixed.know_no",
        "know",
        "no",
        "“No” is the opposite of yes; “know” is to have learnt something",
        &[
            "there is|are|was|were _",
            "there's|has|have|with|had|show|showed|found|make|makes _ significant|difference|differences|effect|effects|evidence|reason|other|need|longer|idea|doubt",
        ],
        &[],
    ),
    m(
        "en.mixed.later_latter",
        "latter",
        "later",
        "“Later” is about time; the “latter” is the second of two",
        &[
            "years|days|weeks|months|hours|minutes|decades|much|no _ $|on|than|in|the",
            "sooner or _",
        ],
        &[],
    ),
    m(
        "en.mixed.later_latter",
        "later",
        "latter",
        "The “latter” is the second of two; “later” is about time",
        &[
            "the _ $|two|is|case|was|were|are|being|has|can|may",
            "the _ of the|these two|options",
        ],
        &[],
    ),
    m(
        "en.mixed.lightning_lightening",
        "lightening",
        "lightning",
        "“Lightning” is the flash in the sky; “lightening” is making lighter",
        &[
            "thunder and _",
            "_ strike|strikes|bolt|bolts|storm|storms|rod|fast|speed",
            "struck|hit by _",
        ],
        &[],
    ),
    m(
        "en.mixed.minor_miner",
        "miner",
        "minor",
        "“Minor” means small; a “miner” works in a mine",
        &[
            "_ allele*|axis|component*|modification*|extent|illness*|league|groove|bleeding|depression|character|characters|bug|bugs|details|points|flaws|complaint*|complication*|deviation*|amount*|allergic|planet|importance|setback*",
            "_ change|changes|difference|differences|role|issue|issues|injuries|injury|problem|problems|error|errors|adjustments|surgery|revision*|variation*",
        ],
        &[],
    ),
    m(
        "en.mixed.plain_plane",
        "plane",
        "plain",
        "“Plain” means simple; a “plane” flies or is flat",
        &[
            "_ english|text|language|danish|yogurt|yoghurt|speaking",
            "in _ sight",
        ],
        &[],
    ),
    m(
        "en.mixed.plain_plane",
        "plain",
        "plane",
        "A “plane” flies or is a flat surface; “plain” means simple",
        &[
            "_ crash|ticket|tickets|crashes",
            "sagittal|coronal|axial|transverse|horizontal|vertical|focal|image|frontal|inclined|orthogonal _",
        ],
        &[],
    ),
    m(
        "en.mixed.plain_plane",
        "plains",
        "planes",
        "“Planes” fly or are flat surfaces; “plains” are flat land",
        &[
            "sagittal|coronal|axial|transverse|horizontal|vertical|focal|image|orthogonal|parallel _",
        ],
        &[],
    ),
    m(
        "en.mixed.poor_pour",
        "pour",
        "poor",
        "“Poor” is the opposite of good or rich; “pour” is what one does with water",
        &[
            "_ quality|performance|results|health|outcome|outcomes|prognosis|people|countries|families|adherence|sleep|compliance|diet",
            "very|too|a|is|are|was|were _",
        ],
        &[],
    ),
    m(
        "en.mixed.poor_pour",
        "poor",
        "pour",
        "“Pour” is what one does with water; “poor” is the opposite of rich",
        &["to|then|carefully|slowly|please|gently _ the|it|a|some|water|into|out|in"],
        &[
            "to|then _ the|a|in",
            "due|related|owing|thanks|attributed|compared to _",
        ],
    ),
    m(
        "en.mixed.poor_pour",
        "pour",
        "pore",
        "To “pore over” is to study closely",
        &["_ over the|his|her|their books|book|data|documents|papers|text|texts|maps|records"],
        &[],
    ),
    m(
        "en.mixed.precede_proceed",
        "proceeded",
        "preceded",
        "“Preceded by” means it came before; “proceed” is to go on",
        &["@be|immediately|usually|often|always|typically _ by"],
        &[],
    ),
    m(
        "en.mixed.precede_proceed",
        "proceeding",
        "preceding",
        "“Preceding” means coming before; “proceeding” is going on",
        &[
            "the|each|immediately _ chapter|chapters|section|sections|year|years|paragraph|paragraphs|discussion|week|weeks|month|months|sentence|day|days|decade*",
        ],
        &[],
    ),
    m(
        "en.mixed.precede_proceed",
        "precede",
        "proceed",
        "“Proceed” is to go on; “precede” is to come before",
        &["to|then|we|will|can|please|now|could _ to|with"],
        &[],
    ),
    m(
        "en.mixed.price_prize",
        "price",
        "prize",
        "A “prize” is won; a “price” is paid",
        &[
            "nobel|pulitzer|booker|turner|grand|consolation _",
            "win|won|wins|winning|awarded|receive|received the|a|first _ $|for|in|winner",
            "first _ $|winner|winners|in|at",
        ],
        &[],
    ),
    m(
        "en.mixed.price_prize",
        "prices",
        "prizes",
        "“Prizes” are won; “prices” are paid",
        &["nobel|pulitzer _", "win|won|wins|winning|awarded *? _"],
        &[],
    ),
    m(
        "en.mixed.price_prize",
        "prize",
        "price",
        "A “price” is paid; a “prize” is won",
        &[
            "_ tag|tags|range|increase|increases|level|levels|elasticity|index",
            "market|high|low|lower|higher|oil|gas|stock|purchase|retail|reasonable|fair|average _",
        ],
        &[],
    ),
    m(
        "en.mixed.raise_rise",
        "raise",
        "rise",
        "Something that goes up by itself “rises”; “raise” is to lift something",
        &[
            "give|gives|gave|given|giving _ to",
            "a|the|sharp|rapid|significant|steady|recent|small|further _ in temperature|temperatures|sea|the|blood|unemployment|prices|cases|obesity|numbers",
            "on the _",
        ],
        &[],
    ),
    m(
        "en.mixed.raise_rise",
        "rise",
        "raise",
        "To lift something is to “raise” it; “rise” is to go up by itself",
        &[
            "to|@modal|which|this|also|help|not|and _ awareness|money|concerns|concern|questions|funds|children|standards|taxes|attention|issues",
            "to|@modal _ the|a|this|an question|questions|issue|issues|awareness|level|levels|price|prices|flag|profile|children|possibility|bar",
        ],
        &["due to|and _"],
    ),
    m(
        "en.mixed.role_roll",
        "roll",
        "role",
        "A “role” is a part someone plays; “roll” is to turn round",
        &[
            "important|key|major|central|crucial|vital|significant|critical|active|leading|pivotal|essential|social|gender|fundamental _ $|in|of|as|for|is|and",
            "play|plays|played|playing a|an|the|no|its|their|any *? _ in|as|of|$",
            "_ model|models|playing",
        ],
        &["_ of film|paper|tape|dice|a|micro-film"],
    ),
    m(
        "en.mixed.role_roll",
        "rolls",
        "roles",
        "“Roles” are parts people play; “rolls” are turned round",
        &[
            "important|key|gender|different|social|leading|active|central|their|crucial|major|supporting|traditional _ $|in|of|and|as|for|within",
        ],
        &[],
    ),
    m(
        "en.mixed.role_roll",
        "role",
        "roll",
        "“Roll” is to turn round; a “role” is a part someone plays",
        &["_ the dice", "to|will|we|they _ out|over|back|up", "_ call"],
        &[],
    ),
    m(
        "en.mixed.safe_save",
        "save",
        "safe",
        "“Safe” means without danger; “save” is to rescue or keep",
        &[
            "a|very|feel|feels|felt|perfectly|completely|more _ place|space|environment|way|distance|haven|manner|$|enough|for",
            "@be|perfectly|completely|considered _ to|for|and|$",
            "_ and secure|effective|sound",
        ],
        &["is|are|was|were|be to _", "is|was _ for|to"],
    ),
    m(
        "en.mixed.safe_save",
        "safe",
        "save",
        "“Save” is to rescue or keep; “safe” means without danger",
        &[
            "to|can|will|could|would|may|help|helps _ money|time|lives|energy|costs|the|us|you|them|him|her",
        ],
        &["related|due to _"],
    ),
    m(
        "en.mixed.scene_seen",
        "scene",
        "seen",
        "“Seen” comes from “see”; a “scene” is a part of a film or a place",
        &[
            "have|has|had|been|be|i've|we've|never|haven't|hasn't ever|never|been|already? _ !with|from|after",
            "as _ in|from|by|on",
        ],
        &[],
    ),
    m(
        "en.mixed.scene_seen",
        "seen",
        "scene",
        "A “scene” is a part of a film or a place; “seen” comes from “see”",
        &[
            "crime|opening|final|love|fight|murder|closing _ $|of|where|in|is|was|with|when",
            "behind the _",
        ],
        &[],
    ),
    m(
        "en.mixed.since_sense",
        "since",
        "sense",
        "“Sense” is meaning or feeling; “since” is about time",
        &[
            "makes|make|making no|perfect|more|little|much|complete? _ $|to|of|for|that",
            "common|no _ $|and|of",
            "a|the|strong|great _ of",
        ],
        &[],
    ),
    m(
        "en.mixed.since_sense",
        "sense",
        "since",
        "“Since” is about time; “sense” is meaning or feeling",
        &[
            "^_ @pron|there|these|most|many|this",
            "*ed|*s|been _ @year|then|birth|childhood",
            "ever|been|years|months|, _ then|@year",
            "ever _ !of|and",
            "^_ then|@year",
            "_ the beginning|start",
        ],
        &["@pron|*ly|can|could|may|people _ *"],
    ),
    m(
        "en.mixed.stationary_stationery",
        "stationary",
        "stationery",
        "“Stationery” is paper and pens; “stationary” means not moving",
        &["_ shop|store|supplies|cupboard"],
        &[],
    ),
    m(
        "en.mixed.stationary_stationery",
        "stationery",
        "stationary",
        "“Stationary” means not moving; “stationery” is paper and pens",
        &[
            "_ phase|state|bike|bicycle|point|points|process|object|vehicle|vehicles|distribution|time|solution|wave|cycling",
            "remain|remained|remains|be|is|was|were|are|nearly|almost|completely _",
        ],
        &[],
    ),
    m(
        "en.mixed.status_statue",
        "statue",
        "status",
        "“Status” is a state or position; a “statue” is a figure of stone or metal",
        &[
            "marital|social|health|socioeconomic|socio-economic|current|nutritional|economic|legal|employment|smoking|educational|functional|vaccination|mental|performance _",
        ],
        &[],
    ),
    m(
        "en.mixed.steal_steel",
        "steal",
        "steel",
        "“Steel” is a metal; to “steal” is to take what isn’t yours",
        &[
            "stainless|carbon|reinforced|structural|galvanised|galvanized|mild|alloy _",
            "_ industry|plate|plates|beam|beams|pipe|pipes|bars|mill|mills|wire",
        ],
        &[],
    ),
    m(
        "en.mixed.steal_steel",
        "steel",
        "steal",
        "To “steal” is to take what isn’t yours; “steel” is a metal",
        &[
            "to|will|would|not|can|could|they|who|he|tries|tried _ the|a|from|money|his|her|their|it|cars|your|my",
        ],
        &["due|applied|bonded|added|compared|similar|connected|attached to _"],
    ),
    m(
        "en.mixed.straight_strait",
        "strait",
        "straight",
        "“Straight” means without a bend; a “strait” is narrow water",
        &[
            "_ line|lines|ahead|away|forward",
            "a|go|went|going|sit|stand _ line|to",
        ],
        &[],
    ),
    m(
        "en.mixed.tail_tale",
        "tail",
        "tale",
        "A “tale” is a story; a “tail” is on an animal or a distribution",
        &[
            "fairy|cautionary|folk|moral|epic _",
            "a|the|this|classic|cautionary|epic _ of love|revenge|two|woe|horror|courage|friendship|war|how|betrayal|redemption|survival|greed",
        ],
        &[],
    ),
    m(
        "en.mixed.tail_tale",
        "tails",
        "tales",
        "“Tales” are stories; “tails” are on animals or distributions",
        &["fairy|cautionary|folk _"],
        &[],
    ),
    m(
        "en.mixed.tail_tale",
        "tales",
        "tails",
        "“Tails” are on animals or distributions; “tales” are stories",
        &["heads or|and _", "heavy|fat|long|upper|lower _"],
        &[],
    ),
    m(
        "en.mixed.though_tough",
        "tough",
        "though",
        "“Though” means although; “tough” means hard",
        &[
            "even _ @pron|the|there|this|these|if|not",
            "^_ @pron|the|there|this|these",
            ", _ @pron|the|there|not",
        ],
        &[],
    ),
    m(
        "en.mixed.though_tough",
        "though",
        "tough",
        "“Tough” means hard; “though” means although",
        &[
            "very|a|really|so|too|pretty|quite|extremely _ time|decision|question|job|choice|guy|to|life|conditions|challenge|situation|enough",
            "very|too|really _ $",
        ],
        &[],
    ),
    m(
        "en.mixed.through_though",
        "though",
        "through",
        "“Through” is from one end to the other; “though” means although",
        &[
            "go|goes|going|went|gone|pass|passes|passed|passing|walk|walked|run|running|break|cut|obtained|achieved|mediated|half|halfway _ the|a|an|this|these|all|our|his|her|their",
            "_ out the",
            "_ the use|help|lens|process|window|door of|and|$",
        ],
        &["*ing _ *ing", "well *ed _"],
    ),
    m(
        "en.mixed.through_though",
        "though",
        "through",
        "“Through” is from one end to the other; “though” means although",
        &[
            "*ed|*ing|*ion|*ment|*ity _ the|a|an|*ing|this|these|their|our|its|his|which|time|social|different|various|multiple|direct|several|both",
            "went|go|gone|goes|flowed|flows|pass|passed|moving|travel|travelling|traveling|get _ a|dark|all|many|some|two|three",
            "mediated|driven|achieved|obtained|corrected|controlled|provided|improved|increased|induced|regulated|only|primarily|mainly|possible _",
        ],
        &[
            "*ing|*ed|*ion|*ment|*ity|only _ the|a|an|this|these|their|our|its|his * * @be|*ed|@modal|@have|*s",
            "even|as|strange|well|interesting|*ing|*ed _ $",
            "as|*thing|interesting|annoying|boring|exciting|surprising|amazing|disappointing _",
            "get|goes|go|gone|went _ some|a",
            "_ it|they|he|she|we|there|not",
        ],
    ),
    m(
        "en.mixed.through_though",
        "through",
        "though",
        "“Though” means although; “through” is from one end to the other",
        &["even _ @pron|there"],
        &[
            "even _ the use|help|*est|most",
            "even _ it|them|him|her|you",
        ],
    ),
    m(
        "en.mixed.through_threw",
        "threw",
        "through",
        "“Through” is from one end to the other; “threw” is the past of “throw”",
        &[
            "*ed|*ing|*ion|*ions|*ment|*ity|*ness|pursuit|chase|only|mediated|won|routes|cells|clients|track _ @det|*ing|*s|*ion",
            "go|goes|going|went|gone|get|got|pass|passed|came|come|run|look|looking|walk|walked|obtained|achieved|collected|half _",
            "_ the use|process|help of",
            "_ which|whom",
        ],
        &[
            "@det * _ * ball|punch|punches|party|pass*|interception*",
            "and|then|he|she|they|who|that _",
            "*ed _ a|the|his|her *? *? *? touchdown*|pass|interception*|inning*|yards",
        ],
    ),
    m(
        "en.mixed.through_threw",
        "through",
        "threw",
        "“Threw” is the past of “throw”; “through” is from one end to the other",
        &[
            "he|she|they|we|i|who _ a|the|him|her|them|me|his|my ball|stone|rock|party|punch|bomb|grenade|stones|rocks|away|out|book",
            "he|she|they|we|i|who _ up|away|out|himself|herself",
        ],
        &[],
    ),
    m(
        "en.mixed.through_thorough",
        "through",
        "thorough",
        "“Thorough” means careful and complete; “through” is from one end to the other",
        &[
            "a|more|very|most|an|the _ investigation|analysis|review|examination|understanding|assessment|evaluation|search|discussion|knowledge|description|cleaning",
            "very|extremely _ $|and",
        ],
        &[
            "the _ analysis|discussion|investigation|search|examination|assessment|evaluation|review|cleaning|understanding|knowledge",
        ],
    ),
    m(
        "en.mixed.through_thorough",
        "thorough",
        "through",
        "“Through” is from one end to the other; “thorough” means careful",
        &["_ the|a|an|this|which|these|their|our|out|it|his|her"],
        &[],
    ),
    m(
        "en.mixed.through_trough",
        "trough",
        "through",
        "“Through” is from one end to the other; a “trough” is a long hollow",
        &[
            "*ed|*ing|*s|*ion|only|all|even|both|either|and _ @det|*ing|*ion|*s|*al",
            "go|went|pass|passed|run|walk|look|get|gone|going|cut|obtained|achieved|flow|flows _",
            "_ which|their|his|her|our|these|the|a|this",
        ],
        &[
            "_ level*|concentration*|sample*|value*|plasma|serum|cough|fecal|fecal|water",
            "peak|or _",
            "_ *s $",
            "_ the|a|this|which",
        ],
    ),
    m(
        "en.mixed.thought_though",
        "thought",
        "though",
        "“Though” means although; “thought” comes from “think”",
        &[
            "even _ the|it|they|he|she|we|there|this|i|these",
            "as _ it|they|he|she|there was|were|would|had",
        ],
        &[
            "@pron|who|@have|not|@modal|that|people even _",
            "@be|well|just|often|@pron|*er|not as _",
        ],
    ),
    m(
        "en.mixed.thought_though",
        "though",
        "thought",
        "“Thought” comes from “think”; “though” means although",
        &[
            "i|we|he|she|they|have|had|never|always _ that|about|of|it|he|she|they|the|this|there|we|i was|were|would|is|should|could|might",
            "is|was|were|been|widely|generally|previously|commonly _ to|of",
            "second|first _ $|of",
            "have|had|i|we|they|never _ about|of",
        ],
        &[],
    ),
    m(
        "en.mixed.taught_thought",
        "taught",
        "thought",
        "“Thought” comes from “think”; “taught” comes from “teach”",
        &[
            "i|we|he|she|they|always|never _ it|he|she|they|there|that|this|i|we was|were|is|would|had|might|could|will|should",
            "second|first _ $|was",
        ],
        &[],
    ),
    m(
        "en.mixed.vain_vein",
        "vein",
        "vain",
        "“In vain” means without success; a “vein” carries blood",
        &["in _ $|to|for"],
        &["in _ for|to", "similar in _"],
    ),
    m(
        "en.mixed.vain_vein",
        "vain",
        "vein",
        "A “vein” carries blood, and one speaks “in a similar vein”; “vain” means without success",
        &[
            "similar|same|portal|femoral|jugular|pulmonary|saphenous|renal|deep|umbilical|cephalic|subclavian|hepatic|mesenteric|splenic|central|iliac|varicose _",
            "_ thrombosis|graft|grafts|occlusion|puncture",
        ],
        &[],
    ),
    m(
        "en.mixed.vain_vein",
        "vains",
        "veins",
        "“Veins” carry blood",
        &["_"],
        &[],
    ),
    m(
        "en.mixed.waste_waist",
        "waist",
        "waste",
        "“Waste” is what is thrown away; the “waist” is part of the body",
        &[
            "a|total|complete|huge _ of time|money|space|energy|resources|talent|effort|film",
            "_ time|management|water|disposal|products|treatment|money|materials",
            "to|not|don't|never _ time|money|your|my|energy|food",
        ],
        &[],
    ),
    m(
        "en.mixed.waste_waist",
        "waste",
        "waist",
        "The “waist” is part of the body; “waste” is what is thrown away",
        &[
            "_ circumference|circumferences|size",
            "_ to hip|height",
            "around @poss _",
        ],
        &[],
    ),
    m(
        "en.mixed.wonder_wander",
        "wander",
        "wonder",
        "“Wonder” is to be curious or amazed; “wander” is to walk about",
        &["_ if|why|how|what|whether", "no _"],
        &[],
    ),
    m(
        "en.mixed.wonder_wander",
        "wonder",
        "wander",
        "“Wander” is to walk about; “wonder” is to be curious",
        &["_ around|aimlessly|off|through|freely"],
        &[],
    ),
    m(
        "en.mixed.week_weak",
        "weak",
        "week",
        "A “week” is seven days; “weak” is the opposite of strong",
        &[
            "last|next|per|every|each|times|twice|hours|days _ $|later|after|before|we|for|in|on",
            "times|hours|days|once|twice a|per _",
        ],
        &[],
    ),
    m(
        "en.mixed.week_weak",
        "weaks",
        "weeks",
        "“Weeks” are seven days",
        &["_"],
        &[],
    ),
    m(
        "en.mixed.week_weak",
        "week",
        "weak",
        "“Weak” is the opposite of strong; a “week” is seven days",
        &[
            "very|too|relatively|rather|quite|extremely|fairly|so _",
            "_ correlation*|association*|evidence|effect|effects|signal*|link|relationship|points|immune|acid",
            "strong|strengths and|or|versus _",
        ],
        &["_ effect|effects"],
    ),
    m(
        "en.mixed.wait_weight",
        "weight",
        "wait",
        "“Wait” is to stay until something happens; “weight” is how heavy something is",
        &[
            "to|can't|cannot|couldn't|must|will|should|please|don't|didn't _ until|for|here",
            "long _ time|times|list|lists",
            "_ list|lists",
        ],
        &["due|relative|related|respect|regard|according|contribute|compared|similar to _"],
    ),
    m(
        "en.mixed.wait_weight",
        "wait",
        "weight",
        "“Weight” is how heavy something is; “wait” is to stay until something happens",
        &[
            "_ loss|gain|gains|reduction|management|lifting",
            "body|birth|lose|gain|gained|losing|lost|gaining|molecular _",
        ],
        &[],
    ),
    m(
        "en.mixed.which_witch",
        "witch",
        "which",
        "“Which” asks or points; a “witch” does magic",
        &[
            "in|of|on|with|from|by|for|at|to|through|under|during _ is|are|was|were|the|can|has|have|may|we|they|will|could|had|it|he|she|i",
            ", _ is|are|was|were|has|have|can|may|means|makes",
            "know|decide|choose|determine _ of|one|is",
        ],
        &["in|of|on|with|from|by|for|at|to _ is|was|has|and"],
    ),
    m(
        "en.mixed.which_witch",
        "which",
        "witch",
        "A “witch” does magic; “which” asks or points",
        &[
            "the|a|wicked|evil _ hunt|hunts|doctor|craft|trials|$",
            "_ hunt|hunts|craft",
        ],
        &[],
    ),
    m(
        "en.mixed.worse_worst",
        "worse",
        "worst",
        "“Worst” is the most bad; “worse” compares two",
        &[
            "the _ case|scenario|thing|part|possible|day|year|ever|kind|type|enemy|example|of all|the|its",
            "one of the _",
            "my|his|her|your|their _ nightmare|enemy|fear|fears",
        ],
        &["the _ of the|part|day|year|kind|type"],
    ),
    m(
        "en.mixed.worse_worst",
        "worst",
        "worse",
        "“Worse” compares two; “worst” is the most bad",
        &[
            "_ than|off",
            "much|even|far|get|gets|got|getting|become|becomes|became|slightly|significantly|considerably _ $|than|and|when|in|for|if|after|because|with",
        ],
        &[],
    ),
    m(
        "en.mixed.right_write",
        "write",
        "right",
        "“Right” means correct or not left; “write” is to put words down",
        &[
            "the|is|are|all|your|my|that's|was|his|her|on-the _ $|answer|answers|way|choice|side|hand|one|time|place|thing|direction|leg|arm|decision|person",
            "_ now|away|hand|side",
        ],
        &[],
    ),
    m(
        "en.mixed.right_write",
        "right",
        "write",
        "“Write” is to put words down; “right” means correct or not left",
        &[
            "to|will|i|we|could|must|should|please|would _ a|an|the|my|your|his|her|their|this|about letter|book|paper|essay|report|article|story|chapter|thesis|text|email|novel|script|song|poem|review",
            "to|can|will|could|please _ down",
        ],
        &[],
    ),
    m(
        "en.mixed.right_write",
        "writes",
        "rights",
        "“Rights” are what one is entitled to; “writes” comes from “write”",
        &[
            "human|civil|animal|women's|equal|property|legal|voting|workers'|patients'|children's|fundamental _",
        ],
        &[],
    ),
    m(
        "en.mixed.customer_costumer",
        "costumer",
        "customer",
        "A “customer” buys something; a “costumer” makes costumes",
        &[
            "_ service|services|satisfaction|needs|support|data|base|relations|relationship|loyalty|experience|behaviour|behavior|segment*|value|feedback",
            "the|a|each|every|new|potential|one _ is|can|wants|gets|buys|needs",
        ],
        &[],
    ),
    m(
        "en.mixed.customer_costumer",
        "costumers",
        "customers",
        "“Customers” buy something; “costumers” make costumes",
        &["our|their|new|potential|more|its|for|to|existing|loyal|many|all|the|of|other|most _"],
        &[],
    ),
    m(
        "en.mixed.decent_descent",
        "descent",
        "decent",
        "“Decent” means good enough; “descent” is going down or where one’s family is from",
        &[
            "_ job|life|amount|size|meal|living|film|movie|acting|wage|enough|person|plot|performance*|script|housing|salary",
            "pretty|very|half|really|quite _",
        ],
        &[],
    ),
    m(
        "en.mixed.decent_descent",
        "decent",
        "descent",
        "“Descent” is where one’s family is from, or going down; “decent” means good enough",
        &[
            "african|european|asian|danish|irish|jewish|german|indian|chinese|latin|hispanic|african-american|italian|scottish|mixed|gradient|steepest _ $|and|were|was|are|who|with|algorithm|method",
        ],
        &[],
    ),
    m(
        "en.mixed.definitely_defiantly",
        "defiantly",
        "definitely",
        "“Definitely” means certainly; “defiantly” means refusing to obey",
        &[
            "will|would|is|are|should|can|could|i|you|we|it's|almost|most|have|i'd|i'll|must|might _",
            "_ not|a|the|worth|need|needs|recommend|one|will|would",
        ],
        &[],
    ),
    m(
        "en.mixed.sole_soul",
        "soul",
        "sole",
        "“Sole” means the only one; the “soul” is the spirit",
        &[
            "_ purpose|reason|responsibility|author|provider|survivor|owner|exception|heir|objective|criterion|authority|determinant",
        ],
        &[],
    ),
    m(
        "en.mixed.suit_suite",
        "suite",
        "suit",
        "“Follow suit” means to do the same; a “suite” is a set or rooms",
        &["follow|follows|followed|following _ $", "law _"],
        &[],
    ),
    m(
        "en.mixed.sheer_shear",
        "shear",
        "sheer",
        "“Sheer” means pure or complete; “shear” is a cutting force",
        &[
            "the|by|through|for|a|of _ number|numbers|size|scale|amount|luck|volume of|and|$",
            "_ luck|joy|beauty|boredom|terror|genius|brilliance|determination|coincidence|pleasure|delight",
        ],
        &[],
    ),
    m(
        "en.mixed.sheer_shear",
        "sheer",
        "shear",
        "“Shear” is a cutting force; “sheer” means pure or complete",
        &["_ stress|stresses|rate|rates|modulus|wave|waves|flow|strain|viscosity|thinning"],
        &[],
    ),
    m(
        "en.mixed.tenet_tenant",
        "tenants",
        "tenets",
        "“Tenets” are principles; “tenants” rent a home",
        &["central|basic|core|key|main|fundamental|religious _ of"],
        &[],
    ),
    m(
        "en.mixed.tenet_tenant",
        "tenant",
        "tenet",
        "A “tenet” is a principle; a “tenant” rents a home",
        &["central|basic|core|key|main|fundamental _ of|in|is|that"],
        &[],
    ),
    m(
        "en.mixed.undue_undo",
        "undo",
        "undue",
        "“Undue” means more than is right; “undo” is to reverse",
        &[
            "_ influence|burden|pressure|delay|stress|hardship|risk|attention",
            "without|any|no|an _",
        ],
        &[],
    ),
    m(
        "en.mixed.very_vary",
        "very",
        "vary",
        "“Vary” is to be different; “very” makes a word stronger",
        &[
            "can|may|might|will|to|would|could|not|results|patients|they|values|prices|estimates|rates|that _ from|between|widely|depending|across|considerably|greatly|by|significantly|substantially|according|among",
        ],
        &[],
    ),
    m(
        "en.mixed.very_vary",
        "vary",
        "very",
        "“Very” makes a word stronger; “vary” is to be different",
        &[
            "_ good|high|low|important|large|small|useful|different|difficult|little|few|similar|well|easy|hard|bad|long|short|complex|strong|much|interesting|common|likely|close|often|simple|clear|nice|fast|slow|old|young|new|popular|poor|limited|expensive|happy|big|sensitive|effective|specific",
        ],
        &["_ much|little"],
    ),
    m(
        "en.mixed.vicious_viscous",
        "viscous",
        "vicious",
        "A “vicious circle” makes itself worse; “viscous” means thick and sticky",
        &["_ cycle|circle|circles|cycles|spiral"],
        &[],
    ),
    m(
        "en.mixed.route_root",
        "root",
        "route",
        "A “route” is a way; a “root” grows under a plant",
        &[
            "_ of administration|transmission|exposure|infection|entry|delivery",
            "oral|intravenous|intranasal|preferred _ of|$|for|was|is",
            "en|in _ to",
            "bus|shortest|alternative|migration|trade|shipping|scenic|escape|quickest|travel _",
        ],
        &[],
    ),
    m(
        "en.mixed.sale_sell",
        "sell",
        "sale",
        "“Sale” is the noun (for sale); “sell” is the verb",
        &[
            "for|on _ $|in|at|to",
            "a|the|garage|house _ of|$|price|was|is",
        ],
        &[],
    ),
    m(
        "en.mixed.sale_sell",
        "sale",
        "sell",
        "“Sell” is the verb; “sale” is the noun",
        &[
            "to|will|can|they|we|not|could|must|who|would|you|i _ the|a|an|their|it|his|her|my|more|products|its|goods|your|our|them",
        ],
        &[],
    ),
    m(
        "en.mixed.our_hour",
        "hour",
        "our",
        "“Our” means belonging to us; an “hour” is 60 minutes",
        &[
            "in|of|to|for|with|from|on|that|is|and|this|by|all|improve _ study|studies|paper|opinion|results|work|analysis|model|own|data|knowledge|findings|lives|research|sample|approach|method|country|children|society|world|understanding|life|case|team|project",
        ],
        &[],
    ),
    m(
        "en.mixed.our_hour",
        "our",
        "hour",
        "An “hour” is 60 minutes; “our” means belonging to us",
        &["an|half|per|one|every|each|# _ $|later|of|after|before|per|and|or|long"],
        &[],
    ),
    m(
        "en.mixed.one_won",
        "won",
        "one",
        "“One” is the number; “won” comes from “win”",
        &[
            "_ of the|these|them|our|my|those most|main|few|best|many|major|reasons|biggest|key|$",
            "at least|only _",
            "the|this|each|every|another|any|no|a _",
        ],
        &[],
    ),
    m(
        "en.mixed.angle_angel",
        "angel",
        "angle",
        "An “angle” is where two lines meet; an “angel” has wings",
        &[
            "contact|viewing|joint|degree|wide|flexion|tilt|camera|scattering|bond|acute|obtuse|steep|rotation|phase _",
        ],
        &[],
    ),
    m(
        "en.mixed.angle_angel",
        "angle",
        "angel",
        "An “angel” has wings; an “angle” is where two lines meet",
        &["guardian|fallen|christmas _"],
        &[],
    ),
    m(
        "en.mixed.allude_elude",
        "eluded",
        "alluded",
        "“Alluded to” means mentioned; “eluded” means escaped",
        &["_ to"],
        &[],
    ),
    m(
        "en.mixed.illusion_allusion",
        "allusion",
        "illusion",
        "An “illusion” is a false impression; an “allusion” is a reference",
        &["optical|visual _", "under the|an _"],
        &[],
    ),
    m(
        "en.mixed.alter_altar",
        "altar",
        "alter",
        "“Alter” is to change; an “altar” is in a church",
        &["to|@modal|not|which|significantly _ @det|behaviour|behavior|gene|levels|their"],
        &["to _ the"],
    ),
    m(
        "en.mixed.alter_altar",
        "alter",
        "altar",
        "An “altar” is in a church; “alter” is to change",
        &["high|church|an|the _ $|of|and|in|was|is|at", "_ boy|boys"],
        &[],
    ),
    m(
        "en.mixed.borne_born",
        "born",
        "borne",
        "“Borne” means carried (water-borne); “born” is about birth",
        &[
            "water|food|air|mosquito|tick|vector|blood _",
            "_ in mind",
            "_ out by",
        ],
        &[],
    ),
    m(
        "en.mixed.borne_born",
        "borne",
        "born",
        "“Born” is about birth; “borne” means carried",
        &[
            "was|were|is|are|been|children|child _ in|on|at|into|prematurely|before|after @year|$|the|a|january|february|march|april|may|june|july|august|september|october|november|december|denmark|copenhagen|london",
        ],
        &["_ in|on|into the|a"],
    ),
    m(
        "en.mixed.clothes_cloths",
        "cloths",
        "clothes",
        "“Clothes” are what one wears; “cloths” are pieces of fabric",
        &["wear|wearing|wore|warm|winter|summer|casual|my|his|her|their|your|children's|work _"],
        &[],
    ),
    m(
        "en.mixed.college_collage",
        "collage",
        "college",
        "A “college” is a school; a “collage” is a picture made of pieces",
        &[
            "to|at|in|from|community|medical|after|state|junior|attend|attended|finish|finished|imperial|king's _",
            "_ student|students|degree|graduate|graduates|campus|professor|tuition",
        ],
        &["to|in|from|at _ of|and"],
    ),
    m(
        "en.mixed.cord_chord",
        "chord",
        "cord",
        "“Cord” is a string or part of the body; a “chord” is music",
        &["spinal|vocal|umbilical|power|electrical|extension _"],
        &[],
    ),
    m(
        "en.mixed.cord_chord",
        "chords",
        "cords",
        "“Cords” are strings or parts of the body; “chords” are music",
        &["vocal|spinal|umbilical|electrical _"],
        &[],
    ),
    m(
        "en.mixed.dual_duel",
        "duel",
        "dual",
        "“Dual” means double; a “duel” is a fight",
        &[
            "_ role|roles|purpose|energy|citizenship|therapy|function|functions|core|diagnosis|nature|language|screen|process|aim|task|use",
        ],
        &[],
    ),
    m(
        "en.mixed.dye_die",
        "die",
        "dye",
        "“Dye” is colour; “die” is the end of life",
        &["hair|fluorescent|food|contrast|textile|azo _"],
        &[],
    ),
    m(
        "en.mixed.eminent_imminent",
        "eminent",
        "imminent",
        "“Imminent” means about to happen; “eminent” means respected",
        &["_ danger|threat|death|risk|collapse|arrival|release|attack|failure"],
        &[],
    ),
    m(
        "en.mixed.eminent_imminent",
        "imminent",
        "eminent",
        "“Eminent” means respected; “imminent” means about to happen",
        &["_ researcher|researchers|scientist|scientists|scholar|scholars|professor"],
        &[],
    ),
    m(
        "en.mixed.exciting_exiting",
        "exiting",
        "exciting",
        "“Exciting” means thrilling; “exiting” is leaving",
        &[
            "very|really|so|most|more|pretty|quite|extremely|how|an _ $|new|opportunity|time|times|and|to|part|story|film|movie|game|project|adventure|field",
        ],
        &[],
    ),
    m(
        "en.mixed.expand_expend",
        "expend",
        "expand",
        "“Expand” is to make larger; “expend” is to use up",
        &["to|we|will|can|could|further _ on|our|the|this|knowledge|its|upon|into|beyond"],
        &[],
    ),
    m(
        "en.mixed.forward_foreword",
        "foreword",
        "forward",
        "“Forward” is ahead; a “foreword” is in the front of a book",
        &[
            "look|looking|looks|looked|move|moving|moved|step|put|go|going|bring|brought|way|straight _",
        ],
        &[],
    ),
    m(
        "en.mixed.guerrilla_gorilla",
        "gorilla",
        "guerrilla",
        "“Guerrilla” is a kind of warfare; a “gorilla” is an ape",
        &["_ warfare|war|tactics|marketing|fighter|fighters"],
        &[],
    ),
    m(
        "en.mixed.manner_manor",
        "manor",
        "manner",
        "“Manner” is a way of doing something; a “manor” is a large house",
        &[
            "similar|same|timely|dose-dependent|systematic|consistent|blinded|safe|professional|stepwise|appropriate|effective|standardised|standardized|random|dependent|structured _",
        ],
        &[],
    ),
    m(
        "en.mixed.moot_mute",
        "mute",
        "moot",
        "A “moot point” isn’t worth discussing; “mute” means without sound",
        &["_ point|question"],
        &[],
    ),
    m(
        "en.mixed.peek_peak",
        "peak",
        "peek",
        "A “peek” is a quick look; a “peak” is the top",
        &[
            "sneak _",
            "take|took|have|had|taking a|quick _ $|at|into|inside",
        ],
        &[],
    ),
    m(
        "en.mixed.pique_peak",
        "peaked",
        "piqued",
        "“Piqued” means aroused (interest); “peaked” means reached the top",
        &["_ my|his|her|our|their|your|the interest|curiosity|attention"],
        &[],
    ),
    m(
        "en.mixed.prey_pray",
        "pray",
        "prey",
        "“Prey” is what is hunted; “pray” is what one does in church",
        &[
            "birds|bird|beast|beasts of _",
            "predator|predators and|or _",
            "_ item|items|species|capture|animals",
        ],
        &[],
    ),
    m(
        "en.mixed.rein_reign",
        "reign",
        "rein",
        "“Free rein” and “rein in” are about a horse’s reins; “reign” is what a king does",
        &["free _ $|to|over", "to _ in"],
        &[],
    ),
    m(
        "en.mixed.sore_soar",
        "soar",
        "sore",
        "“Sore” means painful; “soar” is to fly high",
        &["_ throat|throats|muscles|muscle|loser"],
        &[],
    ),
    m(
        "en.mixed.bear_bare",
        "bare",
        "bear",
        "To “bear in mind” is to remember; “bare” means naked",
        &[
            "_ in mind",
            "_ with me|us",
            "_ fruit|witness|responsibility|resemblance",
            "can't|cannot|couldn't _ to|the|it",
        ],
        &[],
    ),
    m(
        "en.mixed.bear_bare",
        "bear",
        "bare",
        "“Bare” means naked or the least possible; “bear” is an animal or to carry",
        &[
            "_ minimum|bones|essentials",
            "with|his|her|my|their _ hands|feet",
        ],
        &[],
    ),
    m(
        "en.mixed.breath_breathe",
        "breath",
        "breathe",
        "“Breathe” is the verb; “breath” is the noun",
        &[
            "to|can|cannot|could|can't|couldn't _ $|in|deeply|properly|normally|through|the|and|air|easily|again|freely",
        ],
        &["due|related|each|short|equal|similar|breath to _"],
    ),
    m(
        "en.mixed.breath_breathe",
        "breathe",
        "breath",
        "“Breath” is the noun; “breathe” is the verb",
        &[
            "a|deep|his|my|your|of|short|every|last|each|bad|exhaled|shallow _ $|in|and|of|sounds|test|holding|sample*",
        ],
        &[
            "let|help|helps|make|makes * _",
            "of _ in|and",
            "* your|my|his _ in",
        ],
    ),
    m(
        "en.mixed.site_cite",
        "cite",
        "site",
        "A “site” is a place; “cite” is to refer to",
        &[
            "web|building|construction|study|research|injection|binding|the|this|each|surgical|sampling|archaeological _",
        ],
        &[],
    ),
    m(
        "en.mixed.site_cite",
        "sites",
        "cites",
        "“Cites” means refers to; “sites” are places",
        &["he|she|who|author _ the|a|several|evidence"],
        &[],
    ),
    m(
        "en.mixed.site_cite",
        "site",
        "cite",
        "“Cite” is to refer to a source; a “site” is a place",
        &[
            "to|we|@modal|always|please|authors|must _ sources|references|literature|papers|articles|evidence",
            "to|we|@modal|always|please|authors|must _ the|this|your|several|other article|articles|paper|papers|source|sources|author|authors|literature",
        ],
        &[],
    ),
    m(
        "en.mixed.site_cite",
        "sited",
        "cited",
        "“Cited” means referred to; “sited” means placed",
        &[
            "often|frequently|widely|most|commonly|works|references|been|articles|papers|literature|reason _",
        ],
        &[],
    ),
    m(
        "en.mixed.sight_site",
        "site",
        "sight",
        "“Sight” is seeing; a “site” is a place",
        &[
            "love at first _",
            "in plain _",
            "catch|lose|lost|losing|caught _ of",
            "out of _ $",
        ],
        &[],
    ),
    m(
        "en.mixed.sight_site",
        "sight",
        "site",
        "A “site” is a place; “sight” is seeing",
        &[
            "web|building|construction|injection|binding|surgical|archaeological|heritage|sampling|landing|test _",
        ],
        &[],
    ),
];

// ---------------------------------------------------------------------------
// Matching

/// One element of a context.
struct Elem {
    /// `!`: the word is not one of `words`.
    not: bool,
    /// `?`: may be left out.
    maybe: bool,
    words: Vec<Alt>,
}

enum Alt {
    Word(&'static str),
    Starts(&'static str),
    Ends(&'static str),
    Any,
    Number,
    /// A year: four digits.
    Year,
    /// The phrase ends here (`$`).
    End,
    Comma,
}

struct Context {
    /// `^`: the first word starts the sentence.
    start: bool,
    /// The words before the marked one, nearest first.
    before: Vec<Elem>,
    after: Vec<Elem>,
}

struct Rule {
    mixed: &'static Mixed,
    when: Vec<Context>,
    unless: Vec<Context>,
}

fn alternatives(s: &'static str, out: &mut Vec<Alt>) {
    for a in s.split('|') {
        out.push(match a {
            "*" => Alt::Any,
            "#" => Alt::Number,
            "$" => Alt::End,
            "," => Alt::Comma,
            "@year" => Alt::Year,
            _ => {
                if let Some(name) = a.strip_prefix('@') {
                    for w in class(name) {
                        alternatives(w, out);
                    }
                    continue;
                }
                if let Some(x) = a.strip_suffix('*') {
                    Alt::Starts(x)
                } else if let Some(x) = a.strip_prefix('*') {
                    Alt::Ends(x)
                } else {
                    Alt::Word(a)
                }
            }
        });
    }
}

fn context(s: &'static str) -> Context {
    let (s, start) = match s.strip_prefix('^') {
        Some(rest) => (rest, true),
        None => (s, false),
    };
    let mut c = Context {
        start,
        before: Vec::new(),
        after: Vec::new(),
    };
    let mut seen = false;
    for e in s.split(' ') {
        if e == "_" {
            seen = true;
            continue;
        }
        let (e, not) = match e.strip_prefix('!') {
            Some(x) => (x, true),
            None => (e, false),
        };
        let (e, maybe) = match e.strip_suffix('?') {
            Some(x) => (x, true),
            None => (e, false),
        };
        let mut words = Vec::new();
        alternatives(e, &mut words);
        let elem = Elem { not, maybe, words };
        if seen {
            c.after.push(elem);
        } else {
            c.before.push(elem);
        }
    }
    c.before.reverse();
    c
}

fn rules() -> &'static HashMap<&'static str, Vec<Rule>> {
    static RULES: OnceLock<HashMap<&'static str, Vec<Rule>>> = OnceLock::new();
    RULES.get_or_init(|| {
        let mut by_word: HashMap<&'static str, Vec<Rule>> = HashMap::new();
        for mixed in MIXED.iter().chain(MORE) {
            by_word.entry(mixed.wrong).or_default().push(Rule {
                mixed,
                when: mixed.when.iter().map(|c| context(c)).collect(),
                unless: mixed.unless.iter().map(|c| context(c)).collect(),
            });
        }
        by_word
    })
}

impl Alt {
    fn is(&self, word: &Word) -> bool {
        let w = word.lower.as_str();
        match self {
            Alt::Word(x) => w == *x,
            Alt::Starts(x) => w.starts_with(x),
            Alt::Ends(x) => w.len() > x.len() + 1 && w.ends_with(x),
            Alt::Any => word.kind == Tk::Word,
            Alt::Number => word.kind == Tk::Number,
            Alt::Year => w.len() == 4 && w.bytes().all(|b| b.is_ascii_digit()),
            Alt::End | Alt::Comma => false,
        }
    }
}

impl Elem {
    fn is(&self, word: &Word) -> bool {
        word.kind != Tk::Object && self.words.iter().any(|a| a.is(word))
    }

    fn has_end(&self) -> bool {
        self.words.iter().any(|a| matches!(a, Alt::End))
    }
}

/// The words before `w` match; gives the leftmost one.
fn before(t: &Text, w: usize, elems: &[Elem]) -> Option<usize> {
    let Some((e, rest)) = elems.split_first() else {
        return Some(w);
    };
    if e.words.iter().any(|a| matches!(a, Alt::Comma)) && t.punct_before(w) == Some(",") {
        return Some(w);
    }
    let hit = match t.prev(w) {
        Some(p) => e.is(p) != e.not,
        // Nothing there, so it is not one of the words.
        None if e.not => return Some(w),
        None => false,
    };
    if hit && let Some(first) = before(t, w - 1, rest) {
        return Some(first);
    }
    if e.maybe { before(t, w, rest) } else { None }
}

/// Words follow in brackets or quotes: "their (own) room", "a “good” one".
fn phrase_ends(t: &Text, w: usize) -> bool {
    let next = t.tokens[t.words[w].tok + 1..]
        .iter()
        .find(|x| x.kind != Tk::Space);
    match next.map(|x| x.text) {
        Some("“" | "‘" | "\"" | "/" | "-" | "–" | "—" | "€" | "$" | "£") => false,
        // "no effect (p = 0.4)", "no effect (Table 2)"
        Some("(") => t.words.get(w + 1).is_some_and(|n| {
            matches!(
                n.lower.as_str(),
                "p" | "table" | "figure" | "fig" | "see" | "e" | "i"
            )
        }),
        _ => true,
    }
}

fn after(t: &Text, w: usize, elems: &[Elem]) -> bool {
    let Some((e, rest)) = elems.split_first() else {
        return true;
    };
    let hit = match t.next(w, 1) {
        Some(n) => e.is(n) != e.not,
        None if e.has_end() => return !e.not && phrase_ends(t, w),
        None if e.not => return true,
        None => false,
    };
    (hit && after(t, w + 1, rest)) || (e.maybe && after(t, w, rest))
}

fn matches(t: &Text, w: usize, c: &Context) -> bool {
    before(t, w, &c.before).is_some_and(|first| !c.start || t.words[first].first)
        && after(t, w, &c.after)
}

pub(super) fn check(t: &Text, out: &mut Found) {
    let rules = rules();
    for (w, word) in t.words.iter().enumerate() {
        let Some(list) = rules.get(word.lower.as_str()) else {
            continue;
        };
        // LED, WHO's: a name or a heading.
        let mut letters = word.text.chars().filter(|c| c.is_alphabetic());
        if letters.next().is_some_and(char::is_uppercase)
            && letters.next().is_some_and(char::is_uppercase)
        {
            continue;
        }
        for r in list {
            if r.when.iter().any(|c| matches(t, w, c)) && !r.unless.iter().any(|c| matches(t, w, c))
            {
                out.add(
                    word.start,
                    word.end,
                    GRAMMAR,
                    r.mixed.rule,
                    r.mixed.msg,
                    r.mixed
                        .right
                        .split('|')
                        .map(|s| case_like(word.text, s))
                        .collect(),
                );
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Alt, MIXED, MORE, class, rules};

    #[test]
    fn contexts_are_well_formed() {
        for m in MIXED.iter().chain(MORE) {
            assert!(m.rule.starts_with("en.mixed."), "{}", m.rule);
            assert!(!m.when.is_empty(), "{} has no contexts", m.wrong);
            assert!(m.right.split('|').all(|r| r != m.wrong), "{}", m.wrong);
            for c in m.when.iter().chain(m.unless) {
                let words = c.trim_start_matches('^').split(' ');
                assert_eq!(words.filter(|e| *e == "_").count(), 1, "{}: {c}", m.wrong);
                for name in c.split([' ', '|', '!', '?', '^']) {
                    if let Some(name) = name.strip_prefix('@') {
                        let known = name == "year" || !class(name).is_empty();
                        assert!(known, "{}: @{name}", m.wrong);
                    }
                }
            }
        }
        // Only a comma can stand for something that is not a word before it.
        for r in rules().values().flatten() {
            for c in r.when.iter().chain(&r.unless) {
                let ends = c.before.iter().any(|e| e.has_end());
                assert!(!ends, "$ before the word: {}", r.mixed.wrong);
                let comma = c.after.iter().flat_map(|e| &e.words);
                assert!(!comma.into_iter().any(|a| matches!(a, Alt::Comma)));
            }
        }
    }
}
