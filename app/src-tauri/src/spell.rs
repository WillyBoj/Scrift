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
