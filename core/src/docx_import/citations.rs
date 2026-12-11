//! Citations in a Word document, turned into Scrift citations and
//! references: Zotero and Mendeley fields (CSL-JSON), Mendeley Cite content
//! controls, EndNote fields (EndNote XML), and Word's own citations with the
//! sources kept in the document (References → Manage Sources).

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::{El, parse_xml};
use crate::refs::{self, Reference};

/// A citation found in the text: the keys it cites, and a page or other
/// locator for the last of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Cite {
    pub keys: Vec<String>,
    pub supplement: String,
    /// `year` when every author was left out (Zotero "Omit author").
    pub form: Option<&'static str>,
}

/// What a field or content control is, as far as references go.
pub enum Found {
    Citation(Cite),
    /// The reference list, which Scrift builds itself.
    Bibliography,
    /// A citation field that could not be read: its text is kept.
    Unreadable,
    Other,
}

/// Collects the references cited in a document, giving each a key and
/// recognising the same work cited again (by its Zotero/Mendeley/EndNote
/// id, DOI, PubMed ID, or title and year).
#[derive(Default)]
pub struct Library {
    pub refs: Vec<Reference>,
    ids: HashMap<String, String>,
    taken: HashSet<String>,
    /// Word's own sources by tag (lowercase), all added up front.
    word_tags: HashMap<String, String>,
    /// A citation style the document names, as a Scrift style name.
    pub style: Option<String>,
}

impl Library {
    /// Starts with Word's own sources: they are the document's source
    /// list, cited or not.
    pub fn new(word_sources: Vec<(String, Reference)>) -> Library {
        let mut lib = Library::default();
        for (tag, r) in word_sources {
            let key = lib.add(r, vec![format!("word:{}", tag.to_lowercase())]);
            lib.word_tags.insert(tag.to_lowercase(), key);
        }
        lib
    }

    /// Adds a reference unless it is already there; returns its key.
    fn add(&mut self, mut r: Reference, mut ids: Vec<String>) -> String {
        if !r.doi.is_empty() {
            ids.push(format!("doi:{}", r.doi.to_lowercase()));
        }
        if !r.pmid.is_empty() {
            ids.push(format!("pmid:{}", r.pmid));
        }
        let tk = r.title_key();
        if !tk.is_empty() {
            ids.push(format!("title:{tk}:{}", r.year));
        }
        if let Some(key) = ids.iter().find_map(|i| self.ids.get(i)).cloned() {
            for i in ids {
                self.ids.entry(i).or_insert_with(|| key.clone());
            }
            return key;
        }
        if r.title.trim().is_empty() && r.authors.is_empty() {
            r.title = "Untitled".into();
        }
        r.key = refs::make_key(&r, &self.taken);
        self.taken.insert(r.key.clone());
        for i in ids {
            self.ids.insert(i, r.key.clone());
        }
        let key = r.key.clone();
        self.refs.push(r);
        key
    }

    /// Reads a field instruction (`ADDIN ZOTERO_ITEM CSL_CITATION {…}`,
    /// `CITATION Smi20 \p 12 \l 1033`, …).
    pub fn field(&mut self, instr: &str) -> Found {
        let t = instr.trim();
        let upper = t.to_uppercase();
        let mut words = upper.split_whitespace();
        let first = words.next().unwrap_or("");
        let second = words.next().unwrap_or("");
        match first {
            "CITATION" => return self.word_citation(t),
            "BIBLIOGRAPHY" => return Found::Bibliography,
            "ADDIN" => {}
            _ => return Found::Other,
        }
        if upper.contains("CSL_BIBLIOGRAPHY")
            || second == "ZOTERO_BIBL"
            || second == "EN.REFLIST"
            || second.starts_with("MENDELEY") && upper.contains("BIBLIOGRAPHY")
        {
            return Found::Bibliography;
        }
        if second == "ZOTERO_ITEM" || upper.contains("CSL_CITATION") {
            return match t.find('{').and_then(|i| first_json(&t[i..])) {
                Some(v) => self.csl_citation(&v),
                None => Found::Unreadable,
            };
        }
        if second == "EN.CITE" {
            return match t.find('<').and_then(|i| parse_xml(&t.as_bytes()[i..]).ok()) {
                Some(x) => self.endnote(&x),
                None => Found::Unreadable,
            };
        }
        Found::Other
    }

    /// A Mendeley Cite content control: its tag holds the citation.
    pub fn content_control(&mut self, tag: &str) -> Found {
        if let Some(data) = tag.strip_prefix("MENDELEY_CITATION_v3_") {
            return match base64(data)
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(|s| first_json(&s))
            {
                Some(v) => self.csl_citation(&v),
                None => Found::Unreadable,
            };
        }
        if tag.starts_with("MENDELEY_BIBLIOGRAPHY") {
            return Found::Bibliography;
        }
        Found::Other
    }

    /// Zotero and Mendeley: `{"citationItems": [{"itemData": {…}, "locator": "12", …}]}`.
    fn csl_citation(&mut self, v: &Value) -> Found {
        let Some(items) = v["citationItems"].as_array().filter(|a| !a.is_empty()) else {
            return Found::Unreadable;
        };
        let mut keys = vec![];
        let mut locators = vec![];
        let mut all_suppressed = true;
        for item in items {
            let data = &item["itemData"];
            if !data.is_object() {
                continue;
            }
            let mut ids = vec![];
            for u in item["uris"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(item["uri"].as_array().into_iter().flatten())
                .filter_map(Value::as_str)
            {
                ids.push(format!("uri:{u}"));
            }
            if let Some(id) = data["id"].as_str().filter(|s| s.len() > 8) {
                ids.push(format!("cslid:{id}"));
            }
            let key = self.add(from_csl(data), ids);
            if !keys.contains(&key) {
                keys.push(key);
            }
            if let Some(l) = text(&item["locator"]).filter(|l| !l.is_empty()) {
                locators.push(locator(item["label"].as_str().unwrap_or("page"), &l));
            }
            all_suppressed &= item["suppress-author"].as_bool().unwrap_or(false);
        }
        if keys.is_empty() {
            return Found::Unreadable;
        }
        Found::Citation(Cite {
            keys,
            supplement: locators.join("; "),
            form: all_suppressed.then_some("year"),
        })
    }

    /// EndNote: `<EndNote><Cite><Pages>12</Pages><record>…</record></Cite>…</EndNote>`.
    fn endnote(&mut self, x: &El) -> Found {
        let mut cites = vec![];
        x.find_all("Cite", &mut cites);
        let mut keys = vec![];
        let mut pages = vec![];
        for c in cites {
            let rec_id = c
                .find("RecNum")
                .map(|r| r.text().trim().to_string())
                .filter(|s| !s.is_empty());
            let id = rec_id.map(|r| format!("endnote:{r}"));
            let key = match (c.find("record"), &id) {
                (Some(rec), _) => self.add(from_endnote(rec), id.into_iter().collect()),
                (None, Some(id)) => match self.ids.get(id) {
                    Some(k) => k.clone(),
                    None => continue,
                },
                (None, None) => continue,
            };
            if !keys.contains(&key) {
                keys.push(key);
            }
            if let Some(p) = c
                .child("Pages")
                .map(|p| p.text().trim().to_string())
                .filter(|p| !p.is_empty())
            {
                pages.push(if p.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                    format!("p. {p}")
                } else {
                    p
                });
            }
        }
        if keys.is_empty() {
            return Found::Unreadable;
        }
        Found::Citation(Cite {
            keys,
            supplement: pages.join("; "),
            form: None,
        })
    }

    /// Word's own: `CITATION Smi20 \p 12 \m Doe19 \l 1033`.
    fn word_citation(&mut self, instr: &str) -> Found {
        let tokens = split_switches(instr);
        let mut keys = vec![];
        let mut page = String::new();
        let mut i = 1;
        let take = |tag: &str, keys: &mut Vec<String>| {
            if let Some(k) = self.word_tags.get(&tag.to_lowercase())
                && !keys.contains(k)
            {
                keys.push(k.clone());
            }
        };
        if let Some(tag) = tokens.get(1).filter(|t| !t.starts_with('\\')) {
            take(tag, &mut keys);
            i = 2;
        }
        while i < tokens.len() {
            let t = tokens[i].to_lowercase();
            let value = tokens.get(i + 1).cloned().unwrap_or_default();
            match t.as_str() {
                "\\m" => take(&value, &mut keys),
                "\\p" => page = value,
                "\\l" | "\\f" | "\\s" | "\\v" => {}
                _ => {
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        if keys.is_empty() {
            return Found::Unreadable;
        }
        Found::Citation(Cite {
            keys,
            supplement: if page.is_empty() {
                page
            } else {
                format!("p. {page}")
            },
            form: None,
        })
    }

    /// Zotero's document preferences name the style:
    /// `<style id="http://www.zotero.org/styles/apa" …/>`.
    pub fn zotero_prefs(&mut self, prefs: &str) {
        if let Some(i) = prefs.find("styles/") {
            let id: String = prefs[i + 7..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            self.style = style_for(&id).or(self.style.take());
        }
    }
}

/// A Scrift citation style for a Zotero/CSL style id or Word style name.
pub fn style_for(id: &str) -> Option<String> {
    let id = id.to_lowercase();
    if crate::bib::STYLES.iter().any(|(n, _)| *n == id) {
        return Some(id);
    }
    let s = if id.contains("vancouver") {
        "elsevier-vancouver"
    } else if id.starts_with("apa") {
        "apa"
    } else if id.starts_with("american-medical") || id == "ama" {
        "american-medical-association"
    } else if id.starts_with("harvard") {
        "harvard-cite-them-right"
    } else if id.starts_with("chicago") {
        "chicago-author-date"
    } else if id.starts_with("ieee") {
        "ieee"
    } else if id.starts_with("nature") {
        "nature"
    } else {
        return None;
    };
    Some(s.into())
}

/// The first JSON value in text that may have more after it.
fn first_json(s: &str) -> Option<Value> {
    serde_json::Deserializer::from_str(s)
        .into_iter::<Value>()
        .next()?
        .ok()
}

/// A string or number as text.
fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn locator(label: &str, value: &str) -> String {
    let short = match label {
        "page" => {
            if value.contains(['-', '–', ',']) {
                "pp."
            } else {
                "p."
            }
        }
        "chapter" => "chap.",
        "section" => "sec.",
        "figure" => "fig.",
        "table" => "tab.",
        "volume" => "vol.",
        "paragraph" => "para.",
        "line" => "l.",
        "note" => "n.",
        _ => "",
    };
    if short.is_empty() {
        format!("{label} {value}")
    } else {
        format!("{short} {value}")
    }
}

/// A CSL-JSON item (as Zotero and Mendeley store it) as a reference.
pub fn from_csl(d: &Value) -> Reference {
    let s = |k: &str| text(&d[k]).unwrap_or_default();
    let names = |k: &str| -> Vec<String> {
        d[k].as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| {
                let family = text(&p["family"]).unwrap_or_default();
                let given = text(&p["given"]).unwrap_or_default();
                let literal = text(&p["literal"]).unwrap_or_default();
                if !family.is_empty() {
                    let family = match text(&p["non-dropping-particle"]) {
                        Some(part) if !part.is_empty() => format!("{part} {family}"),
                        _ => family,
                    };
                    Some(if given.is_empty() {
                        family
                    } else {
                        format!("{family}, {given}")
                    })
                } else if !literal.is_empty() {
                    Some(literal)
                } else {
                    None
                }
            })
            .collect()
    };
    let issued = &d["issued"];
    let year = issued["date-parts"][0][0]
        .as_i64()
        .map(|y| y.to_string())
        .or_else(|| issued["date-parts"][0][0].as_str().map(str::to_string))
        .or_else(|| text(&issued["raw"]))
        .or_else(|| text(&issued["literal"]))
        .unwrap_or_default();
    let year: String = year
        .split(|c: char| !c.is_ascii_digit())
        .find(|p| p.len() == 4)
        .unwrap_or("")
        .to_string();
    let kind = match d["type"].as_str().unwrap_or("") {
        "article-journal" | "article" | "article-magazine" | "article-newspaper" | "review" => {
            "article"
        }
        "book" => "book",
        "chapter" | "entry-encyclopedia" | "entry-dictionary" | "paper-conference" => "chapter",
        "report" => "report",
        "thesis" => "thesis",
        "webpage" | "post" | "post-weblog" => "web",
        _ => "misc",
    };
    Reference {
        key: String::new(),
        kind: kind.into(),
        title: s("title"),
        authors: names("author"),
        editors: names("editor"),
        year,
        container: s("container-title"),
        volume: s("volume"),
        issue: s("issue"),
        pages: s("page").replace('–', "-"),
        publisher: s("publisher"),
        place: s("publisher-place"),
        edition: refs::clean_edition(&s("edition")),
        doi: refs::clean_doi(&s("DOI")),
        pmid: s("PMID"),
        isbn: s("ISBN")
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_string(),
        url: s("URL"),
        note: String::new(),
    }
}

/// An EndNote `<record>` as a reference.
fn from_endnote(rec: &El) -> Reference {
    let t = |path: &[&str]| -> String {
        let mut cur = Some(rec);
        for p in path {
            cur = cur.and_then(|c| c.find(p));
        }
        cur.map(|c| c.text().trim().to_string()).unwrap_or_default()
    };
    let list = |parent: &str, item: &str| -> Vec<String> {
        let mut out = vec![];
        if let Some(p) = rec.find(parent) {
            let mut v = vec![];
            p.find_all(item, &mut v);
            out = v
                .iter()
                .map(|a| a.text().trim().to_string())
                .filter(|a| !a.is_empty())
                .collect();
        }
        out
    };
    let kind = match rec
        .find("ref-type")
        .and_then(|r| r.attr("name"))
        .unwrap_or("")
    {
        "Journal Article" | "Magazine Article" | "Newspaper Article" | "Electronic Article" => {
            "article"
        }
        "Book" | "Edited Book" | "Electronic Book" => "book",
        "Book Section" | "Conference Paper" | "Conference Proceedings" => "chapter",
        "Report" | "Government Document" => "report",
        "Thesis" => "thesis",
        "Web Page" | "Blog" => "web",
        _ => "misc",
    };
    let container = match t(&["titles", "secondary-title"]) {
        s if !s.is_empty() => s,
        _ => t(&["periodical", "full-title"]),
    };
    let editors = if kind == "chapter" {
        list("secondary-authors", "author")
    } else {
        vec![]
    };
    let isbn = t(&["isbn"]);
    let accession = t(&["accession-num"]);
    let year: String = t(&["dates", "year"])
        .chars()
        .filter(char::is_ascii_digit)
        .take(4)
        .collect();
    Reference {
        key: String::new(),
        kind: kind.into(),
        title: t(&["titles", "title"]),
        authors: list("authors", "author"),
        editors,
        year,
        container,
        volume: t(&["volume"]),
        issue: t(&["number"]),
        pages: t(&["pages"]).replace('–', "-"),
        publisher: t(&["publisher"]),
        place: t(&["pub-location"]),
        edition: refs::clean_edition(&t(&["edition"])),
        doi: refs::clean_doi(&t(&["electronic-resource-num"])),
        pmid: if !accession.is_empty() && accession.chars().all(|c| c.is_ascii_digit()) {
            accession
        } else {
            String::new()
        },
        isbn: if refs::clean_isbn(&isbn).is_some() {
            isbn.split_whitespace().next().unwrap_or("").to_string()
        } else {
            String::new()
        },
        url: t(&["urls", "related-urls", "url"]),
        note: String::new(),
    }
}

/// The name without its namespace prefix: `b:Source` → `Source`.
fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

fn child<'a>(e: &'a El, name: &str) -> Option<&'a El> {
    e.els().find(|x| local(&x.name) == name)
}

fn find_local<'a>(e: &'a El, name: &str, out: &mut Vec<&'a El>) {
    for x in e.els() {
        if local(&x.name) == name {
            out.push(x);
        } else {
            find_local(x, name, out);
        }
    }
}

/// Word's source list (`customXml/item1.xml`, or a `Sources.xml` file from
/// Word's Manage Sources): each source with its tag. Also the style the
/// list was made in, if it is one Scrift has.
pub fn word_sources(xml: &[u8]) -> (Vec<(String, Reference)>, Option<String>) {
    let Ok(root) = parse_xml(xml) else {
        return (vec![], None);
    };
    let mut lists = vec![];
    find_local(&root, "Sources", &mut lists);
    let mut out = vec![];
    let mut style = None;
    for list in lists {
        if let Some(name) = list
            .attrs
            .iter()
            .find(|(k, _)| k == "StyleName")
            .map(|(_, v)| v)
        {
            style = style_for(name.split_whitespace().next().unwrap_or(""));
        }
        for s in list.els().filter(|x| local(&x.name) == "Source") {
            let f = |name: &str| {
                child(s, name)
                    .map(|x| x.text().trim().to_string())
                    .unwrap_or_default()
            };
            let people = |role: &str| -> Vec<String> {
                let Some(r) = child(s, "Author").and_then(|a| child(a, role)) else {
                    return vec![];
                };
                let mut persons = vec![];
                find_local(r, "Person", &mut persons);
                let mut v: Vec<String> = persons
                    .iter()
                    .map(|p| {
                        let last = child(p, "Last").map(|x| x.text()).unwrap_or_default();
                        let first = [child(p, "First"), child(p, "Middle")]
                            .iter()
                            .flatten()
                            .map(|x| x.text().trim().to_string())
                            .filter(|x| !x.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ");
                        let last = last.trim();
                        if first.is_empty() {
                            last.to_string()
                        } else {
                            format!("{last}, {first}")
                        }
                    })
                    .filter(|n| !n.is_empty())
                    .collect();
                if v.is_empty()
                    && let Some(c) = child(r, "Corporate")
                {
                    v.push(c.text().trim().to_string());
                }
                v
            };
            let kind = match f("SourceType").as_str() {
                "JournalArticle" | "ArticleInAPeriodical" => "article",
                "Book" => "book",
                "BookSection" | "ConferenceProceedings" => "chapter",
                "Report" => "report",
                "DocumentFromInternetSite" | "InternetSite" => "web",
                _ => "misc",
            };
            let container = [
                "JournalName",
                "PeriodicalTitle",
                "BookTitle",
                "ConferenceName",
                "InternetSiteTitle",
            ]
            .iter()
            .map(|n| f(n))
            .find(|v| !v.is_empty())
            .unwrap_or_default();
            let number = f("StandardNumber");
            let r = Reference {
                key: String::new(),
                kind: kind.into(),
                title: f("Title"),
                authors: people("Author"),
                editors: people("Editor"),
                year: f("Year")
                    .chars()
                    .filter(char::is_ascii_digit)
                    .take(4)
                    .collect(),
                container,
                volume: f("Volume"),
                issue: f("Issue"),
                pages: f("Pages").replace('–', "-"),
                publisher: f("Publisher"),
                place: f("City"),
                edition: refs::clean_edition(&f("Edition")),
                doi: refs::clean_doi(&f("DOI")),
                pmid: String::new(),
                isbn: if refs::clean_isbn(&number).is_some() {
                    number
                } else {
                    String::new()
                },
                url: f("URL"),
                note: String::new(),
            };
            let tag = f("Tag");
            if !r.title.is_empty() || !r.authors.is_empty() {
                out.push((tag, r));
            }
        }
    }
    (out, style)
}

/// Splits a field instruction into words, keeping "quoted values" whole.
fn split_switches(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                if !quoted {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Decodes base64 (standard or URL-safe; whitespace ignored).
pub fn base64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zotero_citations_become_references_once() {
        let mut lib = Library::default();
        let instr = r#"ADDIN ZOTERO_ITEM CSL_CITATION {"citationID":"a1","properties":{},"citationItems":[{"id":5,"uris":["http://zotero.org/users/1/items/AB"],"itemData":{"id":5,"type":"article-journal","title":"Smoking and lung cancer","container-title":"BMJ","volume":2,"page":"739-748","DOI":"10.1136/bmj.2.4682.739","author":[{"family":"Doll","given":"Richard"},{"family":"Hill","given":"A. Bradford"}],"issued":{"date-parts":[["1950",9,30]]}},"locator":"740","label":"page"}],"schema":"x"} "#;
        let Found::Citation(c) = lib.field(instr) else {
            panic!("not a citation")
        };
        assert_eq!(c.keys, vec!["doll1950smoking"]);
        assert_eq!(c.supplement, "p. 740");
        let r = &lib.refs[0];
        assert_eq!(r.authors, vec!["Doll, Richard", "Hill, A. Bradford"]);
        assert_eq!((r.year.as_str(), r.volume.as_str()), ("1950", "2"));
        assert_eq!(r.doi, "10.1136/bmj.2.4682.739");
        // The same item again, cited by Mendeley without the URI: same key.
        let again = r#"ADDIN CSL_CITATION {"citationItems":[{"itemData":{"type":"article-journal","title":"Smoking and lung cancer","DOI":"10.1136/BMJ.2.4682.739"}}]}"#;
        let Found::Citation(c) = lib.field(again) else {
            panic!()
        };
        assert_eq!(c.keys, vec!["doll1950smoking"]);
        assert_eq!(lib.refs.len(), 1);
        assert!(matches!(
            lib.field("ADDIN ZOTERO_BIBL {\"uncited\":[]} CSL_BIBLIOGRAPHY"),
            Found::Bibliography
        ));
        assert!(matches!(
            lib.field("ADDIN ZOTERO_ITEM CSL_CITATION {broken"),
            Found::Unreadable
        ));
        assert!(matches!(lib.field("PAGE"), Found::Other));
    }

    #[test]
    fn endnote_and_mendeley_cite() {
        let mut lib = Library::default();
        let xml = r#"ADDIN EN.CITE <EndNote><Cite><Author>Rothman</Author><Year>2008</Year><RecNum>12</RecNum><Pages>45</Pages><record><rec-number>12</rec-number><foreign-keys><key app="EN" db-id="xyz">12</key></foreign-keys><ref-type name="Book">6</ref-type><contributors><authors><author><style face="normal">Rothman, K. J.</style></author><author>Greenland, S.</author></authors></contributors><titles><title>Modern epidemiology</title></titles><dates><year>2008</year></dates><pub-location>Philadelphia</pub-location><publisher>Lippincott</publisher><edition>3rd</edition></record></Cite></EndNote>"#;
        let Found::Citation(c) = lib.field(xml) else {
            panic!()
        };
        assert_eq!(c.supplement, "p. 45");
        let r = &lib.refs[0];
        assert_eq!(
            (r.kind.as_str(), r.title.as_str()),
            ("book", "Modern epidemiology")
        );
        assert_eq!(r.authors, vec!["Rothman, K. J.", "Greenland, S."]);
        assert_eq!(r.edition, "3");
        // Cited again by record number only.
        let Found::Citation(c2) =
            lib.field(r#"ADDIN EN.CITE <EndNote><Cite><RecNum>12</RecNum></Cite></EndNote>"#)
        else {
            panic!()
        };
        assert_eq!(c2.keys, c.keys);

        let json = r#"{"citationItems":[{"itemData":{"type":"book","title":"Causal inference","author":[{"family":"Hernán","given":"Miguel"}],"issued":{"date-parts":[[2020]]}}}]}"#;
        let tag = format!("MENDELEY_CITATION_v3_{}", encode(json.as_bytes()));
        let Found::Citation(c3) = lib.content_control(&tag) else {
            panic!()
        };
        assert_eq!(c3.keys, vec!["hernan2020causal"]);
    }

    #[test]
    fn word_sources_and_citations() {
        let xml = r#"<?xml version="1.0"?><b:Sources SelectedStyle="\APASixthEditionOfficeOnline.xsl" StyleName="APA" xmlns:b="http://schemas.openxmlformats.org/officeDocument/2006/bibliography"><b:Source><b:Tag>Smi20</b:Tag><b:SourceType>JournalArticle</b:SourceType><b:Author><b:Author><b:NameList><b:Person><b:Last>Smith</b:Last><b:First>Anna</b:First></b:Person></b:NameList></b:Author></b:Author><b:Title>Register studies</b:Title><b:JournalName>Epidemiology</b:JournalName><b:Year>2020</b:Year><b:Pages>1-9</b:Pages></b:Source><b:Source><b:Tag>WHO21</b:Tag><b:SourceType>Report</b:SourceType><b:Author><b:Author><b:Corporate>World Health Organization</b:Corporate></b:Author></b:Author><b:Title>Global report</b:Title><b:Year>2021</b:Year></b:Source></b:Sources>"#;
        let (sources, style) = word_sources(xml.as_bytes());
        assert_eq!(style.as_deref(), Some("apa"));
        assert_eq!(sources.len(), 2);
        assert_eq!(sources[1].1.authors, vec!["World Health Organization"]);
        let mut lib = Library::new(sources);
        let Found::Citation(c) = lib.field(r#" CITATION Smi20 \p 4 \m WHO21 \l 1033 "#) else {
            panic!()
        };
        assert_eq!(c.keys.len(), 2);
        assert_eq!(c.supplement, "p. 4");
        assert_eq!(lib.refs[0].container, "Epidemiology");
    }

    #[test]
    fn styles_from_zotero_prefs() {
        let mut lib = Library::default();
        lib.zotero_prefs(r#"<data><style id="http://www.zotero.org/styles/vancouver" hasBibliography="1"/></data>"#);
        assert_eq!(lib.style.as_deref(), Some("elsevier-vancouver"));
    }

    fn encode(b: &[u8]) -> String {
        const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut s = String::new();
        for ch in b.chunks(3) {
            let n = (ch[0] as u32) << 16
                | (*ch.get(1).unwrap_or(&0) as u32) << 8
                | *ch.get(2).unwrap_or(&0) as u32;
            for i in 0..4 {
                if i <= ch.len() {
                    s.push(A[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    s.push('=');
                }
            }
        }
        s
    }
}
