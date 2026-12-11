//! The document's reference library: a BibTeX/BibLaTeX file (normally kept
//! up to date by Zotero's Better BibTeX "Keep updated" export) that is
//! copied into the document folder as `references.bib`, so Typst can read it
//! and the document still works on a computer without Zotero.

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use scrift_core::bib::{self, BibEntry};
use scrift_core::convert::Bibliography;
use scrift_core::refs::{self, Reference};
use serde::Serialize;

pub const BIB_FILE: &str = "references.bib";
/// References added or edited in Scrift.
pub const OWN_FILE: &str = "references.json";
/// What Typst reads: own references merged with the linked export.
/// Made again whenever either changes; never edited by hand.
pub const LIBRARY_FILE: &str = "library.bib";
/// A custom journal style chosen by the user is copied here.
pub const CSL_FILE: &str = "citation-style.csl";

/// Parsed references, cached until `references.bib` changes.
#[derive(Default)]
pub struct BibCache {
    stamp: u64,
    pub entries: Vec<BibEntry>,
    pub error: Option<String>,
}

fn stamp(path: &Path) -> Option<u64> {
    let t = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    t.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as u64)
}

/// Copies a newer version of the linked original (e.g. Zotero's export)
/// into the document. Returns its modification time if it copied.
pub fn refresh_from_source(folder: &Path, source: Option<&str>, known: Option<u64>) -> Option<u64> {
    let source = Path::new(source?);
    let now = stamp(source)?;
    if Some(now) == known && folder.join(BIB_FILE).exists() {
        return None;
    }
    fs::copy(source, folder.join(BIB_FILE)).ok()?;
    Some(now)
}

/// The references added or edited in Scrift.
pub fn load_own(folder: &Path) -> Vec<Reference> {
    fs::read_to_string(folder.join(OWN_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_own(folder: &Path, refs: &[Reference]) -> Result<(), String> {
    let json = serde_json::to_string_pretty(refs).map_err(|e| e.to_string())?;
    fs::write(folder.join(OWN_FILE), json)
        .map_err(|e| format!("Could not save the references: {e}"))?;
    build_library(folder);
    Ok(())
}

/// The linked (Zotero) references, as copied into the document.
pub fn load_linked(folder: &Path) -> Vec<Reference> {
    fs::read_to_string(folder.join(BIB_FILE))
        .ok()
        .and_then(|t| refs::from_bibtex(&t).ok())
        .unwrap_or_default()
}

/// Writes `library.bib` from the two sources (only when it changes, so
/// the cache below stays valid).
pub fn build_library(folder: &Path) {
    let own = load_own(folder);
    let linked = fs::read_to_string(folder.join(BIB_FILE)).ok();
    let path = folder.join(LIBRARY_FILE);
    if own.is_empty() && linked.is_none() {
        let _ = fs::remove_file(&path);
        return;
    }
    let text = refs::merge(&own, linked.as_deref());
    if fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
        let _ = fs::write(&path, text);
    }
}

/// Re-reads `library.bib` if it changed since last time.
pub fn load(folder: &Path, cache: &mut BibCache) {
    build_library(folder);
    let path = folder.join(LIBRARY_FILE);
    let Some(now) = stamp(&path) else {
        *cache = BibCache::default();
        return;
    };
    if now == cache.stamp {
        return;
    }
    cache.stamp = now;
    match fs::read_to_string(&path)
        .map_err(|e| e.to_string())
        .and_then(|t| bib::parse(&t))
    {
        Ok(entries) => {
            cache.entries = entries;
            cache.error = None;
        }
        Err(e) => cache.error = Some(e),
    }
}

/// What the converter needs, if a usable reference file is present.
pub fn for_converter(folder: &Path, cache: &BibCache, style: &str) -> Option<Bibliography> {
    if cache.error.is_some() || !folder.join(LIBRARY_FILE).exists() {
        return None;
    }
    // A custom style file that has gone missing falls back to the default.
    let style = if style.ends_with(".csl") && !folder.join(style).exists() {
        bib::DEFAULT_STYLE
    } else {
        style
    };
    Some(Bibliography {
        file: LIBRARY_FILE.into(),
        style: style.into(),
        keys: cache
            .entries
            .iter()
            .map(|e| e.key.clone())
            .collect::<HashSet<_>>(),
    })
}

#[derive(Serialize)]
pub struct StyleOption {
    pub name: String,
    pub label: String,
}

/// Shown in the References tab.
#[derive(Serialize)]
pub struct LibraryInfo {
    /// The linked original (e.g. the Zotero export), if any.
    pub source: Option<String>,
    /// True if `references.bib` exists in the document.
    pub present: bool,
    /// `linked`, `missing` (original not on this computer) or `none`.
    pub source_status: String,
    pub count: usize,
    pub error: Option<String>,
    pub style: String,
    pub styles: Vec<StyleOption>,
}

pub fn info(folder: &Path, cache: &BibCache, source: Option<&str>, style: &str) -> LibraryInfo {
    let mut styles: Vec<StyleOption> = bib::STYLES
        .iter()
        .map(|(name, label)| StyleOption {
            name: (*name).into(),
            label: (*label).into(),
        })
        .collect();
    if folder.join(CSL_FILE).exists() {
        styles.push(StyleOption {
            name: CSL_FILE.into(),
            label: "Custom journal style (.csl)".into(),
        });
    }
    LibraryInfo {
        source: source.map(String::from),
        present: folder.join(LIBRARY_FILE).exists(),
        source_status: match source {
            None => "none".into(),
            Some(s) if Path::new(s).exists() => "linked".into(),
            Some(_) => "missing".into(),
        },
        count: cache.entries.len(),
        error: cache.error.clone(),
        style: style.into(),
        styles,
    }
}

/// Checks a .bib file before linking it, so a wrong file is refused with a
/// clear message instead of breaking the document.
pub fn validate(path: &Path) -> Result<usize, String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let entries = bib::parse(&text)?;
    Ok(entries.len())
}

/// Copies a journal's .csl style file into the document.
pub fn import_style(folder: &Path, path: &Path) -> Result<(), String> {
    let text =
        fs::read_to_string(path).map_err(|e| format!("Could not read the style file: {e}"))?;
    if !text.contains("<style") || !text.contains("http://purl.org/net/xbiblio/csl") {
        return Err("This is not a CSL citation style file".into());
    }
    fs::write(folder.join(CSL_FILE), text).map_err(|e| format!("Could not copy the style: {e}"))
}

/// One reference in the manager: where it comes from and its fields.
#[derive(Serialize)]
pub struct LibEntry {
    /// `zotero` (from the linked export; edit it in Zotero) or `own`.
    pub source: &'static str,
    pub reference: Reference,
}

/// Every reference: own ones first, then linked ones not overridden.
pub fn entries(folder: &Path) -> Vec<LibEntry> {
    let own = load_own(folder);
    let keys: HashSet<String> = own.iter().map(|r| r.key.clone()).collect();
    let mut out: Vec<LibEntry> = own
        .into_iter()
        .map(|r| LibEntry {
            source: "own",
            reference: r,
        })
        .collect();
    out.extend(
        load_linked(folder)
            .into_iter()
            .filter(|r| !keys.contains(&r.key))
            .map(|r| LibEntry {
                source: "zotero",
                reference: r,
            }),
    );
    out
}

fn all_keys(folder: &Path) -> HashSet<String> {
    entries(folder)
        .into_iter()
        .map(|e| e.reference.key)
        .collect()
}

/// Saves a reference (new or edited). `original` is its key before
/// editing. Returns it as saved (with a key made up if it had none).
pub fn save_reference(
    folder: &Path,
    mut r: Reference,
    original: Option<&str>,
) -> Result<Reference, String> {
    if r.title.trim().is_empty() {
        return Err("A reference needs at least a title".into());
    }
    r.key = refs::clean_key(&r.key);
    let mut own = load_own(folder);
    let mut taken = all_keys(folder);
    if let Some(o) = original {
        taken.remove(o);
    }
    if r.key.is_empty() {
        r.key = refs::make_key(&r, &taken);
    } else if taken.contains(&r.key) && Some(r.key.as_str()) != original {
        return Err(format!(
            "The key {} is already used by another reference",
            r.key
        ));
    }
    match own
        .iter()
        .position(|x| Some(x.key.as_str()) == original || x.key == r.key)
    {
        Some(i) => own[i] = r.clone(),
        None => own.push(r.clone()),
    }
    save_own(folder, &own)?;
    Ok(r)
}

pub fn delete_references(folder: &Path, keys: &[String]) -> Result<usize, String> {
    let mut own = load_own(folder);
    let before = own.len();
    own.retain(|r| !keys.contains(&r.key));
    let removed = before - own.len();
    save_own(folder, &own)?;
    Ok(removed)
}

/// Makes an editable copy of a linked (Zotero) reference. Zotero changes
/// to it no longer come in.
pub fn detach(folder: &Path, key: &str) -> Result<Reference, String> {
    let r = load_linked(folder)
        .into_iter()
        .find(|r| r.key == key)
        .ok_or("That reference is not in the linked library")?;
    let mut own = load_own(folder);
    if !own.iter().any(|x| x.key == key) {
        own.push(r.clone());
        save_own(folder, &own)?;
    }
    Ok(r)
}

/// Looks up a DOI (doi.org), PubMed ID (NCBI) or ISBN (Open Library, then
/// Google Books) online.
pub fn lookup(input: &str) -> Result<Reference, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(15)))
        // Open Library asks clients to name themselves and a contact, and
        // gives named clients a higher rate limit than anonymous ones.
        .user_agent(concat!(
            "Scrift/",
            env!("CARGO_PKG_VERSION"),
            " (reference lookup; https://github.com/WillyBoj/Scrift)"
        ))
        .build()
        .into();
    match refs::identify(input) {
        Some(refs::Identifier::Doi(doi)) => {
            let url = format!("https://doi.org/{}", doi);
            let text = agent
                .get(&url)
                .header("Accept", "application/x-bibtex; charset=utf-8")
                .call()
                .map_err(|e| lookup_error(&e, "DOI"))?
                .body_mut()
                .read_to_string()
                .map_err(|e| e.to_string())?;
            let mut r = refs::from_bibtex(&text)?
                .into_iter()
                .next()
                .ok_or("The DOI service gave no reference")?;
            r.key = String::new();
            if r.doi.is_empty() {
                r.doi = doi;
            }
            r.url.clear(); // the DOI already points there
            Ok(r)
        }
        Some(refs::Identifier::Pmid(pmid)) => {
            let url = format!(
                "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esummary.fcgi?db=pubmed&retmode=json&id={pmid}"
            );
            let text = agent
                .get(&url)
                .call()
                .map_err(|e| lookup_error(&e, "PubMed ID"))?
                .body_mut()
                .read_to_string()
                .map_err(|e| e.to_string())?;
            let json: serde_json::Value = serde_json::from_str(&text)
                .map_err(|_| "PubMed gave an unexpected answer".to_string())?;
            refs::from_pubmed(&json, &pmid)
                .ok_or_else(|| format!("PubMed has no article with ID {pmid}"))
        }
        Some(refs::Identifier::Isbn(isbn)) => lookup_isbn(&agent, &isbn),
        None => Err(
            "That does not look like a DOI (10.xxxx/…), a PubMed ID (a number) or an ISBN (10 or 13 digits)"
                .into(),
        ),
    }
}

/// A book by its ISBN: Open Library first (free, no key), then Google Books.
/// Google Books without an API key is often over its shared daily quota
/// (error 429), so its failure never hides what Open Library said.
fn lookup_isbn(agent: &ureq::Agent, isbn: &str) -> Result<Reference, String> {
    let get_json = |url: &str| -> Result<serde_json::Value, ureq::Error> {
        let text = call_with_retry(|| agent.get(url).call())?
            .body_mut()
            .read_to_string()?;
        Ok(serde_json::from_str(&text).unwrap_or(serde_json::Value::Null))
    };
    // Ask for both forms of the ISBN in one request: a book is often filed
    // under only its ten- or only its thirteen-digit number.
    let other = refs::isbn_other_form(isbn);
    let bibkeys = match &other {
        Some(o) => format!("ISBN:{isbn},ISBN:{o}"),
        None => format!("ISBN:{isbn}"),
    };
    let open_library = get_json(&format!(
        "https://openlibrary.org/api/books?bibkeys={bibkeys}&format=json&jscmd=data"
    ));
    if let Ok(json) = &open_library {
        let found = std::iter::once(isbn.to_string())
            .chain(other.clone())
            .find(|k| json.get(format!("ISBN:{k}")).is_some());
        if let Some(key) = found {
            // The edition ("3rd ed.") is only in the edition record.
            let edition = get_json(&format!("https://openlibrary.org/isbn/{key}.json")).ok();
            if let Some(mut r) = refs::from_open_library(json, &key, edition.as_ref()) {
                r.isbn = isbn.into();
                return Ok(r);
            }
        }
    }
    match get_json(&format!(
        "https://www.googleapis.com/books/v1/volumes?q=isbn:{isbn}"
    )) {
        Ok(json) => refs::from_google_books(&json, isbn).ok_or_else(|| {
            format!("No book with ISBN {isbn} was found in Open Library or Google Books")
        }),
        Err(google) => Err(match &open_library {
            // Open Library answered but does not have the book; Google
            // Books could not be asked.
            Ok(_) => format!(
                "Open Library has no book with ISBN {isbn}, and Google Books {}. \
                 Try again later, or enter the book by hand.",
                match google {
                    ureq::Error::StatusCode(429) => "is over its daily limit".to_string(),
                    ureq::Error::StatusCode(code) => format!("answered with error {code}"),
                    _ => "could not be reached".to_string(),
                }
            ),
            Err(e) => lookup_error(e, "ISBN"),
        }),
    }
}

/// Runs a request, and once more after a short wait if the service says it
/// is busy (429 or 503).
fn call_with_retry(
    call: impl Fn() -> Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    match call() {
        Err(ureq::Error::StatusCode(429 | 503)) => {
            std::thread::sleep(std::time::Duration::from_secs(2));
            call()
        }
        other => other,
    }
}

fn lookup_error(e: &ureq::Error, what: &str) -> String {
    match e {
        ureq::Error::StatusCode(404) => format!("No reference was found for that {what}"),
        ureq::Error::StatusCode(429) => {
            "The lookup service is getting too many requests; try again in a minute".into()
        }
        ureq::Error::StatusCode(code) => {
            format!("The lookup service answered with error {code}; try again later")
        }
        _ => "Could not reach the lookup service. Check the internet connection.".into(),
    }
}

#[derive(Serialize)]
pub struct ImportSummary {
    pub added: usize,
    pub skipped: usize,
}

/// Adds the references in a .bib or .ris file, skipping ones already in
/// the library (same DOI, or same title and year).
pub fn import_file(folder: &Path, path: &Path) -> Result<ImportSummary, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Could not read the file: {e}"))?;
    let lower = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let found = if lower == "ris" || text.trim_start().starts_with("TY  -") {
        refs::from_ris(&text)
    } else if lower == "xml" || text.contains("<b:Sources") {
        // Word's source list (Manage Sources → Browse, Sources.xml).
        scrift_core::docx_import::word_sources(text.as_bytes())
            .0
            .into_iter()
            .map(|(_, r)| r)
            .collect()
    } else {
        refs::from_bibtex(&text)?
    };
    if found.is_empty() {
        return Err("No references were found in that file".into());
    }
    let existing = entries(folder);
    let mut seen: HashSet<String> = existing
        .iter()
        .flat_map(|e| {
            let r = &e.reference;
            let mut v = vec![format!("t:{}:{}", r.title_key(), r.year)];
            if !r.doi.is_empty() {
                v.push(format!("d:{}", r.doi.to_lowercase()));
            }
            v
        })
        .collect();
    let mut taken = all_keys(folder);
    let mut own = load_own(folder);
    let (mut added, mut skipped) = (0, 0);
    for mut r in found {
        let ids = [
            format!("d:{}", r.doi.to_lowercase()),
            format!("t:{}:{}", r.title_key(), r.year),
        ];
        if (!r.doi.is_empty() && seen.contains(&ids[0]))
            || seen.contains(&ids[1])
            || r.title.trim().is_empty()
        {
            skipped += 1;
            continue;
        }
        r.key = refs::clean_key(&r.key);
        if r.key.is_empty() || taken.contains(&r.key) {
            r.key = refs::make_key(&r, &taken);
        }
        taken.insert(r.key.clone());
        seen.extend(ids);
        own.push(r);
        added += 1;
    }
    save_own(folder, &own)?;
    Ok(ImportSummary { added, skipped })
}

/// Writes every reference in the library, the user's own and the linked
/// ones, to a .bib, .ris or Word sources .xml file. Returns how many.
pub fn export_file(folder: &Path, path: &Path) -> Result<usize, String> {
    let list: Vec<Reference> = entries(folder).into_iter().map(|e| e.reference).collect();
    if list.is_empty() {
        return Err("The library has no references to export".into());
    }
    let format = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("bib")
        .to_lowercase();
    let text = refs::export(&list, &format)?;
    fs::write(path, text).map_err(|e| format!("Could not save the file: {e}"))?;
    Ok(list.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_and_linked_references_live_side_by_side() {
        let dir = std::env::temp_dir().join(format!("td-refs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(BIB_FILE), "@article{z1, title={Zotero one}, author={Doe, Jane}, year={2010}, journal={J}, doi={10.1/z1}}\n").unwrap();
        let ris = dir.join("x.ris");
        fs::write(&ris, "TY  - JOUR\nAU  - Roe, R\nTI  - Mine\nPY  - 2021\nER  - \nTY  - JOUR\nTI  - Zotero one\nPY  - 2010\nDO  - 10.1/z1\nER  - \n").unwrap();

        let s = import_file(&dir, &ris).unwrap();
        assert_eq!(
            (s.added, s.skipped),
            (1, 1),
            "the Zotero duplicate is skipped"
        );
        let all = entries(&dir);
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .any(|e| e.source == "zotero" && e.reference.key == "z1")
        );

        // Editing a Zotero reference needs detaching; the copy then wins.
        let mut z = detach(&dir, "z1").unwrap();
        z.title = "Zotero one, corrected".into();
        save_reference(&dir, z, Some("z1")).unwrap();
        let lib = fs::read_to_string(dir.join(LIBRARY_FILE)).unwrap();
        assert!(lib.contains("corrected"));
        assert_eq!(
            refs::from_bibtex(&lib).unwrap().len(),
            2,
            "no duplicate key in the merged file"
        );

        // Keys must be unique.
        let mut clash = refs::Reference {
            key: "z1".into(),
            title: "Other".into(),
            ..Default::default()
        };
        assert!(save_reference(&dir, clash.clone(), None).is_err());
        clash.key.clear();
        assert_ne!(save_reference(&dir, clash, None).unwrap().key, "z1");

        let mine: Vec<String> = load_own(&dir)
            .iter()
            .filter(|r| r.title == "Mine")
            .map(|r| r.key.clone())
            .collect();
        assert_eq!(delete_references(&dir, &mine).unwrap(), 1);

        // Export all (the edited Zotero one and "Other"), and read back.
        let out = dir.join("out.ris");
        assert_eq!(export_file(&dir, &out).unwrap(), 2);
        assert_eq!(refs::from_ris(&fs::read_to_string(&out).unwrap()).len(), 2);
        let xml = dir.join("Sources.xml");
        export_file(&dir, &xml).unwrap();
        let fresh = dir.join("fresh");
        fs::create_dir_all(&fresh).unwrap();
        assert_eq!(import_file(&fresh, &xml).unwrap().added, 2);
        fs::remove_dir_all(&dir).unwrap();
    }
}
