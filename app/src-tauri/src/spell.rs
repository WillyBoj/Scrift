//! Spell checking commands for the editor. The window sends the words of the
//! document with the document's language; the checker for that language
//! answers which are misspelled, and gives suggestions for one word.
//!
//! For English the document also says British, American or either. What the
//! system's dictionaries lack (the other side's spelling, medical and
//! statistical words) comes from `scrift_core::proofing`.
//!
//! Spellers are made once per language and kept. They live on one thread:
//! a worker thread on Windows (COM) and Linux, the main thread on macOS
//! (NSSpellChecker).

use std::collections::HashMap;

use scrift_core::proofing::english::{English, counterpart, wrong_side};
use scrift_core::proofing::terms;
use serde::Serialize;

use crate::spell_backend::{Speller, worth_checking};

/// Loaded spellers by dictionary ("da", "en-GB", "en-US"); None: not on
/// this system.
type Spellers = HashMap<&'static str, Option<Speller>>;

/// The dictionaries to ask for a document: its own English only, when the
/// system has it, or both when either is right.
fn spellers<'a>(all: &'a mut Spellers, lang: &str, english: English) -> Vec<&'a Speller> {
    let (names, both): (&[&'static str], bool) = match (lang, english) {
        ("da", _) => (&["da"], false),
        (_, English::British) => (&["en-GB", "en-US"], false),
        (_, English::American) => (&["en-US", "en-GB"], false),
        (_, English::Any) => (&["en-US", "en-GB"], true),
    };
    let mut found = Vec::new();
    for name in names {
        let speller = all.entry(name).or_insert_with(|| Speller::new(name));
        if speller.is_some() {
            found.push(*name);
            if !both {
                break;
            }
        }
    }
    found
        .into_iter()
        .filter_map(|n| all.get(n).and_then(Option::as_ref))
        .collect()
}

/// A misspelled word.
#[derive(Serialize, Debug, PartialEq)]
pub struct Misspelled {
    word: String,
    /// The right spelling, when the word is only written the other side's
    /// way: "tumour" in a document in American English → "tumor".
    other: Option<String>,
}

/// Whether a word is misspelled in the document's language. `in_dictionary`
/// asks the system's dictionaries.
fn judge(
    lang: &str,
    english: English,
    word: &str,
    in_dictionary: impl Fn(&str) -> bool,
) -> Option<Misspelled> {
    let wrong = |other| {
        Some(Misspelled {
            word: word.to_string(),
            other,
        })
    };
    if lang != "da"
        && let Some(other) = wrong_side(word, english)
    {
        return wrong(Some(other));
    }
    let right = in_dictionary(word)
        // An American dictionary knows "tumour" as "tumor".
        || lang != "da" && counterpart(word).is_some_and(|c| in_dictionary(&c))
        || terms::known(lang, word);
    if right { None } else { wrong(None) }
}

type Job = Box<dyn FnOnce(&mut Spellers) + Send>;

#[cfg(not(target_os = "macos"))]
fn run_job(_app: &tauri::AppHandle, job: Job) -> Result<(), String> {
    use std::sync::{Mutex, OnceLock, mpsc};
    static WORKER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();
    let tx = WORKER.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("spell".into())
            .spawn(move || {
                let mut all = Spellers::new();
                for job in rx {
                    job(&mut all);
                }
            })
            .expect("spell thread");
        Mutex::new(tx)
    });
    tx.lock().unwrap().send(job).map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn run_job(app: &tauri::AppHandle, job: Job) -> Result<(), String> {
    use std::cell::RefCell;
    thread_local! {
        static ALL: RefCell<Spellers> = RefCell::new(Spellers::new());
    }
    app.run_on_main_thread(move || ALL.with(|all| job(&mut all.borrow_mut())))
        .map_err(|e| e.to_string())
}

/// Runs `f` on the spell thread and waits for its answer (off the main thread).
async fn on_spell_thread<R: Send + 'static>(
    app: tauri::AppHandle,
    f: impl FnOnce(&mut Spellers) -> R + Send + 'static,
) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        run_job(
            &app,
            Box::new(move |all| {
                let _ = tx.send(f(all));
            }),
        )?;
        rx.recv().map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The misspelled words among `words`, checked in the document's language
/// ("en" or "da") and English ("gb", "us" or "" for either). None when the system has no dictionary for it; the
/// editor then falls back to the webview's own spell checking.
#[tauri::command]
pub async fn spell_check(
    app: tauri::AppHandle,
    language: String,
    english: String,
    words: Vec<String>,
) -> Result<Option<Vec<Misspelled>>, String> {
    on_spell_thread(app, move |all| {
        let english = English::from_setting(&english);
        let dictionaries = spellers(all, &language, english);
        if dictionaries.is_empty() {
            return None;
        }
        Some(
            words
                .iter()
                .filter(|w| worth_checking(w))
                .filter_map(|w| {
                    judge(&language, english, w, |x| {
                        dictionaries.iter().any(|d| d.check(x))
                    })
                })
                .collect(),
        )
    })
    .await
}

/// Suggestions for one misspelled word, best first.
#[tauri::command]
pub async fn spell_suggest(
    app: tauri::AppHandle,
    language: String,
    english: String,
    word: String,
) -> Result<Vec<String>, String> {
    on_spell_thread(app, move |all| {
        let english = English::from_setting(&english);
        let from_dictionary = spellers(all, &language, english)
            .first()
            .map(|s| s.suggest(&word))
            .unwrap_or_default();
        suggestions(&language, english, &word, from_dictionary)
    })
    .await
}

/// The other side's spelling first; then the dictionary's best guess,
/// Scrift's own words near it, and the rest. All in the chosen English.
fn suggestions(lang: &str, english: English, word: &str, dictionary: Vec<String>) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    if lang != "da" {
        all.extend(wrong_side(word, english));
    }
    let mut dictionary = dictionary.into_iter();
    all.extend(dictionary.next());
    all.extend(terms::suggest(lang, word));
    all.extend(dictionary);
    let mut out: Vec<String> = Vec::new();
    for s in all {
        let s = match lang {
            "da" => s,
            _ => wrong_side(&s, english).unwrap_or(s),
        };
        if s != word && !out.contains(&s) {
            out.push(s);
        }
    }
    out.truncate(8);
    out
}

// ---- My dictionary ----
// Words the user added: one per line in a text file with Scrift's settings
// on this computer, for every language and document.

fn dictionary_file() -> std::path::PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("dictionary.txt")
}

fn read_words(file: &std::path::Path) -> Vec<String> {
    let mut words: Vec<String> = std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .map(|w| w.trim().to_string())
        .filter(|w| !w.is_empty())
        .collect();
    words.sort_by_key(|w| w.to_lowercase());
    words.dedup();
    words
}

#[tauri::command]
pub fn get_dictionary() -> Vec<String> {
    read_words(&dictionary_file())
}

/// Adds a word, or with `remove` takes it out. Returns the words after.
#[tauri::command]
pub fn change_dictionary(word: String, remove: bool) -> Result<Vec<String>, String> {
    change_words(&dictionary_file(), &word, remove)
}

fn change_words(file: &std::path::Path, word: &str, remove: bool) -> Result<Vec<String>, String> {
    // Read first: another window may have changed it.
    let mut words = read_words(file);
    let word = word.trim();
    words.retain(|w| w != word);
    if !remove && !word.is_empty() && word.chars().count() <= 100 && !word.contains('\n') {
        words.push(word.to_string());
        words.sort_by_key(|w| w.to_lowercase());
    }
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::write_whole(file, words.join("\n").as_bytes())?;
    Ok(words)
}

#[cfg(test)]
mod judge_tests {
    use super::*;

    /// A dictionary with only American words, as on many computers.
    fn american(w: &str) -> bool {
        ["tumor", "randomized", "center", "the", "analyze"].contains(&w)
    }

    fn wrong(english: English, word: &str) -> Option<Option<String>> {
        judge("en", english, word, american).map(|m| m.other)
    }

    #[test]
    fn british_words_are_right_with_an_american_dictionary() {
        for w in ["tumour", "tumor", "randomised", "randomized", "centre"] {
            assert_eq!(wrong(English::Any, w), None, "{w}");
        }
        assert_eq!(wrong(English::British, "tumour"), None);
        assert_eq!(wrong(English::British, "randomised"), None);
        assert_eq!(wrong(English::British, "randomized"), None);
    }

    #[test]
    fn the_other_side_is_marked_when_one_is_chosen() {
        assert_eq!(
            wrong(English::British, "tumor"),
            Some(Some("tumour".into()))
        );
        assert_eq!(
            wrong(English::American, "randomised"),
            Some(Some("randomized".into()))
        );
        assert_eq!(wrong(English::American, "tumor"), None);
    }

    #[test]
    fn terms_are_right_and_mistakes_are_not() {
        assert_eq!(wrong(English::Any, "comorbidity"), None);
        assert_eq!(wrong(English::Any, "comorbidty"), Some(None));
        assert_eq!(judge("da", English::Any, "komorbiditet", |_| false), None);
        // Danish text is not measured by the English setting.
        assert!(judge("da", English::British, "center", |w| w == "center").is_none());
    }

    #[test]
    fn suggestions_in_the_chosen_english() {
        let s = suggestions(
            "en",
            English::British,
            "tumr",
            vec!["tumor".into(), "term".into()],
        );
        assert_eq!(s, ["tumour", "term"]);
        let s = suggestions("en", English::Any, "comorbidty", vec!["morbidity".into()]);
        assert_eq!(s[..2], ["morbidity", "comorbidity"]);
        let s = suggestions("en", English::American, "tumour", vec!["tumors".into()]);
        assert_eq!(s[0], "tumor");
    }
}

#[cfg(test)]
mod dictionary_tests {
    use super::*;

    #[test]
    fn words_are_added_once_and_removed() {
        let file = std::env::temp_dir().join(format!("scrift-words-{}.txt", std::process::id()));
        change_words(&file, "metformin", false).unwrap();
        change_words(&file, " Aarhus ", false).unwrap();
        change_words(&file, "metformin", false).unwrap();
        assert_eq!(read_words(&file), ["Aarhus", "metformin"]);
        assert_eq!(change_words(&file, "metformin", true).unwrap(), ["Aarhus"]);
        let _ = std::fs::remove_file(file);
    }
}
