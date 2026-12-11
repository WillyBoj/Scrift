//! References managed in Scrift: added by DOI, PubMed ID or ISBN, from a .bib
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
    /// Books: the ISBN as printed (digits, maybe with hyphens).
    pub isbn: String,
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
            ("isbn", &self.isbn),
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

    /// The entry as RIS (EndNote, Mendeley, Zotero, RefWorks).
    pub fn to_ris(&self) -> String {
        let ty = match self.kind.as_str() {
            "article" => "JOUR",
            "book" => "BOOK",
            "chapter" => "CHAP",
            "report" => "RPRT",
            "thesis" => "THES",
            "web" => "ELEC",
            _ => "GEN",
        };
        let mut out = format!("TY  - {ty}\r\n");
        let mut line = |tag: &str, v: &str| {
            let v = v.replace(['\r', '\n'], " ");
            if !v.trim().is_empty() {
                out.push_str(&format!("{tag}  - {}\r\n", v.trim()));
            }
        };
        line("ID", &self.key);
        for a in &self.authors {
            line("AU", a);
        }
        for e in &self.editors {
            line("ED", e);
        }
        line("TI", &self.title);
        line(
            if self.kind == "article" { "JO" } else { "T2" },
            &self.container,
        );
        line("PY", &self.year);
        line("VL", &self.volume);
        line("IS", &self.issue);
        let pages = self.pages.replace(['–', '—'], "-");
        match pages.split_once('-') {
            Some((sp, ep)) => {
                line("SP", sp);
                line("EP", ep.trim_start_matches('-'));
            }
            None => line("SP", &pages),
        }
        line("PB", &self.publisher);
        line("CY", &self.place);
        line("ET", &self.edition);
        line("DO", &self.doi);
        line("SN", &self.isbn);
        line("UR", &self.url);
        if !self.pmid.is_empty() {
            line("AN", &self.pmid);
        }
        line("N1", &self.note);
        out.push_str("ER  - \r\n\r\n");
        out
    }

    /// The entry as a source in Word's source list (`b:Source`).
    pub fn to_word_source(&self) -> String {
        let x = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let ty = match self.kind.as_str() {
            "article" => "JournalArticle",
            "book" => "Book",
            "chapter" => "BookSection",
            "report" => "Report",
            "web" => "DocumentFromInternetSite",
            _ => "Misc",
        };
        let people = |names: &[String]| -> String {
            names
                .iter()
                .map(|n| match n.split_once(',') {
                    Some((last, first)) => format!(
                        "<b:Person><b:Last>{}</b:Last><b:First>{}</b:First></b:Person>",
                        x(last.trim()),
                        x(first.trim())
                    ),
                    None => format!("<b:Person><b:Last>{}</b:Last></b:Person>", x(n.trim())),
                })
                .collect()
        };
        let mut out = format!(
            "<b:Source><b:Tag>{}</b:Tag><b:SourceType>{ty}</b:SourceType>",
            x(&self.key)
        );
        let mut roles = String::new();
        if !self.authors.is_empty() {
            roles.push_str(&format!(
                "<b:Author><b:NameList>{}</b:NameList></b:Author>",
                people(&self.authors)
            ));
        }
        if !self.editors.is_empty() {
            roles.push_str(&format!(
                "<b:Editor><b:NameList>{}</b:NameList></b:Editor>",
                people(&self.editors)
            ));
        }
        if !roles.is_empty() {
            out.push_str(&format!("<b:Author>{roles}</b:Author>"));
        }
        let container = match self.kind.as_str() {
            "article" => "JournalName",
            "chapter" => "BookTitle",
            "web" => "InternetSiteTitle",
            _ => "PeriodicalTitle",
        };
        let fields = [
            ("Title", &self.title),
            (container, &self.container),
            ("Year", &self.year),
            ("Volume", &self.volume),
            ("Issue", &self.issue),
            ("Pages", &self.pages),
            ("Publisher", &self.publisher),
            ("City", &self.place),
            ("Edition", &self.edition),
            ("DOI", &self.doi),
            ("StandardNumber", &self.isbn),
            ("URL", &self.url),
            ("Comments", &self.note),
        ];
        for (name, v) in fields {
            if !v.trim().is_empty() {
                out.push_str(&format!("<b:{name}>{}</b:{name}>", x(v.trim())));
            }
        }
        out.push_str("</b:Source>");
        out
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

/// A file format references can be exported in.
pub fn export(refs: &[Reference], format: &str) -> Result<String, String> {
    match format {
        "bib" => Ok(refs
            .iter()
            .map(Reference::to_bibtex)
            .collect::<Vec<_>>()
            .join("\n")),
        "ris" => Ok(refs.iter().map(Reference::to_ris).collect()),
        "xml" => Ok(format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<b:Sources SelectedStyle=\"\" xmlns:b=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\" xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/bibliography\">{}</b:Sources>\r\n",
            refs.iter()
                .map(Reference::to_word_source)
                .collect::<String>()
        )),
        _ => Err(format!("Unknown reference format: {format}")),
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
    let isbn = e
        .serial_number()
        .and_then(|s| s.0.get("isbn"))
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
        isbn: field(isbn),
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
            // SN is an ISBN for books, an ISSN for journals.
            "SN" if r.isbn.is_empty() && clean_isbn(value).is_some() => {
                r.isbn = value.split_whitespace().next().unwrap_or(value).into()
            }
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

/// What the user typed in "Add by DOI or PubMed ID" or "Add by ISBN".
pub enum Identifier {
    Doi(String),
    Pmid(String),
    /// Ten or thirteen characters, digits (and a final X), no hyphens.
    Isbn(String),
}

pub fn identify(input: &str) -> Option<Identifier> {
    let t = input.trim();
    if t.to_lowercase().contains("10.") && t.contains('/') {
        return Some(Identifier::Doi(clean_doi(t)));
    }
    if let Some(isbn) = clean_isbn(t) {
        return Some(Identifier::Isbn(isbn));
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

/// The same book's ISBN in the other form: a ten-digit ISBN as thirteen
/// digits (978 prefix) and a 978 thirteen-digit ISBN as ten. Catalogues
/// often file a book under only one of them. Takes a bare ISBN.
pub fn isbn_other_form(isbn: &str) -> Option<String> {
    let digits = |s: &str| -> Option<Vec<u32>> { s.chars().map(|c| c.to_digit(10)).collect() };
    match isbn.len() {
        10 => {
            let mut d = digits(&format!("978{}", &isbn[..9]))?;
            let sum: u32 = d
                .iter()
                .enumerate()
                .map(|(i, v)| if i % 2 == 0 { *v } else { v * 3 })
                .sum();
            d.push((10 - sum % 10) % 10);
            Some(
                d.iter()
                    .map(|v| char::from_digit(*v, 10).unwrap())
                    .collect(),
            )
        }
        13 if isbn.starts_with("978") => {
            let d = digits(&isbn[3..12])?;
            let sum: u32 = d.iter().enumerate().map(|(i, v)| (10 - i as u32) * v).sum();
            let check = (11 - sum % 11) % 11;
            let mut out: String = isbn[3..12].into();
            out.push(if check == 10 {
                'X'
            } else {
                char::from_digit(check, 10)?
            });
            Some(out)
        }
        _ => None,
    }
}

/// "ISBN 978-0-19-..." or "0-19-..." -> the bare ISBN, if its check digit
/// is right. Ten-digit ISBNs may end in X.
pub fn clean_isbn(input: &str) -> Option<String> {
    let t = input.trim();
    let lower = t.to_lowercase();
    let t = lower
        .strip_prefix("isbn-13")
        .or_else(|| lower.strip_prefix("isbn-10"))
        .or_else(|| lower.strip_prefix("isbn13"))
        .or_else(|| lower.strip_prefix("isbn10"))
        .or_else(|| lower.strip_prefix("isbn"))
        .unwrap_or(&lower)
        .trim_start_matches([':', ' '])
        .trim();
    if !t
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '-' | ' ' | 'x'))
    {
        return None;
    }
    let bare: String = t
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'x')
        .collect::<String>()
        .to_uppercase();
    let digit = |c: char| c.to_digit(10);
    match bare.len() {
        10 => {
            let mut sum = 0;
            for (i, c) in bare.chars().enumerate() {
                let v = match (i, c) {
                    (9, 'X') => 10,
                    _ => digit(c)?,
                };
                sum += v * (10 - i as u32);
            }
            (sum % 11 == 0).then_some(bare)
        }
        13 => {
            if !(bare.starts_with("978") || bare.starts_with("979")) {
                return None;
            }
            let mut sum = 0;
            for (i, c) in bare.chars().enumerate() {
                sum += digit(c)? * if i % 2 == 0 { 1 } else { 3 };
            }
            (sum % 10 == 0).then_some(bare)
        }
        _ => None,
    }
}

/// "Kenneth J. Rothman" -> "Rothman, Kenneth J."; "Ludwig van Beethoven"
/// -> "van Beethoven, Ludwig". Names that already have a comma are kept.
pub fn last_first(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.contains(',') || !name.contains(' ') {
        return name;
    }
    let words: Vec<&str> = name.split(' ').collect();
    // The family name starts at a lower-case particle (van, de, von, da…)
    // or else is the last word.
    let mut start = words.len() - 1;
    while start > 1
        && words[start - 1]
            .chars()
            .next()
            .is_some_and(char::is_lowercase)
    {
        start -= 1;
    }
    format!("{}, {}", words[start..].join(" "), words[..start].join(" "))
}

/// "3rd ed.", "Third edition", "3" -> "3". Other texts ("Revised ed.")
/// are kept as they are.
pub fn clean_edition(s: &str) -> String {
    let s = s.trim();
    let digits: String = s.chars().take_while(char::is_ascii_digit).collect();
    if !digits.is_empty() {
        return digits;
    }
    const WORDS: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    let first = s.split_whitespace().next().unwrap_or("").to_lowercase();
    match WORDS.iter().position(|w| *w == first) {
        Some(i) => (i + 1).to_string(),
        None => s.to_string(),
    }
}

/// A book from Open Library's books API (`jscmd=data`), with the
/// edition name from its edition record if there is one.
pub fn from_open_library(json: &Value, isbn: &str, edition: Option<&Value>) -> Option<Reference> {
    let rec = json.get(format!("ISBN:{isbn}"))?;
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let names = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| {
                a.iter()
                    .map(|x| s(&x["name"]))
                    .filter(|n| !n.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut title = s(&rec["title"]);
    let subtitle = s(&rec["subtitle"]);
    if !subtitle.is_empty() {
        title = format!("{title}: {subtitle}");
    }
    if title.is_empty() {
        return None;
    }
    let edition = edition
        .map(|e| clean_edition(&s(&e["edition_name"])))
        .unwrap_or_default();
    Some(Reference {
        kind: "book".into(),
        title,
        authors: names(&rec["authors"])
            .iter()
            .map(|n| last_first(n))
            .collect(),
        year: year_in(&s(&rec["publish_date"])),
        publisher: names(&rec["publishers"]).join("; "),
        place: names(&rec["publish_places"])
            .first()
            .cloned()
            .unwrap_or_default(),
        edition,
        isbn: isbn.into(),
        ..Default::default()
    })
}

/// A book from the Google Books volumes API (the first match).
pub fn from_google_books(json: &Value, isbn: &str) -> Option<Reference> {
    let info = &json["items"].as_array()?.first()?["volumeInfo"];
    let s = |v: &Value| v.as_str().unwrap_or("").trim().to_string();
    let mut title = s(&info["title"]);
    let subtitle = s(&info["subtitle"]);
    if !subtitle.is_empty() {
        title = format!("{title}: {subtitle}");
    }
    if title.is_empty() {
        return None;
    }
    let authors = info["authors"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| last_first(&s(x)))
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(Reference {
        kind: "book".into(),
        title,
        authors,
        year: year_in(&s(&info["publishedDate"])),
        publisher: s(&info["publisher"]),
        isbn: isbn.into(),
        ..Default::default()
    })
}

/// The first four-digit year in a date such as "March 2012" or "2012-03-01".
fn year_in(date: &str) -> String {
    let chars: Vec<char> = date.chars().collect();
    chars
        .windows(4)
        .find(|w| w.iter().all(char::is_ascii_digit))
        .map(|w| w.iter().collect())
        .unwrap_or_default()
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

    #[test]
    fn reads_isbns_and_books() {
        assert!(
            matches!(identify("ISBN 978-0-306-40615-7"), Some(Identifier::Isbn(i)) if i == "9780306406157")
        );
        assert!(
            matches!(identify("0-306-40615-2"), Some(Identifier::Isbn(i)) if i == "0306406152")
        );
        assert_eq!(clean_isbn("080442957X").as_deref(), Some("080442957X"));
        assert!(clean_isbn("978-0-306-40615-8").is_none()); // wrong check digit
        assert_eq!(
            isbn_other_form("0306406152").as_deref(),
            Some("9780306406157")
        );
        assert_eq!(
            isbn_other_form("9780306406157").as_deref(),
            Some("0306406152")
        );
        assert_eq!(
            isbn_other_form("9780804429573").as_deref(),
            Some("080442957X")
        );
        assert_eq!(isbn_other_form("9791234567896"), None); // 979 has no ten-digit form
        // A PubMed ID is still a PubMed ID.
        assert!(matches!(identify("31234567"), Some(Identifier::Pmid(_))));

        assert_eq!(last_first("Kenneth J. Rothman"), "Rothman, Kenneth J.");
        assert_eq!(last_first("Ludwig van Beethoven"), "van Beethoven, Ludwig");
        assert_eq!(last_first("Rothman, K."), "Rothman, K.");
        assert_eq!(clean_edition("3rd ed."), "3");
        assert_eq!(clean_edition("Second edition"), "2");
        assert_eq!(clean_edition("Revised"), "Revised");

        let ol: Value = serde_json::from_str(r#"{"ISBN:9780306406157":{"title":"Modern epidemiology","subtitle":"a primer","authors":[{"name":"Kenneth J. Rothman"},{"name":"Sander Greenland"}],"publishers":[{"name":"Lippincott"}],"publish_places":[{"name":"Philadelphia"}],"publish_date":"2008"}}"#).unwrap();
        let ed: Value = serde_json::from_str(r#"{"edition_name":"3rd ed."}"#).unwrap();
        let b = from_open_library(&ol, "9780306406157", Some(&ed)).unwrap();
        assert_eq!(b.kind, "book");
        assert_eq!(b.title, "Modern epidemiology: a primer");
        assert_eq!(b.authors, vec!["Rothman, Kenneth J.", "Greenland, Sander"]);
        assert_eq!((b.year.as_str(), b.edition.as_str()), ("2008", "3"));
        assert_eq!(
            (b.publisher.as_str(), b.place.as_str()),
            ("Lippincott", "Philadelphia")
        );
        assert!(from_open_library(&serde_json::json!({}), "9780306406157", None).is_none());

        let gb: Value = serde_json::from_str(r#"{"items":[{"volumeInfo":{"title":"Epidemiology","authors":["Leon Gordis"],"publisher":"Elsevier","publishedDate":"2013-11-01"}}]}"#).unwrap();
        let g = from_google_books(&gb, "0306406152").unwrap();
        assert_eq!(g.authors, vec!["Gordis, Leon"]);
        assert_eq!(g.year, "2013");
        assert!(from_google_books(&serde_json::json!({"totalItems":0}), "x").is_none());

        // The ISBN goes into BibTeX and comes back.
        let back = &from_bibtex(
            &Reference {
                key: "r08".into(),
                ..b
            }
            .to_bibtex(),
        )
        .unwrap()[0];
        assert_eq!(back.isbn, "9780306406157");
        assert_eq!(back.edition, "3");
        let ris = &from_ris("TY  - BOOK\nTI  - A book\nSN  - 978-0-306-40615-7\nER  - \n")[0];
        assert_eq!(ris.isbn, "978-0-306-40615-7");
    }

    #[test]
    fn exported_references_read_back() {
        let r = Reference {
            key: "doll1950smoking".into(),
            kind: "article".into(),
            title: "Smoking & carcinoma of the lung".into(),
            authors: vec!["Doll, Richard".into(), "Hill, A. Bradford".into()],
            year: "1950".into(),
            container: "BMJ".into(),
            volume: "2".into(),
            issue: "4682".into(),
            pages: "739-748".into(),
            doi: "10.1136/bmj.2.4682.739".into(),
            pmid: "14772469".into(),
            ..Default::default()
        };
        let book = Reference {
            key: "rothman2008modern".into(),
            kind: "book".into(),
            title: "Modern epidemiology".into(),
            authors: vec!["Rothman, Kenneth J.".into()],
            year: "2008".into(),
            publisher: "Lippincott".into(),
            place: "Philadelphia".into(),
            edition: "3".into(),
            isbn: "9780781755641".into(),
            ..Default::default()
        };
        let all = [r.clone(), book.clone()];

        let ris = from_ris(&export(&all, "ris").unwrap());
        assert_eq!(ris.len(), 2);
        assert_eq!(ris[0].authors, r.authors);
        assert_eq!(
            (ris[0].pages.as_str(), ris[0].doi.as_str()),
            ("739-748", r.doi.as_str())
        );
        assert_eq!(
            (ris[1].isbn.as_str(), ris[1].edition.as_str()),
            ("9780781755641", "3")
        );

        let bib = from_bibtex(&export(&all, "bib").unwrap()).unwrap();
        assert_eq!(bib.len(), 2);
        assert_eq!(bib[0].title, r.title);

        let (word, _) = crate::docx_import::word_sources(export(&all, "xml").unwrap().as_bytes());
        assert_eq!(word.len(), 2);
        assert_eq!(word[0].0, "doll1950smoking");
        assert_eq!(word[0].1.title, r.title);
        assert_eq!(word[0].1.container, "BMJ");
        assert_eq!(word[1].1.publisher, "Lippincott");
        assert!(export(&all, "docx").is_err());
    }
}
