//! Spell checking commands for the editor. The window sends the words of the
//! document with the document's language; the checker for that language
//! answers which are misspelled, and gives suggestions for one word.
//!
//! Spellers are made once per language and kept. They live on one thread:
//! a worker thread on Windows (COM) and Linux, the main thread on macOS
//! (NSSpellChecker).

use std::collections::HashMap;

use crate::spell_backend::{Speller, worth_checking};

/// Loaded spellers by document language; None: no dictionary on this system.
type Spellers = HashMap<String, Option<Speller>>;

fn speller<'a>(all: &'a mut Spellers, lang: &str) -> Option<&'a Speller> {
    all.entry(lang.to_string())
        .or_insert_with(|| Speller::new(lang))
        .as_ref()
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
/// ("en" or "da"). None when the system has no dictionary for it; the
/// editor then falls back to the webview's own spell checking.
#[tauri::command]
pub async fn spell_check(
    app: tauri::AppHandle,
    language: String,
    words: Vec<String>,
) -> Result<Option<Vec<String>>, String> {
    on_spell_thread(app, move |all| {
        let s = speller(all, &language)?;
        Some(
            words
                .into_iter()
                .filter(|w| worth_checking(w) && !s.check(w))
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
    word: String,
) -> Result<Vec<String>, String> {
    on_spell_thread(app, move |all| {
        speller(all, &language)
            .map(|s| s.suggest(&word))
            .unwrap_or_default()
    })
    .await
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
