//! References managed in Scrift: added by DOI or PubMed ID, from a .bib
//! or .ris file, or typed in. They are kept as simple records in
//! `references.json` and written out as BibTeX, merged with the linked
//! Zotero export (which stays the master for its own entries) into the one
//! file Typst reads.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One reference, with the fields a paper's reference list needs.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Reference {
    pub key: String,
    /// `article`, `book`, `chapter`, `report`, `thesis`, `web` or `misc`.
    pub kind: String,
    pub title: String,
    /// "Last, First" each.
    pub authors: Vec<String>,
    pub editors: Vec<String>,
    pub year: String,
    /// Journal, or the book a chapter is in.
    pub container: String,
    pub volume: String,
    pub issue: String,
    pub pages: String,
    pub publisher: String,
    pub place: String,
    pub edition: String,
    pub doi: String,
    pub pmid: String,
    pub url: String,
    pub note: String,
}

pub const KINDS: &[(&str, &str)] = &[
    ("article", "Journal article"),
    ("book", "Book"),
    ("chapter", "Book chapter"),
    ("report", "Report"),
    ("thesis", "Thesis"),
    ("web", "Web page"),
    ("misc", "Other"),
];

/// Keeps BibTeX's special characters from breaking the file. Braces must
/// balance, so stray ones are dropped.
fn bib_value(s: &str) -> String {
    let mut depth = 0i32;
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '{' => {
                depth += 1;
                out.push(c);
            }
            '}' if depth > 0 => {
                depth -= 1;
                out.push(c);
            }
            '}' => {}
            '\n' | '\r' => out.push(' '),
            '%' => out.push_str("\\%"),
            '&' => out.push_str("\\&"),
            '#' => out.push_str("\\#"),
            c => out.push(c),
        }
    }
    for _ in 0..depth {
        out.push('}');
    }
    out.trim().to_string()
}

/// Keys are used in BibTeX and in Typst labels: letters, digits and - _ : .
pub fn clean_key(key: &str) -> String {
    key.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
        .take(60)
        .collect()
}

/// A readable, unique key: first author's last name, year, first word.
pub fn make_key(r: &Reference, taken: &HashSet<String>) -> String {
    let last = r
        .authors
        .first()
        .map(|a| a.split(',').next().unwrap_or(a).trim().to_string())
        .unwrap_or_else(|| "ref".into());
    let word = r
        .title
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .find(|w| {
            w.len() > 3
                && !["the", "with", "from", "into", "among", "between"]
                    .contains(&w.to_lowercase().as_str())
        })
        .unwrap_or("");
    let ascii = |s: &str| -> String {
        s.chars()
            .map(|c| match c {
                'æ' | 'Æ' => 'a',
                'ø' | 'Ø' => 'o',
                'å' | 'Å' => 'a',
                'ö' | 'Ö' | 'ó' => 'o',
                'ä' | 'Ä' | 'á' => 'a',
                'ü' | 'Ü' | 'ú' => 'u',
                'é' | 'è' | 'É' => 'e',
                c => c,
            })
            .filter(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let base = format!(
        "{}{}{}",
        ascii(&last),
        r.year
            .chars()
            .filter(char::is_ascii_digit)
            .collect::<String>(),
        ascii(word)
    );
    let base = if base.is_empty() {
        "ref".to_string()
    } else {
        base
    };
    if !taken.contains(&base) {
        return base;
    }
    for suffix in 'a'..='z' {
        let k = format!("{base}{suffix}");
        if !taken.contains(&k) {
            return k;
        }
    }
    format!("{base}{}", taken.len())
}

impl Reference {
    /// The entry as BibTeX.
    pub fn to_bibtex(&self) -> String {
        let (kind, container_field) = match self.kind.as_str() {
            "article" => ("article", "journal"),
            "book" => ("book", ""),
            "chapter" => ("incollection", "booktitle"),
            "report" => ("techreport", ""),
            "thesis" => ("phdthesis", ""),
            "web" => ("online", ""),
            _ => ("misc", "howpublished"),
        };
        let mut fields: Vec<(&str, String)> =
            vec![("title", format!("{{{}}}", bib_value(&self.title)))];
        if !self.authors.is_empty() {
            fields.push((
                "author",
                self.authors
                    .iter()
                    .map(|a| bib_value(a))
                    .collect::<Vec<_>>()
                    .join(" and "),
            ));
        }
        if !self.editors.is_empty() {
            fields.push((
                "editor",
                self.editors
                    .iter()
                    .map(|a| bib_value(a))
                    .collect::<Vec<_>>()
                    .join(" and "),
            ));
        }
        let simple = [
            ("year", &self.year),
            ("volume", &self.volume),
            ("number", &self.issue),
            ("pages", &self.pages),
            ("edition", &self.edition),
            ("address", &self.place),
            ("doi", &self.doi),
            ("url", &self.url),
            ("note", &self.note),
        ];
        if !container_field.is_empty() && !self.container.trim().is_empty() {
            fields.push((container_field, bib_value(&self.container)));
        }
        if !self.publisher.trim().is_empty() {
            let field = match self.kind.as_str() {
                "report" => "institution",
                "thesis" => "school",
                _ => "publisher",
            };
            fields.push((field, bib_value(&self.publisher)));
        }
        for (name, v) in simple {
            if !v.trim().is_empty() {
                let v = if name == "pages" {
                    v.replace(['–', '—'], "--").replace(" -- ", "--")
                } else {
                    v.to_string()
                };
                let v = if name == "pages" && !v.contains("--") {
                    v.replacen('-', "--", 1)
                } else {
                    v
                };
                fields.push((name, bib_value(&v)));
            }
        }
        if !self.pmid.trim().is_empty() {
            fields.push(("pmid", bib_value(&self.pmid)));
        }
        let body: Vec<String> = fields
            .iter()
            .map(|(k, v)| format!("  {k} = {{{v}}}"))
            .collect();
        format!(
            "@{kind}{{{},\n{}\n}}\n",
            clean_key(&self.key),
            body.join(",\n")
        )
    }

    /// Normalised title for spotting duplicates.
    pub fn title_key(&self) -> String {
        self.title
            .to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }
}

/// Splits BibTeX text into (key, raw entry) pairs, keeping each entry's
/// text exactly as it was. Comments and @string/@preamble blocks are kept
/// with an empty key.
pub fn split_bibtex(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let bytes: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != '@' {
            i += 1;
            continue;
        }
        let start = i;
        let open = match bytes[i..].iter().position(|&c| c == '{' || c == '(') {
            Some(p) => i + p,
            None => break,
        };
        let kind: String = bytes[start + 1..open]
            .iter()
            .collect::<String>()
            .trim()
            .to_lowercase();
        let mut depth = 0;
        let mut j = open;
        while j < bytes.len() {
            match bytes[j] {
                '{' | '(' => depth += 1,
                '}' | ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        let end = (j + 1).min(bytes.len());
        let raw: String = bytes[start..end].iter().collect();
        let key = if matches!(kind.as_str(), "string" | "preamble" | "comment") {
            String::new()
        } else {
            raw[raw.find(['{', '(']).map(|p| p + 1).unwrap_or(0)..]
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        };
        out.push((key, raw));
        i = end;
    }
    out
}

/// The one file Typst reads: the user's own references first, then the
/// linked (Zotero) ones whose key is not overridden.
pub fn merge(own: &[Reference], linked: Option<&str>) -> String {
    let mut out = String::from(
        "% Made by Scrift from references.json and references.bib. Edit those, not this file.\n\n",
    );
    let own_keys: HashSet<&str> = own.iter().map(|r| r.key.as_str()).collect();
    for r in own {
        out.push_str(&r.to_bibtex());
        out.push('\n');
    }
    if let Some(text) = linked {
        for (key, raw) in split_bibtex(text) {
            if key.is_empty() || !own_keys.contains(key.as_str()) {
                out.push_str(&raw);
                out.push_str("\n\n");
            }
        }
    }
    out
}

/// Reads a reference from hayagriva's parsed BibTeX entry (Zotero export,
/// doi.org lookup, imported .bib).
pub fn from_entry(e: &hayagriva::Entry) -> Reference {
    use hayagriva::types::EntryType;
    let names = |p: Option<&[hayagriva::types::Person]>| -> Vec<String> {
        p.unwrap_or(&[])
            .iter()
            .map(|p| match &p.given_name {
                Some(g) => format!("{}, {}", p.name, g),
                None => p.name.clone(),
            })
            .collect()
    };
    let parent = e.parents().first();
    let kind = match e.entry_type() {
        EntryType::Article => "article",
        EntryType::Book => "book",
        EntryType::Chapter | EntryType::Anthology => {
            if parent.is_some() {
                "chapter"
            } else {
                "book"
            }
        }
        EntryType::Report => "report",
        EntryType::Thesis => "thesis",
        EntryType::Web => "web",
        _ => {
            if parent
                .map(|p| *p.entry_type() == EntryType::Periodical)
                .unwrap_or(false)
            {
                "article"
            } else {
                "misc"
            }
        }
    };
    let field = |f: Option<String>| f.unwrap_or_default();
    let volume = e
        .volume()
        .or_else(|| parent.and_then(|p| p.volume()))
        .map(|v| v.to_string());
    let issue = e
        .issue()
        .or_else(|| parent.and_then(|p| p.issue()))
        .map(|v| v.to_string());
    let publisher = e
        .publisher()
        .or_else(|| parent.and_then(|p| p.publisher()))
        .and_then(|p| p.name())
        .map(|p| p.to_string());
    let place = e
        .publisher()
        .or_else(|| parent.and_then(|p| p.publisher()))
        .and_then(|p| p.location())
        .map(|p| p.to_string());
    let doi = e
        .serial_number()
        .and_then(|s| s.0.get("doi"))
        .map(|s| s.to_string());
    let pmid = e
        .serial_number()
        .and_then(|s| s.0.get("pmid"))
        .map(|s| s.to_string());
    let pages = e.page_range().map(|p| p.to_string().replace('–', "-"));
    Reference {
        key: e.key().to_string(),
        kind: kind.into(),
        title: field(e.title().map(|t| t.to_string())),
        authors: names(e.authors()),
        editors: names(e.editors().or_else(|| parent.and_then(|p| p.editors()))),
        year: e.date_any().map(|d| d.year.to_string()).unwrap_or_default(),
        container: field(parent.and_then(|p| p.title()).map(|t| t.to_string())),
        volume: field(volume),
        issue: field(issue),
        pages: field(pages),
        publisher: field(publisher),
        place: field(place),
        edition: field(e.edition().map(|x| x.to_string())),
        doi: field(doi),
        pmid: field(pmid),
        url: field(e.url().map(|u| u.value.to_string())),
        note: field(e.note().map(|n| n.to_string())),
    }
}

/// References in BibTeX text.
pub fn from_bibtex(text: &str) -> Result<Vec<Reference>, String> {
    let lib = hayagriva::io::from_biblatex_str(text)
        .map_err(|e| format!("The BibTeX could not be read ({} problem(s))", e.len()))?;
    Ok(lib.iter().map(from_entry).collect())
}

/// References in a RIS file (EndNote, Mendeley, PubMed, journal sites).
pub fn from_ris(text: &str) -> Vec<Reference> {
    let mut out = vec![];
    let mut cur: Option<Reference> = None;
    let (mut sp, mut ep) = (String::new(), String::new());
    for line in text.lines() {
        let line = line.trim_end();
        if line.len() < 2 {
            continue;
        }
        // "TY  - JOUR": a two-letter tag, spaces, a dash, the value.
        let tag = line.get(..2).unwrap_or("");
        let rest = line.get(2..).unwrap_or("").trim_start();
        if !tag
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            || !rest.starts_with('-')
        {
            continue; // a continued line or junk
        }
        let value = rest[1..].trim();
        if tag == "TY" {
            let kind = match value {
                "JOUR" | "JFULL" | "EJOUR" | "MGZN" | "NEWS" => "article",
                "BOOK" | "EBOOK" | "EDBOOK" => "book",
                "CHAP" | "ECHAP" => "chapter",
                "RPRT" | "GOVDOC" => "report",
                "THES" => "thesis",
                "ELEC" | "WEB" | "BLOG" => "web",
                _ => "misc",
            };
            cur = Some(Reference {
                kind: kind.into(),
                ..Default::default()
            });
            sp.clear();
            ep.clear();
            continue;
        }
        let Some(r) = cur.as_mut() else { continue };
        match tag {
            "AU" | "A1" => r.authors.push(value.into()),
            "ED" | "A2" | "A3" if r.kind == "chapter" || tag == "ED" => {
                r.editors.push(value.into())
            }
            "TI" | "T1" if r.title.is_empty() => r.title = value.into(),
            "JO" | "JF" | "T2" | "JA" | "J2" | "BT" if r.container.is_empty() => {
                r.container = value.into()
            }
            "PY" | "Y1" | "DA" if r.year.is_empty() => {
                r.year = value.chars().filter(char::is_ascii_digit).take(4).collect()
            }
            "VL" => r.volume = value.into(),
            "IS" => r.issue = value.into(),
            "SP" => sp = value.into(),
            "EP" => ep = value.into(),
            "PB" => r.publisher = value.into(),
            "CY" => r.place = value.into(),
            "ET" => r.edition = value.into(),
            "DO" => r.doi = clean_doi(value),
            "UR" | "L2" if r.url.is_empty() => r.url = value.into(),
            "AN" | "C1" if value.chars().all(|c| c.is_ascii_digit()) && r.pmid.is_empty() => {
                r.pmid = value.into()
            }
            "ER" => {
                let mut done = cur.take().unwrap();
                done.pages = match (sp.is_empty(), ep.is_empty()) {
                    (false, false) => format!("{sp}-{ep}"),
                    (false, true) => sp.clone(),
                    _ => String::new(),
                };
                out.push(done);
            }
            _ => {}
        }
    }
    out
}

/// "https://doi.org/10.1/x", "doi:10.1/x" -> "10.1/x".
pub fn clean_doi(s: &str) -> String {
    let s = s.trim();
    let lower = s.to_lowercase();
    let start = lower.find("10.").unwrap_or(0);
    s[start..]
        .trim()
        .trim_end_matches(['.', ',', ';'])
        .to_string()
}

/// What the user typed in "Add by DOI or PubMed ID".
pub enum Identifier {
    Doi(String),
    Pmid(String),
}

pub fn identify(input: &str) -> Option<Identifier> {
    let t = input.trim();
    if t.to_lowercase().contains("10.") && t.contains('/') {
        return Some(Identifier::Doi(clean_doi(t)));
    }
    let digits: String = t
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if (1..=9).contains(&digits.len())
        && t.to_lowercase()
            .replace("pmid", "")
            .trim()
            .trim_start_matches(':')
            .trim()
            == digits
    {
        return Some(Identifier::Pmid(digits));
    }
    None
}

/// A PubMed record from NCBI's esummary JSON.
pub fn from_pubmed(json: &Value, pmid: &str) -> Option<Reference> {
    let rec = &json["result"][pmid];
    if !rec.is_object() || rec.get("error").is_some() {
        return None;
    }
    let s = |k: &str| rec[k].as_str().unwrap_or("").trim().to_string();
    let authors = rec["authors"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["authtype"].as_str().unwrap_or("Author") == "Author")
                .filter_map(|x| x["name"].as_str())
                .map(|n| {
                    // "Smith AB" -> "Smith, A. B."
                    match n.rsplit_once(' ') {
                        Some((last, initials))
                            if initials.chars().all(|c| c.is_ascii_uppercase()) =>
                        {
                            let given: Vec<String> =
                                initials.chars().map(|c| format!("{c}.")).collect();
                            format!("{last}, {}", given.join(" "))
                        }
                        _ => n.to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    let doi = rec["articleids"]
        .as_array()
        .and_then(|ids| ids.iter().find(|i| i["idtype"] == "doi"))
        .and_then(|i| i["value"].as_str())
        .unwrap_or("")
        .to_string();
    let title = s("title").trim_end_matches('.').to_string();
    Some(Reference {
        key: String::new(),
        kind: "article".into(),
        title,
        authors,
        year: s("pubdate").chars().take(4).collect(),
        container: if s("fulljournalname").is_empty() {
            s("source")
        } else {
            s("fulljournalname")
        },
        volume: s("volume"),
        issue: s("issue"),
        pages: s("pages"),
        doi,
        pmid: pmid.into(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bibtex_round_trip_keeps_the_fields() {
        let r = Reference {
            key: "smith2020incidence".into(),
            kind: "article".into(),
            title: "Incidence of {Type} 2 diabetes & obesity: 100% {".into(),
            authors: vec!["Smith, Anna".into(), "Jensen, Lars".into()],
            year: "2020".into(),
            container: "Clinical Epidemiology".into(),
            volume: "12".into(),
            issue: "3".into(),
            pages: "101-110".into(),
            doi: "10.2147/CLEP.S123".into(),
            ..Default::default()
        };
        let text = r.to_bibtex();
        assert!(text.contains("pages = {101--110}"));
        let back = from_bibtex(&text).unwrap();
        assert_eq!(back.len(), 1);
        let b = &back[0];
        assert_eq!(b.key, "smith2020incidence");
        assert_eq!(b.authors, vec!["Smith, Anna", "Jensen, Lars"]);
        assert_eq!(b.container, "Clinical Epidemiology");
        assert_eq!(b.volume, "12");
        assert_eq!(b.doi, "10.2147/CLEP.S123");
        assert!(b.title.contains("obesity"));
    }

    #[test]
    fn reads_what_doi_org_sends() {
        let text = "@article{Huang_2020, title={Clinical features of patients infected with 2019 novel coronavirus in Wuhan, China}, volume={395}, ISSN={0140-6736}, url={http://dx.doi.org/10.1016/S0140-6736(20)30183-5}, DOI={10.1016/s0140-6736(20)30183-5}, number={10223}, journal={The Lancet}, publisher={Elsevier BV}, author={Huang, Chaolin and Wang, Yeming and Li, Xingwang}, year={2020}, month=feb, pages={497–506} }";
        let r = &from_bibtex(text).unwrap()[0];
        assert_eq!(r.kind, "article");
        assert_eq!(r.container, "The Lancet");
        assert_eq!(r.volume, "395");
        assert_eq!(r.issue, "10223");
        assert_eq!(r.pages, "497-506");
        assert_eq!(r.year, "2020");
        assert_eq!(r.authors.len(), 3);
        assert_eq!(r.doi.to_lowercase(), "10.1016/s0140-6736(20)30183-5");
    }

    #[test]
    fn merge_lets_own_entries_override_linked_ones() {
        let linked = "@article{a, title={Old}, author={X, Y}, year={2001}}\n@book{b, title={Kept}, author={Z, W}, year={1999}}\n";
        let own = vec![Reference {
            key: "a".into(),
            kind: "article".into(),
            title: "New".into(),
            year: "2002".into(),
            ..Default::default()
        }];
        let merged = merge(&own, Some(linked));
        let refs = from_bibtex(&merged).unwrap();
        assert_eq!(refs.len(), 2);
        assert_eq!(refs.iter().find(|r| r.key == "a").unwrap().title, "New");
        assert!(refs.iter().any(|r| r.key == "b"));
    }

    #[test]
    fn reads_ris_and_identifiers_and_pubmed() {
        let ris = "TY  - JOUR\nAU  - Smith, Anna\nAU  - Jensen, Lars\nTI  - A study\nJO  - Lancet\nPY  - 2019/05/01\nVL  - 393\nSP  - 100\nEP  - 110\nDO  - https://doi.org/10.1016/S0140-6736(19)30000-1\nER  - \n";
        let r = &from_ris(ris)[0];
        assert_eq!(r.pages, "100-110");
        assert_eq!(r.year, "2019");
        assert_eq!(r.doi, "10.1016/S0140-6736(19)30000-1");
        assert!(
            matches!(identify("doi:10.1000/xyz"), Some(Identifier::Doi(d)) if d == "10.1000/xyz")
        );
        assert!(matches!(identify("PMID: 31234567"), Some(Identifier::Pmid(p)) if p == "31234567"));
        assert!(identify("hello").is_none());
        let json: Value = serde_json::from_str(r#"{"result":{"31234567":{"title":"Diabetes and dementia.","authors":[{"name":"Smith AB","authtype":"Author"}],"pubdate":"2019 May","fulljournalname":"The Lancet","volume":"393","issue":"10","pages":"100-10","articleids":[{"idtype":"doi","value":"10.1/x"}]}}}"#).unwrap();
        let p = from_pubmed(&json, "31234567").unwrap();
        assert_eq!(p.authors, vec!["Smith, A. B."]);
        assert_eq!(p.title, "Diabetes and dementia");
        assert_eq!(p.doi, "10.1/x");
        let mut taken = HashSet::new();
        let k = make_key(&p, &taken);
        assert_eq!(k, "smith2019diabetes");
        taken.insert(k);
        assert_eq!(make_key(&p, &taken), "smith2019diabetesa");
    }
}
