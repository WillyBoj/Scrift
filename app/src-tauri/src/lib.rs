//! Scrift desktop app: the bridge between the window (TypeScript) and the
//! Typst engine in `scrift-core`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use scrift_core::layout::Layout;
use scrift_core::{
    Engine, Problem, abbreviations, assets, bib, convert, cv, locate, package, starters, template,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, Window};
use tauri_plugin_opener::OpenerExt;

mod collab;
mod documents;
mod grammar;
mod r;
mod references;
mod spell;
mod spell_backend;
mod store;
mod versions;

use documents::OpenDoc;

/// The file inside a document that holds the text (editor JSON).
const DOC_FILE: &str = "document.json";
/// Documents from the M0 spike stored Typst text here; they are imported once.
const LEGACY_TEXT_FILE: &str = "main.typ";
/// Generated Typst source, written on export so the document can always be
/// opened with plain Typst too.
const BUILD_FILE: &str = "build/main.typ";
/// Per-document settings, such as where the PDF is exported.
const SETTINGS_FILE: &str = "settings.json";

#[derive(Default, Serialize, Deserialize)]
struct DocSettings {
    /// Where the last export went. Stored relative to the folder holding
    /// the .scrift file when it is inside it, so it still works on another
    /// PC via OneDrive.
    #[serde(default)]
    export_path: Option<String>,
    /// Document language: "en" or "da". Sets hyphenation, spell checking and
    /// words like "Figure"/"Figur".
    #[serde(default)]
    language: Option<String>,
    /// The linked reference file (e.g. Zotero's Better BibTeX export).
    #[serde(default)]
    bib_source: Option<String>,
    /// Its modification time when last copied in.
    #[serde(default)]
    bib_source_modified: Option<u64>,
    #[serde(default)]
    citation_style: Option<String>,
    /// Parts left out of the word count: "front", "captions", "tables".
    /// (Sections are left out at their heading, inside the document.)
    #[serde(default)]
    count_exclude: Vec<String>,
    /// British or American English, and what the user chose to ignore.
    #[serde(default, skip_serializing_if = "Proofing::is_empty")]
    proofing: Proofing,
    /// Review → Track changes is on: edits are kept as suggestions.
    #[serde(default)]
    track_changes: bool,
    /// The PDF that Export PDF last wrote to Downloads, so the next export
    /// replaces it instead of piling up copies.
    #[serde(default)]
    last_download: Option<String>,
    /// Design and Layout tab settings. Missing in older documents: Paper.
    #[serde(default)]
    layout: Option<Layout>,
    /// The name of the document's version history on this computer.
    #[serde(default)]
    history_id: Option<String>,
}

/// Spelling and grammar settings that belong to the document, so they are
/// the same next time, and on another computer.
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Proofing {
    /// "gb", "us", or "" for either.
    english: String,
    /// Ignore all: words not marked as misspelled in this document.
    words: Vec<String>,
    /// Ignore rule: grammar and style rules not used in this document.
    rules: Vec<String>,
    /// Ignore: one rule for one piece of text.
    issues: Vec<IgnoredIssue>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct IgnoredIssue {
    rule: String,
    text: String,
    /// What was wrong, shown in the list of ignored problems.
    #[serde(default)]
    message: String,
}

impl Proofing {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Only what Scrift writes itself, whatever the file says.
    fn sanitized(mut self) -> Self {
        const MOST: usize = 5000;
        if !matches!(self.english.as_str(), "gb" | "us") {
            self.english.clear();
        }
        let short = |s: &String| !s.is_empty() && s.len() <= 2000;
        self.words.retain(short);
        self.words.truncate(MOST);
        self.rules.retain(short);
        self.rules.truncate(MOST);
        self.issues.retain(|i| short(&i.rule) && short(&i.text));
        self.issues.truncate(MOST);
        self
    }
}

impl DocSettings {
    fn load(folder: &Path) -> Self {
        fs::read_to_string(folder.join(SETTINGS_FILE))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self, folder: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(folder.join(SETTINGS_FILE), json)
            .map_err(|e| format!("Could not save settings: {e}"))
    }

    /// The remembered export path, if its folder still exists.
    fn export_target(&self, folder: &Path) -> Option<PathBuf> {
        let stored = PathBuf::from(self.export_path.as_ref()?);
        let full = if stored.is_absolute() {
            stored
        } else {
            folder.join(stored)
        };
        let folder_exists = full.parent().is_some_and(|p| p.is_dir());
        folder_exists.then_some(full)
    }

    fn remember(&mut self, folder: &Path, target: &Path) {
        // Compare real paths, so "C:\Users\..." and a relative or
        // differently spelled path to the same folder still match.
        let base = folder
            .canonicalize()
            .unwrap_or_else(|_| folder.to_path_buf());
        let full = target
            .parent()
            .and_then(|p| p.canonicalize().ok())
            .zip(target.file_name())
            .map(|(dir, name)| dir.join(name))
            .unwrap_or_else(|| target.to_path_buf());
        let stored = full
            .strip_prefix(&base)
            .map(Path::to_path_buf)
            .unwrap_or(full);
        self.export_path = Some(stored.display().to_string());
    }
}

/// Open documents by window label, and files waiting for a new window.
#[derive(Default)]
struct AppState {
    docs: Mutex<HashMap<String, OpenDoc>>,
    pending: Mutex<HashMap<String, PathBuf>>,
    next_window: AtomicUsize,
    /// The first window has asked which file to open (see `open_system_file`).
    started: std::sync::atomic::AtomicBool,
}

#[derive(Serialize)]
struct DocInfo {
    /// The .scrift file.
    file: String,
    name: String,
    /// Scrift stopped without saving last time; that work was recovered.
    recovered: bool,
    /// The saved document, or `None` for a new one (the window then shows
    /// its starter content).
    doc: Option<Value>,
    language: String,
    /// Suggested full path for the save dialog.
    export_suggestion: String,
}

#[derive(Serialize)]
struct CompileResult {
    dirty: bool,
    ok: bool,
    /// Each page's SVG, or null where the preview already shows that page.
    pages: Vec<Option<String>>,
    /// Each page's hash (sent back as `known` next time).
    hashes: Vec<String>,
    problems: Vec<Problem>,
    millis: u128,
    words: usize,
    /// (block index, page, height on the page 0–1) of each top-level block.
    blocks: Vec<(usize, usize, f64)>,
}

#[derive(Serialize)]
struct ExportResult {
    /// Empty when no location is known yet and the app must ask.
    path: String,
    millis: u128,
    needs_location: bool,
}

fn export_suggestion(doc: &OpenDoc) -> String {
    let base = doc.base();
    DocSettings::load(&doc.folder)
        .export_target(&base)
        .unwrap_or_else(|| base.join(format!("{}.pdf", doc.name())))
        .display()
        .to_string()
}

/// Reads the opened document's text and settings for the window.
fn doc_info(doc: &mut OpenDoc, recovered: bool) -> Result<DocInfo, String> {
    let folder = &doc.folder;
    let content = match fs::read_to_string(folder.join(DOC_FILE)) {
        Ok(text) => Some(
            serde_json::from_str::<Value>(&text)
                .map_err(|e| format!("The document is damaged and could not be read: {e}"))?,
        ),
        // An M0 document: keep its Typst text as one code block.
        Err(_) => fs::read_to_string(folder.join(LEGACY_TEXT_FILE))
            .ok()
            .map(|code| {
                json!({"type": "doc", "content": [
                    {"type": "typstBlock", "content": [{"type": "text", "text": code}]}
                ]})
            }),
    };
    doc.language = language_of(folder);
    Ok(DocInfo {
        file: doc.file.display().to_string(),
        name: doc.name(),
        recovered,
        doc: content,
        language: doc.language.clone(),
        export_suggestion: export_suggestion(doc),
    })
}

/// A document's language: only those Scrift knows, whatever the file says.
fn language_of(folder: &Path) -> String {
    if DocSettings::load(folder).language.as_deref() == Some("da") {
        "da"
    } else {
        "en"
    }
    .into()
}

/// File endings of Scrift documents: `.scrift`, and `.typedown` from
/// before the app was renamed (those still open and save as they are).
pub(crate) fn is_document_ending(e: &std::ffi::OsStr) -> bool {
    e.eq_ignore_ascii_case("scrift") || e.eq_ignore_ascii_case("typedown")
}

fn with_extension(path: String) -> PathBuf {
    let mut p = PathBuf::from(path);
    if !p.extension().is_some_and(is_document_ending) {
        let mut name = p.file_name().unwrap_or_default().to_os_string();
        name.push(".scrift");
        p.set_file_name(name);
    }
    p
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// If `file` is open in another window, brings that window forward.
fn focus_if_open(app: &AppHandle, state: &AppState, file: &Path, except: &str) -> bool {
    let label = {
        let docs = state.docs.lock().unwrap();
        docs.iter()
            .find(|(l, d)| l.as_str() != except && same_file(&d.file, file))
            .map(|(l, _)| l.clone())
    };
    match label.and_then(|l| app.get_webview_window(&l)) {
        Some(w) => {
            let _ = w.unminimize();
            let _ = w.set_focus();
            true
        }
        None => false,
    }
}

/// Opens (or creates) a document in this window, saving and closing any
/// document the window had before.
fn open_here(
    app: &AppHandle,
    state: &AppState,
    label: &str,
    file: PathBuf,
    create: bool,
) -> Result<DocInfo, String> {
    if !create && focus_if_open(app, state, &file, label) {
        return Err("already-open".into());
    }
    if !create && file.is_dir() {
        return Err("old-folder".into());
    }
    if !create && !package::is_scrift(&file) {
        return Err(format!("{} is not a Scrift document", file.display()));
    }
    let previous = state.docs.lock().unwrap().remove(label);
    if let Some(prev) = previous {
        app.state::<r::Sessions>().end(label);
        documents::close(prev)?;
    }
    let opened = documents::open(&file, create)?;
    let mut doc = opened.doc;
    let info = doc_info(&mut doc, opened.recovered)?;
    // Not in a shared document: a co-author's text may be newer than ours.
    if let Some(content) = &info.doc
        && !opened.recovered
        && !collab::is_shared(&doc.file)
    {
        r::remove_unused_plots(&doc.folder, &content.to_string());
    }
    versions::attach(&mut doc);
    if !create {
        versions::opened(&doc);
    }
    documents::add_recent(&doc.file);
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.set_title(&format!("{} — Scrift", doc.name()));
    }
    state.docs.lock().unwrap().insert(label.to_string(), doc);
    Ok(info)
}

/// The file this window was opened for (double-click, Open in new window),
/// if any. Asked once by each window when it starts.
#[tauri::command]
fn startup_file(window: Window, state: State<AppState>) -> Option<String> {
    if window.label() == "main" {
        state.started.store(true, Ordering::SeqCst);
    }
    if let Some(p) = state.pending.lock().unwrap().remove(window.label()) {
        return Some(p.display().to_string());
    }
    // The window was reloaded while a document was open in it: show that
    // document again, so the editor never runs empty over an open file.
    state
        .docs
        .lock()
        .unwrap()
        .get(window.label())
        .map(|d| d.file.display().to_string())
}

/// Opens a .scrift file in this window.
#[tauri::command]
fn open_document(
    app: AppHandle,
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<DocInfo, String> {
    open_here(&app, &state, window.label(), PathBuf::from(path), false)
}

/// Creates a new document at `path` (chosen in a save dialog) in this window.
/// With `starter`, it starts from one of the start screen's documents: `cv`
/// (a CV with sample content), `paper`, `thesis`, `report` or `example`.
#[tauri::command]
fn new_document(
    app: AppHandle,
    window: Window,
    state: State<AppState>,
    path: String,
    starter: Option<String>,
) -> Result<DocInfo, String> {
    let path = with_extension(path);
    if starter.as_deref() == Some("example") {
        if focus_if_open(&app, &state, &path, "") {
            return Err("already-open".into());
        }
        write_whole(&path, starters::EXAMPLE)?;
        return open_here(&app, &state, window.label(), path, false);
    }
    let mut info = open_here(&app, &state, window.label(), path, true)?;
    let (doc, layout) = match starter.as_deref() {
        Some("cv") => (cv::sample_doc("banner"), None),
        Some(id) => match starters::starter(id, &info.name) {
            Some(s) => (s.doc, Some(s.layout)),
            None => return Ok(info),
        },
        None => return Ok(info),
    };
    let mut guard = state.docs.lock().unwrap();
    let open = guard.get_mut(window.label()).ok_or("No document is open")?;
    if layout.is_some() {
        let mut settings = DocSettings::load(&open.folder);
        settings.layout = layout;
        settings.save(&open.folder)?;
    }
    save_json(open, &doc)?;
    documents::save(open)?;
    info.doc = Some(doc);
    Ok(info)
}

/// Opens another window, optionally for a file (or creating a new file).
#[tauri::command]
fn open_window(
    app: AppHandle,
    state: State<AppState>,
    path: Option<String>,
    create: Option<bool>,
    starter: Option<String>,
) -> Result<(), String> {
    if let Some(p) = &path
        && !create.unwrap_or(false)
        && focus_if_open(&app, &state, Path::new(p), "")
    {
        return Ok(());
    }
    new_window(
        &app,
        &state,
        path.map(|p| (PathBuf::from(p), create.unwrap_or(false), starter)),
    )
}

fn new_window(
    app: &AppHandle,
    state: &AppState,
    file: Option<(PathBuf, bool, Option<String>)>,
) -> Result<(), String> {
    let n = state.next_window.fetch_add(1, Ordering::SeqCst) + 1;
    let label = format!("doc-{n}");
    if let Some((path, create, starter)) = file {
        // A new window creating a file gets the path with a marker
        // (`new-cv:` for a new CV, `new-thesis:` for a thesis…).
        let path = if create {
            PathBuf::from(format!(
                "new{}:{}",
                starter.map(|s| format!("-{s}")).unwrap_or_default(),
                with_extension(path.display().to_string()).display()
            ))
        } else {
            path
        };
        state.pending.lock().unwrap().insert(label.clone(), path);
    }
    WebviewWindowBuilder::new(app, &label, WebviewUrl::App("index.html".into()))
        .title("Scrift")
        .inner_size(1400.0, 900.0)
        .min_inner_size(900.0, 600.0)
        .disable_drag_drop_handler()
        .build()
        .map_err(|e| format!("Could not open a window: {e}"))?;
    Ok(())
}

/// Writes this window's document into its .scrift file now.
#[tauri::command]
fn save_now(window: Window, state: State<AppState>) -> Result<documents::Saved, String> {
    with_doc(&state, &window, |doc| {
        let changed = doc.dirty;
        let mut saved = documents::save(doc)?;
        if changed {
            saved.notice = versions::after_save(doc, false);
        }
        if saved.conflict.is_some() {
            documents::add_recent(&doc.file);
        }
        Ok(saved)
    })
}

/// Saves and closes this window's document (the window is about to close or
/// go back to the start screen).
#[tauri::command]
fn close_document(
    window: Window,
    state: State<AppState>,
    sessions: State<r::Sessions>,
) -> Result<Option<documents::Saved>, String> {
    sessions.end(window.label());
    let doc = state.docs.lock().unwrap().remove(window.label());
    doc.map(documents::close).transpose()
}

/// Saves a copy of this window's document elsewhere and continues there.
#[tauri::command]
fn save_as(
    app: AppHandle,
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<documents::Saved, String> {
    let target = with_extension(path);
    with_doc(&state, &window, |doc| {
        package::pack(&doc.folder, &target)?;
        // Continue in the new file, with a working copy of its own.
        let fresh = documents::work_folder(&target);
        if fresh != doc.folder {
            let _ = fs::remove_dir_all(&fresh);
            package::unpack(&target, &fresh)?;
            let _ = fs::remove_dir_all(&doc.folder);
            doc.folder = fresh.clone();
            doc.engine = Engine::new(fresh);
            doc.thumbs = None;
            doc.thumb_cache.clear();
            doc.last = None;
        }
        doc.file = target.clone();
        doc.file_stamp = documents::stamp(&target);
        doc.dirty = false;
        // A document of its own from here on, also in its history.
        versions::attach(doc);
        doc.dirty = true;
        documents::save(doc)?;
        documents::add_recent(&target);
        if let Some(w) = app.get_webview_window(window.label()) {
            let _ = w.set_title(&format!("{} — Scrift", doc.name()));
        }
        Ok(documents::Saved {
            file: target.display().to_string(),
            name: doc.name(),
            conflict: None,
            notice: None,
        })
    })
}

/// Recently opened documents, newest first.
#[tauri::command]
fn recent_documents() -> Vec<documents::RecentDoc> {
    documents::recent()
}

#[tauri::command]
fn forget_recent(path: String) {
    documents::remove_recent(&path);
}

/// Converts a document folder from earlier Scrift versions into a single
/// .scrift file next to it; returns the new file's path.
#[tauri::command]
fn convert_folder(path: String) -> Result<String, String> {
    package::convert_folder(Path::new(&path)).map(|p| p.display().to_string())
}

/// Writes a file via a temporary file and a rename, so a crash never leaves
/// a half-written document.
fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, contents).map_err(|e| format!("Could not save: {e}"))?;
    fs::rename(&tmp, path).map_err(|e| format!("Could not save: {e}"))
}

/// Saves the document JSON if it changed (atomically, for OneDrive).
fn save_json(open: &mut OpenDoc, doc: &Value) -> Result<(), String> {
    let json = serde_json::to_string_pretty(doc).map_err(|e| e.to_string())?;
    if open.saved_json.as_deref() != Some(json.as_str()) {
        // A document that had text becoming empty is unusual: keep the
        // previous version beside it (inside the .scrift file) in case
        // it was not meant.
        let had_text =
            |j: &str| j.contains("\"text\":") || j.contains("\"src\":") || j.contains("\"math\":");
        if let Some(old) = &open.saved_json
            && had_text(old)
            && !had_text(&json)
        {
            let _ = fs::write(open.folder.join("document.backup.json"), old);
        }
        write_atomic(&open.folder.join(DOC_FILE), &json)?;
        open.saved_json = Some(json);
        open.dirty = true;
    }
    Ok(())
}

/// Brings in a newer Zotero export if there is one, and returns what the
/// converter needs to know about the bibliography.
fn sync_bibliography(open: &mut OpenDoc) -> Option<convert::Bibliography> {
    let mut settings = DocSettings::load(&open.folder);
    if let Some(stamp) = references::refresh_from_source(
        &open.folder,
        settings.bib_source.as_deref(),
        settings.bib_source_modified,
    ) {
        settings.bib_source_modified = Some(stamp);
        let _ = settings.save(&open.folder);
        open.dirty = true;
    }
    references::load(&open.folder, &mut open.bib);
    let style = settings
        .citation_style
        .unwrap_or_else(|| bib::DEFAULT_STYLE.into());
    references::for_converter(&open.folder, &open.bib, &style)
}

#[derive(Serialize)]
struct SaveResult {
    words: usize,
    /// The .scrift file still needs writing.
    dirty: bool,
}

/// Saves without typesetting: used while the preview is hidden.
#[tauri::command]
fn save_document(window: Window, state: State<AppState>, doc: Value) -> Result<SaveResult, String> {
    with_doc(&state, &window, |open| {
        save_json(open, &doc)?;
        // The last typeset version no longer matches; export will redo it.
        open.last = None;
        Ok(SaveResult {
            words: convert::word_count(&doc),
            dirty: open.dirty,
        })
    })
}

/// The document as Typst. `markers`: with the invisible marks the preview
/// uses to find its way back to the text.
fn typst_source(open: &mut OpenDoc, doc: &Value, markers: bool) -> String {
    // A CV is typeset from its own layout, not the document's.
    if let Some(block) = cv::block_of(doc) {
        return cv_source(&open.folder, &cv::Cv::of(&block["attrs"]));
    }
    let options = convert::Options {
        markers,
        ..convert_options(open)
    };
    // Crops from the image library go onto the figures that use them.
    let cropped = assets::apply_crops(doc, &open.folder);
    template::document(
        &convert::to_typst_with(&cropped, &options),
        &options.layout,
        &open.language,
    )
}

/// The document as a PDF, for backup copies and saving earlier versions.
fn pdf_bytes(open: &mut OpenDoc, doc: &Value) -> Result<Vec<u8>, String> {
    let source = typst_source(open, doc, false);
    let first = |p: Vec<Problem>| {
        p.first()
            .map(|p| p.message.clone())
            .unwrap_or_else(|| "The document could not be typeset".into())
    };
    let compiled = open.engine.compile(&source).map_err(first)?;
    Engine::pdf_bytes_as(&compiled, false).map_err(first)
}

/// What is at a point of the typeset pages (click the preview to jump to
/// the text); `x` and `y` are shares of the page's width and height.
#[tauri::command]
fn locate_click(
    window: Window,
    state: State<AppState>,
    page: usize,
    x: f64,
    y: f64,
) -> Result<Option<locate::Hit>, String> {
    with_doc(&state, &window, |open| {
        Ok(open
            .last
            .as_ref()
            .and_then(|compiled| locate::hit(compiled, page, x, y)))
    })
}

/// Saves the document if it changed, converts it to Typst and compiles it.
/// With `pages`, also returns the preview pages (skipped when the preview
/// is hidden and only an export is wanted).
#[tauri::command]
fn compile(
    window: Window,
    state: State<AppState>,
    doc: Value,
    pages: Option<bool>,
    known: Option<Vec<String>>,
) -> Result<CompileResult, String> {
    let mut guard = state.docs.lock().unwrap();
    let open = guard.get_mut(window.label()).ok_or("No document is open")?;
    save_json(open, &doc)?;

    let start = Instant::now();
    let source = typst_source(open, &doc, true);
    let words = convert::word_count(&doc);
    // Line numbers refer to generated source, which the user never sees.
    let strip_lines = |mut problems: Vec<Problem>| {
        problems.iter_mut().for_each(|p| p.line = None);
        problems
    };

    let result = match open.engine.compile(&source) {
        Ok(compiled) => {
            let (hashes, pages) = if pages.unwrap_or(true) {
                Engine::preview_pages(&compiled, known.as_deref().unwrap_or_default())
                    .into_iter()
                    .unzip()
            } else {
                (vec![], vec![])
            };
            let problems = strip_lines(compiled.warnings.clone());
            let blocks = scrift_core::block_positions(&compiled);
            open.last = Some(compiled);
            CompileResult {
                dirty: open.dirty,
                ok: true,
                pages,
                hashes,
                problems,
                millis: start.elapsed().as_millis(),
                words,
                blocks,
            }
        }
        Err(problems) => CompileResult {
            dirty: open.dirty,
            ok: false,
            pages: vec![],
            hashes: vec![],
            problems: strip_lines(problems),
            millis: start.elapsed().as_millis(),
            words,
            blocks: vec![],
        },
    };
    open.last_source = source;
    Ok(result)
}

/// A CV as Typst: with the reference library's entries when a section
/// lists publications, and the photo's crop from the image library.
fn cv_source(folder: &Path, c: &cv::Cv) -> String {
    let wants_refs = c.content.sections.iter().any(|s| s.kind == "publications");
    let refs: Vec<scrift_core::refs::Reference> = if wants_refs {
        references::entries(folder)
            .into_iter()
            .map(|e| e.reference)
            .collect()
    } else {
        vec![]
    };
    let crop = c
        .content
        .photo
        .strip_prefix("assets/")
        .and_then(|name| assets::crop_of(folder, name));
    cv::to_typst(c, &refs, crop)
}

/// The settings of a CV design, to start a version from.
#[tauri::command]
fn cv_layout_preset(design: String) -> cv::CvLayout {
    cv::CvLayout::preset(&design)
}

/// The CV's pages with the version shown, made to fit on `pages` pages by
/// tightening the spacing, then the text size, in small steps. Returns the
/// new layout and whether it fits.
#[derive(Serialize)]
struct CvFit {
    layout: cv::CvLayout,
    pages: usize,
    fits: bool,
}

#[tauri::command]
fn cv_fit(
    window: Window,
    state: State<AppState>,
    doc: Value,
    pages: usize,
) -> Result<CvFit, String> {
    with_doc(&state, &window, |open| {
        let block = cv::block_of(&doc).ok_or("This document is not a CV")?;
        let mut c = cv::Cv::of(&block["attrs"]);
        let active = c.active.min(c.versions.len() - 1);
        let start = c.versions[active].layout.sanitized();
        let mut tries = vec![start.clone()];
        let mut l = start.clone();
        if l.spacing == "airy" {
            l.spacing = "normal".into();
            tries.push(l.clone());
        }
        if l.spacing == "normal" {
            l.spacing = "compact".into();
            tries.push(l.clone());
        }
        while l.font_size > 8.0 {
            l.font_size = ((l.font_size - 0.5) * 2.0).round() / 2.0;
            tries.push(l.clone());
        }
        let mut last = CvFit {
            layout: start,
            pages: 0,
            fits: false,
        };
        for t in tries {
            c.versions[active].layout = t.clone();
            let compiled = open
                .engine
                .compile(&cv_source(&open.folder, &c))
                .map_err(|p| p.first().map(|x| x.message.clone()).unwrap_or_default())?;
            let n = compiled.document.pages().len();
            last = CvFit {
                layout: t,
                pages: n,
                fits: n <= pages,
            };
            if last.fits {
                break;
            }
        }
        Ok(last)
    })
}

/// Typesets one table on its own for Table → Design…'s live preview, as
/// it will look in the document. Returns SVG.
#[tauri::command]
fn table_preview(
    window: Window,
    state: State<AppState>,
    figure: Value,
    columns: Option<u8>,
) -> Result<String, String> {
    with_doc(&state, &window, |open| {
        let options = section_options(open, columns);
        let lang = open.language.clone();
        open.engine.table_preview(&figure, &options, &lang)
    })
}

/// The typeset front page (Insert → Front page), as SVG, for the live
/// preview. `paper` previews another paper size (e.g. B5) before it is chosen.
#[tauri::command]
fn front_page_preview(
    window: Window,
    state: State<AppState>,
    block: Value,
    paper: Option<String>,
) -> Result<String, String> {
    with_doc(&state, &window, |open| {
        let mut layout = DocSettings::load(&open.folder).layout.unwrap_or_default();
        if let Some(p) = paper {
            layout.paper = p;
        }
        let options = convert::Options {
            lang: open.language.clone(),
            bibliography: None,
            layout: layout.sanitized(),
            markers: false,
        };
        let lang = open.language.clone();
        open.engine.front_page_preview(&block, &options, &lang)
    })
}

fn library_info(open: &mut OpenDoc) -> references::LibraryInfo {
    let _ = sync_bibliography(open);
    let settings = DocSettings::load(&open.folder);
    let style = settings
        .citation_style
        .unwrap_or_else(|| bib::DEFAULT_STYLE.into());
    references::info(
        &open.folder,
        &open.bib,
        settings.bib_source.as_deref(),
        &style,
    )
}

/// The reference library's state, for the References tab.
#[tauri::command]
fn bibliography_info(
    window: Window,
    state: State<AppState>,
) -> Result<references::LibraryInfo, String> {
    with_doc(&state, &window, |open| Ok(library_info(open)))
}

/// Links a .bib file (e.g. Zotero's auto-updated export) to the document.
#[tauri::command]
fn link_bibliography(
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<references::LibraryInfo, String> {
    with_doc(&state, &window, |open| {
        references::validate(Path::new(&path))?;
        let mut settings = DocSettings::load(&open.folder);
        settings.bib_source = Some(path);
        settings.bib_source_modified = None; // forces a fresh copy
        settings.save(&open.folder)?;
        open.dirty = true;
        Ok(library_info(open))
    })
}

/// All references in the library, for the Insert Citation dialog.
#[tauri::command]
fn list_references(window: Window, state: State<AppState>) -> Result<Vec<bib::BibEntry>, String> {
    with_doc(&state, &window, |open| {
        let _ = sync_bibliography(open);
        Ok(open.bib.entries.clone())
    })
}

/// Sets the citation style: a built-in name, or a path to a journal's
/// .csl file (copied into the document).
#[tauri::command]
fn set_citation_style(
    window: Window,
    state: State<AppState>,
    style: String,
) -> Result<references::LibraryInfo, String> {
    with_doc(&state, &window, |open| {
        let style = if style.to_lowercase().ends_with(".csl") && style != references::CSL_FILE {
            references::import_style(&open.folder, Path::new(&style))?;
            references::CSL_FILE.to_string()
        } else if style == references::CSL_FILE || bib::STYLES.iter().any(|(n, _)| *n == style) {
            style
        } else {
            return Err(format!("Unknown citation style: {style}"));
        };
        let mut settings = DocSettings::load(&open.folder);
        settings.citation_style = Some(style);
        settings.save(&open.folder)?;
        open.dirty = true;
        Ok(library_info(open))
    })
}

#[derive(Serialize)]
struct ImportedFigure {
    /// Path inside the document folder, e.g. `assets/trend.pdf`.
    src: String,
    /// Suggested cross-reference label, e.g. `fig:trend`.
    label: String,
}

fn figure_for(src: String) -> ImportedFigure {
    let stem = Path::new(&src)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("figure")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>();
    ImportedFigure {
        label: format!("fig:{stem}"),
        src,
    }
}

fn with_doc<T>(
    state: &State<AppState>,
    window: &Window,
    f: impl FnOnce(&mut OpenDoc) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = state.docs.lock().unwrap();
    let doc = guard.get_mut(window.label()).ok_or("No document is open")?;
    f(doc)
}

/// Copies a figure into the document's image library (remembering its
/// original) and returns what is needed to insert it.
#[tauri::command]
fn import_figure(
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<ImportedFigure, String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        doc.engine.import_asset(Path::new(&path)).map(figure_for)
    })
}

/// Adds a dropped or pasted file (contents only, base64) to the library.
#[tauri::command]
fn import_figure_bytes(
    window: Window,
    state: State<AppState>,
    name: String,
    data: String,
) -> Result<ImportedFigure, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("Could not read the dropped file: {e}"))?;
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        assets::import_bytes(&doc.folder, &name, &bytes)
            .map(|n| figure_for(format!("{}/{n}", assets::ASSETS_DIR)))
    })
}

/// Lists the images in the document's library.
#[tauri::command]
fn list_assets(window: Window, state: State<AppState>) -> Result<Vec<assets::AssetInfo>, String> {
    with_doc(&state, &window, |doc| Ok(assets::list(&doc.folder)))
}

/// A thumbnail of an image as SVG, rendered by Typst (works for PDFs too).
#[tauri::command]
fn asset_thumbnail(window: Window, state: State<AppState>, name: String) -> Result<String, String> {
    assets::check_name(&name)?;
    with_doc(&state, &window, |doc| {
        let path = doc.folder.join(assets::ASSETS_DIR).join(&name);
        let stamp = fs::metadata(&path)
            .and_then(|m| m.modified())
            .map(|t| {
                t.duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0)
            })
            .map_err(|e| format!("Could not read {name}: {e}"))?;
        if let Some((s, svg)) = doc.thumb_cache.get(&name)
            && *s == stamp
        {
            return Ok(svg.clone());
        }
        let folder = doc.folder.clone();
        let engine = doc.thumbs.get_or_insert_with(|| Engine::new(folder));
        let svg = engine.thumbnail_svg(&format!("{}/{name}", assets::ASSETS_DIR))?;
        doc.thumb_cache.insert(name, (stamp, svg.clone()));
        Ok(svg)
    })
}

/// Brings in the newest version of an image's original file.
#[tauri::command]
fn refresh_asset(window: Window, state: State<AppState>, name: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        assets::refresh(&doc.folder, &name)
    })
}

/// Replaces an image with another file; returns its (possibly new) path.
#[tauri::command]
fn replace_asset(
    window: Window,
    state: State<AppState>,
    name: String,
    path: String,
) -> Result<String, String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        assets::replace(&doc.folder, &name, Path::new(&path))
            .map(|n| format!("{}/{n}", assets::ASSETS_DIR))
    })
}

/// Renames an image; returns its new path.
#[tauri::command]
fn rename_asset(
    window: Window,
    state: State<AppState>,
    name: String,
    new_name: String,
) -> Result<String, String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        assets::rename(&doc.folder, &name, &new_name).map(|n| format!("{}/{n}", assets::ASSETS_DIR))
    })
}

/// Deletes an image from the library.
#[tauri::command]
fn delete_asset(window: Window, state: State<AppState>, name: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        doc.thumb_cache.remove(&name);
        doc.dirty = true;
        assets::delete(&doc.folder, &name)
    })
}

/// Sets the document language ("en" or "da") and remembers it.
#[tauri::command]
fn set_language(window: Window, state: State<AppState>, language: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        let language = if language == "da" { "da" } else { "en" }.to_string();
        let mut settings = DocSettings::load(&doc.folder);
        settings.language = Some(language.clone());
        settings.save(&doc.folder)?;
        doc.dirty = true;
        doc.language = language;
        Ok(())
    })
}

/// The document's design and Layout settings.
#[tauri::command]
fn get_layout(window: Window, state: State<AppState>) -> Result<Layout, String> {
    with_doc(&state, &window, |doc| {
        let mut settings = DocSettings::load(&doc.folder);
        let mut layout = settings.layout.clone().unwrap_or_default().sanitized();
        // When the document was made, for File → Info: kept once known.
        if layout.info.created.is_empty() {
            let made = fs::metadata(&doc.file)
                .and_then(|m| m.created().or_else(|_| m.modified()))
                .unwrap_or_else(|_| SystemTime::now());
            layout.info.created = scrift_core::iso_utc(made);
            settings.layout = Some(layout.clone());
            settings.save(&doc.folder)?;
            doc.dirty = true;
        }
        Ok(layout)
    })
}

/// Saves the Layout settings; the next compile uses them.
#[tauri::command]
fn set_layout(window: Window, state: State<AppState>, layout: Layout) -> Result<Layout, String> {
    with_doc(&state, &window, |doc| {
        let layout = layout.sanitized();
        let mut settings = DocSettings::load(&doc.folder);
        if settings.layout.as_ref() != Some(&layout) {
            settings.layout = Some(layout.clone());
            settings.save(&doc.folder)?;
            doc.dirty = true;
        }
        Ok(layout)
    })
}

/// The settings of a built-in design (Paper, Journal, Thesis, Report).
#[tauri::command]
fn layout_preset(design: String) -> Layout {
    Layout::preset(&design)
}

/// Every style of a layout with its values filled in (the style editor's
/// starting point): body, title, heading1–4, quote, caption, footnote,
/// references, table.
#[tauri::command]
fn resolved_styles(
    layout: Layout,
) -> std::collections::BTreeMap<&'static str, scrift_core::layout::ResolvedStyle> {
    layout.resolved_styles().into_iter().collect()
}

// ---- Editing together (M5c) ----

#[tauri::command]
fn collab_status(window: Window, state: State<AppState>) -> Result<collab::Status, String> {
    with_doc(&state, &window, |doc| {
        let status = collab::status(&doc.file, &doc.folder);
        // Joining: the file should say it is shared. When someone else
        // stopped sharing, they write the file; writing it here as well
        // would clash with theirs.
        if status.marked_changed && status.shared {
            doc.dirty = true;
        }
        Ok(status)
    })
}

/// Starts sharing this document for editing together.
#[tauri::command]
fn collab_share(window: Window, state: State<AppState>) -> Result<collab::Status, String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        collab::share(&doc.file, &doc.folder)
    })
}

/// Stops sharing this document for everyone (Review → Edit together).
#[tauri::command]
fn collab_stop(window: Window, state: State<AppState>, by: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        let by: String = by.chars().take(80).collect();
        collab::stop(&doc.file, &doc.folder, &by)
    })
}

/// Saves this PC's state of the shared document (base64 Yjs update).
#[tauri::command]
fn collab_write(window: Window, state: State<AppState>, data: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        doc.dirty = true;
        collab::write_state(&doc.file, &doc.folder, &data)
    })
}

#[tauri::command]
fn collab_read_local(window: Window, state: State<AppState>) -> Result<Option<String>, String> {
    with_doc(&state, &window, |doc| {
        Ok(collab::read_local_state(&doc.folder))
    })
}

/// Writes this PC's presence; lists the others' change files and who is here.
#[tauri::command]
fn collab_scan(
    window: Window,
    state: State<AppState>,
    presence: Value,
) -> Result<collab::Scan, String> {
    with_doc(&state, &window, |doc| collab::scan(&doc.file, &presence))
}

#[tauri::command]
fn collab_read(window: Window, state: State<AppState>, name: String) -> Result<String, String> {
    with_doc(&state, &window, |doc| collab::read_change(&doc.file, &name))
}

#[tauri::command]
fn collab_leave(window: Window, state: State<AppState>) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        collab::leave(&doc.file);
        Ok(())
    })
}

/// Copies figures both ways; returns those that arrived.
#[tauri::command]
fn collab_sync_assets(window: Window, state: State<AppState>) -> Result<Vec<String>, String> {
    with_doc(&state, &window, |doc| {
        let arrived = collab::sync_assets(&doc.file, &doc.folder)?;
        if !arrived.is_empty() {
            doc.dirty = true;
        }
        Ok(arrived)
    })
}

/// The references added in Scrift (shared with co-authors).
#[tauri::command]
fn own_references(window: Window, state: State<AppState>) -> Result<Value, String> {
    with_doc(&state, &window, |doc| {
        serde_json::to_value(references::load_own(&doc.folder)).map_err(|e| e.to_string())
    })
}

#[tauri::command]
fn set_own_references(window: Window, state: State<AppState>, refs: Value) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        let refs: Vec<scrift_core::refs::Reference> =
            serde_json::from_value(refs).map_err(|e| e.to_string())?;
        doc.dirty = true;
        references::save_own(&doc.folder, &refs)?;
        doc.bib = Default::default();
        Ok(())
    })
}

/// Font families available for the document: bundled and installed.
#[tauri::command]
fn list_fonts(window: Window, state: State<AppState>) -> Result<Vec<String>, String> {
    with_doc(&state, &window, |doc| Ok(doc.engine.font_families()))
}

/// Parts of the document left out of the word count.
#[tauri::command]
fn get_count_exclude(window: Window, state: State<AppState>) -> Result<Vec<String>, String> {
    with_doc(&state, &window, |doc| {
        Ok(DocSettings::load(&doc.folder).count_exclude)
    })
}

#[tauri::command]
fn set_count_exclude(
    window: Window,
    state: State<AppState>,
    exclude: Vec<String>,
) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        let mut settings = DocSettings::load(&doc.folder);
        settings.count_exclude = exclude
            .into_iter()
            .filter(|k| matches!(k.as_str(), "front" | "captions" | "tables"))
            .collect();
        settings.save(&doc.folder)?;
        doc.dirty = true;
        Ok(())
    })
}

/// The document's spelling and grammar settings.
#[tauri::command]
fn get_proofing(window: Window, state: State<AppState>) -> Result<Proofing, String> {
    with_doc(&state, &window, |doc| {
        Ok(DocSettings::load(&doc.folder).proofing.sanitized())
    })
}

#[tauri::command]
fn set_proofing(window: Window, state: State<AppState>, proofing: Proofing) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        let mut settings = DocSettings::load(&doc.folder);
        let proofing = proofing.sanitized();
        if settings.proofing != proofing {
            settings.proofing = proofing;
            settings.save(&doc.folder)?;
            doc.dirty = true;
        }
        Ok(())
    })
}

/// Whether Review → Track changes is on for the document.
#[tauri::command]
fn get_track_changes(window: Window, state: State<AppState>) -> Result<bool, String> {
    with_doc(&state, &window, |doc| {
        Ok(DocSettings::load(&doc.folder).track_changes)
    })
}

#[tauri::command]
fn set_track_changes(window: Window, state: State<AppState>, on: bool) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        let mut settings = DocSettings::load(&doc.folder);
        if settings.track_changes != on {
            settings.track_changes = on;
            settings.save(&doc.folder)?;
            doc.dirty = true;
        }
        Ok(())
    })
}

/// Crops a picture in the image library (None takes the crop away). The
/// file itself is not changed.
#[tauri::command]
fn set_asset_crop(
    window: Window,
    state: State<AppState>,
    name: String,
    crop: Option<[f64; 4]>,
) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        assets::set_crop(&doc.folder, &name, crop)?;
        doc.dirty = true;
        Ok(())
    })
}

/// Saves a copy of a picture from the document's library where the person
/// chose (when its original isn't on this computer).
#[tauri::command]
fn save_asset_copy(
    window: Window,
    state: State<AppState>,
    relative: String,
    dest: String,
) -> Result<(), String> {
    let rel = Path::new(&relative);
    if rel.is_absolute()
        || !rel.starts_with("assets")
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("Not a picture in the document: {relative}"));
    }
    with_doc(&state, &window, |doc| {
        std::fs::copy(doc.folder.join(rel), &dest)
            .map(|_| ())
            .map_err(|e| format!("Could not save the copy: {e}"))
    })
}

/// The full path of a file inside the document folder (for "Show in folder").
#[tauri::command]
fn document_path(
    window: Window,
    state: State<AppState>,
    relative: String,
) -> Result<String, String> {
    // Only places inside the document's working copy.
    let rel = Path::new(&relative);
    if rel.is_absolute()
        || rel
            .components()
            .any(|c| !matches!(c, std::path::Component::Normal(_)))
    {
        return Err(format!("Not a path inside the document: {relative}"));
    }
    with_doc(&state, &window, |doc| {
        Ok(doc.folder.join(rel).display().to_string())
    })
}

/// Where Export PDF puts the file: "<document>.pdf" in Downloads. The PDF
/// it wrote last time is replaced; any other file with that name is left
/// alone and the new one becomes "<document> (2).pdf" and so on.
fn download_target(downloads: &Path, name: &str, last: Option<&str>) -> PathBuf {
    let same = |p: &Path| last.is_some_and(|l| Path::new(l) == p);
    let first = downloads.join(format!("{name}.pdf"));
    if !first.exists() || same(&first) {
        return first;
    }
    (2..)
        .map(|n| downloads.join(format!("{name} ({n}).pdf")))
        .find(|p| !p.exists() || same(p))
        .expect("an unused name")
}

/// Exports the last successful compile as a PDF.
///
/// With `path` (Export as…), writes there and remembers it as the
/// suggestion for next time. Without it (Export PDF), saves the PDF in
/// the Downloads folder, named after the document.
#[tauri::command]
fn export_pdf(
    window: Window,
    state: State<AppState>,
    path: Option<String>,
    archival: Option<bool>,
) -> Result<ExportResult, String> {
    let archival = archival.unwrap_or(false);
    // The system's Downloads folder; if the system names none, "Downloads"
    // in the user's home folder.
    let downloads = window
        .path()
        .download_dir()
        .or_else(|_| window.path().home_dir().map(|h| h.join("Downloads")))
        .map_err(|e| format!("Could not find the Downloads folder: {e}"))?;
    with_doc(&state, &window, |doc| {
        if doc.last.is_none() {
            return Err("The document has errors; fix them before exporting".into());
        }
        let base = doc.base();
        let mut settings = DocSettings::load(&doc.folder);
        let to_downloads = path.is_none();
        let target = match path {
            Some(p) => {
                let mut p = PathBuf::from(p);
                if p.extension()
                    .map(|e| !e.eq_ignore_ascii_case("pdf"))
                    .unwrap_or(true)
                {
                    let mut name = p.file_name().unwrap_or_default().to_os_string();
                    name.push(".pdf");
                    p.set_file_name(name);
                }
                p
            }
            None => {
                fs::create_dir_all(&downloads)
                    .map_err(|e| format!("Could not open the Downloads folder: {e}"))?;
                let name = doc
                    .file
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "Document".into());
                download_target(&downloads, &name, settings.last_download.as_deref())
            }
        };

        let start = Instant::now();
        if archival {
            // PDF/A (Export as → PDF/A): typeset again, PDF figures as SVG.
            let source = doc.last_source.clone();
            doc.engine.export_pdfa(&source, &target)?;
        } else if let Some(compiled) = doc.last.as_ref() {
            Engine::export_pdf(compiled, &target)?;
        }
        // Keep a plain Typst copy in the working folder (ignored if it fails).
        let build = doc.folder.join(BUILD_FILE);
        let _ = fs::create_dir_all(build.parent().unwrap_or(&doc.folder));
        let _ = fs::write(build, &doc.last_source);
        let millis = start.elapsed().as_millis();
        let before = (settings.export_path.clone(), settings.last_download.clone());
        if to_downloads {
            settings.last_download = Some(target.display().to_string());
        } else {
            settings.remember(&base, &target);
        }
        if (settings.export_path.clone(), settings.last_download.clone()) != before {
            settings.save(&doc.folder)?;
            doc.dirty = true;
        }
        Ok(ExportResult {
            path: target.display().to_string(),
            millis,
            needs_location: false,
        })
    })
}

/// The document's typesetting options, as for the preview.
fn convert_options(open: &mut OpenDoc) -> convert::Options {
    let layout = DocSettings::load(&open.folder)
        .layout
        .unwrap_or_default()
        .sanitized();
    convert::Options {
        lang: open.language.clone(),
        bibliography: sync_bibliography(open),
        layout,
        markers: false,
    }
}

/// The same for something in a section with its own number of columns.
fn section_options(open: &mut OpenDoc, columns: Option<u8>) -> convert::Options {
    let mut options = convert_options(open);
    if let Some(n) = columns {
        options.layout.columns = n.clamp(1, 3);
    }
    options
}

/// Adds the extension of `ext` to a path that lacks it.
fn with_ending(path: String, ext: &str, also: &[&str]) -> PathBuf {
    let mut p = PathBuf::from(path);
    let ok = p.extension().is_some_and(|e| {
        e.eq_ignore_ascii_case(ext) || also.iter().any(|a| e.eq_ignore_ascii_case(a))
    });
    if !ok {
        let mut name = p.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(ext);
        p.set_file_name(name);
    }
    p
}

/// Writes a file beside its target first, so a failed save never leaves
/// half a file.
fn write_whole(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut tmp = target.as_os_str().to_os_string();
    tmp.push(".part");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, bytes)
        .and_then(|_| fs::rename(&tmp, target))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!(
                "Could not save {} (is it open in another program?): {e}",
                target.display()
            )
        })
}

/// Save figure as: one figure (picture, PDF figure, drawing or panels)
/// without its caption, as PDF, SVG, PNG or TIFF (`dpi` for the last two).
#[tauri::command]
fn save_figure_as(
    window: Window,
    state: State<AppState>,
    figure: Value,
    path: String,
    format: String,
    dpi: Option<u32>,
    columns: Option<u8>,
) -> Result<String, String> {
    let format = scrift_core::export::Format::parse(&format).ok_or("Unknown file type")?;
    let target = with_ending(
        path,
        format.extension(),
        if format == scrift_core::export::Format::Tiff {
            &["tiff"]
        } else {
            &[]
        },
    );
    with_doc(&state, &window, |open| {
        let options = section_options(open, columns);
        let figure = assets::apply_crops(&figure, &open.folder);
        let lang = open.language.clone();
        let bytes =
            open.engine
                .figure_file(&figure, &options, &lang, format, dpi.unwrap_or(300))?;
        write_whole(&target, &bytes)?;
        Ok(target.display().to_string())
    })
}

/// Save table as: the table with its caption and notes, as a Word file
/// (made by the Word copy) or as a PDF of the table as typeset.
#[tauri::command]
fn save_table_as(
    window: Window,
    state: State<AppState>,
    figure: Value,
    path: String,
    format: String,
    columns: Option<u8>,
) -> Result<String, String> {
    let word = format == "docx";
    let target = with_ending(path, if word { "docx" } else { "pdf" }, &[]);
    with_doc(&state, &window, |open| {
        let options = section_options(open, columns);
        let lang = open.language.clone();
        let bytes = if word {
            let doc = json!({"type": "doc", "content": [figure]});
            let bib = options.bibliography.clone();
            let word_options = scrift_core::docx::WordOptions {
                lang: &lang,
                layout: &options.layout,
                bibliography: bib.as_ref().map(|b| (b.file.as_str(), b.style.as_str())),
                title: "",
                comments: &[],
            };
            let engine = &mut open.engine;
            let size = options.layout.font_size;
            let mut raster = |src: &str, width: f64| {
                if let Some(m) = src.strip_prefix("math-inline:") {
                    engine.math_png(m, false, size)
                } else if let Some(m) = src.strip_prefix("math-display:") {
                    engine.math_png(m, true, size)
                } else {
                    engine.rasterize(src, width)
                }
            };
            scrift_core::docx::export(&doc, &open.folder, &word_options, &mut raster)?
        } else {
            open.engine.table_pdf(&figure, &options, &lang)?
        };
        write_whole(&target, &bytes)?;
        Ok(target.display().to_string())
    })
}

/// Facts about the document's file, for File → Info.
#[derive(Serialize)]
struct FileFacts {
    path: String,
    folder: String,
    /// Bytes.
    size: u64,
    /// ISO 8601 (UTC), or empty when unknown.
    modified: String,
    /// The document is edited together through a shared folder.
    shared: bool,
}

#[tauri::command]
fn file_facts(window: Window, state: State<AppState>) -> Result<FileFacts, String> {
    with_doc(&state, &window, |doc| {
        let meta = fs::metadata(&doc.file).ok();
        let iso = scrift_core::iso_utc;
        Ok(FileFacts {
            path: doc.file.display().to_string(),
            folder: doc.base().display().to_string(),
            size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
            modified: meta
                .and_then(|m| m.modified().ok())
                .map(iso)
                .unwrap_or_default(),
            shared: collab::is_shared(&doc.file),
        })
    })
}

/// Your signature (Insert → Signature), kept with Scrift's own settings
/// on this computer, so the next one is one click. Never sent anywhere.
#[derive(Serialize, Deserialize, Default)]
struct SavedSignature {
    /// PNG or SVG, base64.
    data: String,
    /// `png`, `jpg` or `svg`.
    kind: String,
    name: String,
    role: String,
    place: String,
}

fn signature_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("signature")
}

#[tauri::command]
fn get_signature() -> Option<SavedSignature> {
    let dir = signature_dir();
    let mut s: SavedSignature = fs::read_to_string(dir.join("signature.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())?;
    let kind = match s.kind.as_str() {
        "svg" => "svg",
        "jpg" => "jpg",
        _ => "png",
    };
    let bytes = fs::read(dir.join(format!("signature.{kind}"))).ok()?;
    s.kind = kind.into();
    s.data = base64::engine::general_purpose::STANDARD.encode(bytes);
    Some(s)
}

#[tauri::command]
fn set_signature(signature: Option<SavedSignature>) -> Result<(), String> {
    let dir = signature_dir();
    let Some(mut s) = signature else {
        // Forget it.
        let _ = fs::remove_dir_all(&dir);
        return Ok(());
    };
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&s.data)
        .map_err(|e| format!("Could not read the signature: {e}"))?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("The signature picture is too large (over 8 MB)".into());
    }
    let kind = match s.kind.as_str() {
        "svg" => "svg",
        "jpg" => "jpg",
        _ => "png",
    };
    fs::create_dir_all(&dir).map_err(|e| format!("Could not save the signature: {e}"))?;
    for old in ["png", "svg", "jpg"] {
        let _ = fs::remove_file(dir.join(format!("signature.{old}")));
    }
    fs::write(dir.join(format!("signature.{kind}")), &bytes)
        .map_err(|e| format!("Could not save the signature: {e}"))?;
    s.data.clear();
    s.kind = kind.into();
    let json = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;
    fs::write(dir.join("signature.json"), json)
        .map_err(|e| format!("Could not save the signature: {e}"))
}

/// A picture of a signature chosen as a file (PNG, JPG or SVG), as base64,
/// to keep it as your signature.
#[tauri::command]
fn read_signature_file(path: String) -> Result<SavedSignature, String> {
    let p = PathBuf::from(&path);
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if !["png", "jpg", "jpeg", "svg"].contains(&ext.as_str()) {
        return Err("Choose a PNG, JPG or SVG picture of your signature".into());
    }
    let bytes = fs::read(&p).map_err(|e| format!("Could not read {path}: {e}"))?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("The picture is too large (over 8 MB)".into());
    }
    Ok(SavedSignature {
        data: base64::engine::general_purpose::STANDARD.encode(bytes),
        kind: if ext == "svg" {
            "svg".into()
        } else if ext == "png" {
            "png".into()
        } else {
            "jpg".into()
        },
        ..Default::default()
    })
}

/// A figure typeset on its own, as SVG, for the figure panel composer's
/// live preview.
#[tauri::command]
fn figure_preview(window: Window, state: State<AppState>, figure: Value) -> Result<String, String> {
    with_doc(&state, &window, |open| {
        let options = convert_options(open);
        let figure = assets::apply_crops(&figure, &open.folder);
        let lang = open.language.clone();
        let bytes = open.engine.figure_file(
            &figure,
            &options,
            &lang,
            scrift_core::export::Format::Svg,
            0,
        )?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    })
}

/// One engine for typesetting single equations (editor and dialog), shared
/// by all windows; made on first use, as it loads the fonts.
static MATH_ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// An equation as SVG, or the error message Typst gives for it.
#[tauri::command]
async fn render_math(math: String, display: bool) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = MATH_ENGINE.lock().unwrap_or_else(|e| e.into_inner());
        let engine = guard.get_or_insert_with(|| Engine::new(std::env::temp_dir()));
        engine.math_svg(&math, display, 12.0)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// An equation written in LaTeX, as Typst math for the document.
#[tauri::command]
fn latex_to_math(latex: String) -> Result<scrift_core::latex_math::Converted, String> {
    scrift_core::latex_math::to_typst(&latex)
}

/// An equation of the document as LaTeX, for the visual equation editor;
/// None if it uses something LaTeX has no counterpart for.
#[tauri::command]
fn math_to_latex(math: String) -> Option<String> {
    scrift_core::latex_math::from_typst(&math)
}

/// The document's abbreviations, and those not explained before their use.
/// The editor sends the text, so marks fit what is on screen.
#[tauri::command(async)]
fn check_abbreviations(
    paragraphs: Vec<abbreviations::Paragraph>,
    settings: abbreviations::Settings,
    language: String,
) -> abbreviations::Report {
    abbreviations::check(&paragraphs, &settings, &language)
}

// ---- Reference manager ----

#[tauri::command]
fn library_entries(
    window: Window,
    state: State<AppState>,
) -> Result<Vec<references::LibEntry>, String> {
    with_doc(&state, &window, |doc| {
        let _ = sync_bibliography(doc);
        Ok(references::entries(&doc.folder))
    })
}

/// Saves a reference; returns it as saved. The document's library and the
/// citation list update on the next typeset.
#[tauri::command]
fn save_reference(
    window: Window,
    state: State<AppState>,
    reference: scrift_core::refs::Reference,
    original: Option<String>,
) -> Result<scrift_core::refs::Reference, String> {
    with_doc(&state, &window, |doc| {
        let r = references::save_reference(&doc.folder, reference, original.as_deref())?;
        doc.dirty = true;
        Ok(r)
    })
}

#[tauri::command]
fn delete_references(
    window: Window,
    state: State<AppState>,
    keys: Vec<String>,
) -> Result<usize, String> {
    with_doc(&state, &window, |doc| {
        let n = references::delete_references(&doc.folder, &keys)?;
        doc.dirty = true;
        Ok(n)
    })
}

#[tauri::command]
fn detach_reference(
    window: Window,
    state: State<AppState>,
    key: String,
) -> Result<scrift_core::refs::Reference, String> {
    with_doc(&state, &window, |doc| {
        let r = references::detach(&doc.folder, &key)?;
        doc.dirty = true;
        Ok(r)
    })
}

/// Looks up a DOI or PubMed ID online (does not save it).
#[tauri::command]
async fn lookup_reference(input: String) -> Result<scrift_core::refs::Reference, String> {
    tauri::async_runtime::spawn_blocking(move || references::lookup(&input))
        .await
        .map_err(|e| e.to_string())?
}

/// Saves every reference in the library as .bib, .ris or Word .xml.
#[tauri::command]
fn export_references(
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<usize, String> {
    with_doc(&state, &window, |doc| {
        let _ = sync_bibliography(doc);
        references::export_file(&doc.folder, Path::new(&path))
    })
}

#[tauri::command]
fn import_reference_file(
    window: Window,
    state: State<AppState>,
    path: String,
) -> Result<references::ImportSummary, String> {
    with_doc(&state, &window, |doc| {
        let summary = references::import_file(&doc.folder, Path::new(&path))?;
        doc.dirty = true;
        Ok(summary)
    })
}

/// Comments: kept in comments.json in the document; the comment marks
/// in the text refer to them by id.
const COMMENTS_FILE: &str = "comments.json";

#[tauri::command]
fn get_comments(window: Window, state: State<AppState>) -> Result<Value, String> {
    with_doc(&state, &window, |doc| {
        Ok(fs::read_to_string(doc.folder.join(COMMENTS_FILE))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .filter(Value::is_array)
            .unwrap_or_else(|| Value::Array(vec![])))
    })
}

#[tauri::command]
fn set_comments(window: Window, state: State<AppState>, comments: Value) -> Result<(), String> {
    if !comments.is_array() {
        return Err("Comments must be a list".into());
    }
    with_doc(&state, &window, |doc| {
        let json = serde_json::to_string_pretty(&comments).map_err(|e| e.to_string())?;
        write_atomic(&doc.folder.join(COMMENTS_FILE), &json)?;
        doc.dirty = true;
        Ok(())
    })
}

/// The name of the person using this PC, for new comments.
#[tauri::command]
fn user_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "Me".into())
}

/// Opens Typst's guide to writing equations in the browser.
#[tauri::command]
fn open_math_help(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url("https://typst.app/docs/reference/math/", None::<&str>)
        .map_err(|e| format!("Could not open the browser: {e}"))
}

/// The document as a Word file.
fn word_bytes(open: &mut OpenDoc, doc: &Value) -> Result<Vec<u8>, String> {
    let settings = DocSettings::load(&open.folder);
    let layout = settings.layout.clone().unwrap_or_default().sanitized();
    let bib = sync_bibliography(open);
    let title = doc["content"]
        .as_array()
        .and_then(|b| b.iter().find(|n| n["type"] == "title"))
        .map(|t| {
            t["content"]
                .as_array()
                .map(|c| {
                    c.iter()
                        .filter_map(|x| x["text"].as_str())
                        .collect::<String>()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let folder = open.folder.clone();
    let comments: Vec<Value> = fs::read_to_string(folder.join(COMMENTS_FILE))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let options = scrift_core::docx::WordOptions {
        lang: &open.language,
        layout: &layout,
        bibliography: bib.as_ref().map(|b| (b.file.as_str(), b.style.as_str())),
        title: &title,
        comments: &comments,
    };
    let engine = &mut open.engine;
    let size = layout.font_size;
    let mut raster = |src: &str, width: f64| {
        if let Some(m) = src.strip_prefix("math-inline:") {
            engine.math_png(m, false, size)
        } else if let Some(m) = src.strip_prefix("math-display:") {
            engine.math_png(m, true, size)
        } else {
            engine.rasterize(src, width)
        }
    };
    let cropped = assets::apply_crops(doc, &folder);
    let bytes = scrift_core::docx::export(&cropped, &folder, &options, &mut raster)?;
    // The engine typeset a picture; the next preview typesets the document again.
    open.last = None;
    Ok(bytes)
}

/// Saves an editable Word copy (.docx) of the document at `path`.
#[tauri::command]
fn export_word(
    window: Window,
    state: State<AppState>,
    doc: Value,
    path: String,
) -> Result<ExportResult, String> {
    if cv::block_of(&doc).is_some() {
        return Err("A CV is exported as a PDF only".into());
    }
    let mut guard = state.docs.lock().unwrap();
    let open = guard.get_mut(window.label()).ok_or("No document is open")?;
    save_json(open, &doc)?;
    let start = Instant::now();
    let mut target = PathBuf::from(path);
    if target
        .extension()
        .map(|e| !e.eq_ignore_ascii_case("docx"))
        .unwrap_or(true)
    {
        let mut name = target.file_name().unwrap_or_default().to_os_string();
        name.push(".docx");
        target.set_file_name(name);
    }
    let bytes = word_bytes(open, &doc)?;
    // Written beside the target first, so a failed save never leaves half a file.
    let tmp = target.with_extension("docx.part");
    fs::write(&tmp, &bytes)
        .and_then(|_| fs::rename(&tmp, &target))
        .map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Could not save the Word file (is it open in Word?): {e}")
        })?;
    Ok(ExportResult {
        path: target.display().to_string(),
        millis: start.elapsed().as_millis(),
        needs_location: false,
    })
}

#[derive(Serialize)]
struct ImportResult {
    /// The new .scrift file.
    path: String,
    notes: Vec<String>,
}

/// Converts a Word document into a new .scrift file next to it (never
/// replacing a file), and returns where it went and what to know about it.
#[tauri::command]
async fn import_docx(source: String) -> Result<ImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || import_docx_blocking(&PathBuf::from(source)))
        .await
        .map_err(|e| e.to_string())?
}

fn import_docx_blocking(source: &Path) -> Result<ImportResult, String> {
    let size = fs::metadata(source)
        .map_err(|e| format!("Could not read the Word file: {e}"))?
        .len();
    if size > 500 * 1024 * 1024 {
        return Err("The Word file is too large to import (over 500 MB).".into());
    }
    let data = fs::read(source).map_err(|e| format!("Could not read the Word file: {e}"))?;
    import_beside(source, |work| {
        let mut store = |name: &str, bytes: &[u8]| assets::import_bytes(work, name, bytes);
        // Each equation is checked by typesetting it on its own.
        let mut math_engine = Engine::new(work);
        let mut check = |m: &str, display: bool| math_engine.math_svg(m, display, 11.0).is_ok();
        let imported = scrift_core::docx_import::import(&data, &mut store, &mut check)?;
        let json = serde_json::to_string_pretty(&imported.doc).map_err(|e| e.to_string())?;
        fs::write(work.join(DOC_FILE), json).map_err(|e| e.to_string())?;
        if !imported.comments.is_empty() {
            let json =
                serde_json::to_string_pretty(&imported.comments).map_err(|e| e.to_string())?;
            fs::write(work.join(COMMENTS_FILE), json).map_err(|e| e.to_string())?;
        }
        if !imported.references.is_empty() {
            references::save_own(work, &imported.references)?;
        }
        let mut layout = None;
        if let Some(title) = &imported.references_title {
            let mut l = Layout::default();
            l.references.title = title.clone();
            layout = Some(l);
        }
        let settings = DocSettings {
            language: Some(imported.language.clone()),
            citation_style: imported.citation_style.clone(),
            layout,
            ..Default::default()
        };
        settings.save(work)?;
        Ok(imported.notes)
    })
}

/// Converts a LaTeX document (a .tex file with the files beside it, or a
/// zipped project such as Overleaf's) into a new .scrift file next to it.
/// The LaTeX is only read, never run.
#[tauri::command]
async fn import_latex(source: String) -> Result<ImportResult, String> {
    tauri::async_runtime::spawn_blocking(move || import_latex_blocking(&PathBuf::from(source)))
        .await
        .map_err(|e| e.to_string())?
}

fn import_latex_blocking(source: &Path) -> Result<ImportResult, String> {
    let project = scrift_core::latex_import::Project::open(source)?;
    import_beside(source, |work| {
        let mut store = |name: &str, bytes: &[u8]| assets::import_bytes(work, name, bytes);
        let mut engine = Engine::new(work);
        let fonts = engine.font_families();
        let mut check = |m: &str, display: bool| engine.math_svg(m, display, 11.0).is_ok();
        let imported = scrift_core::latex_import::import(&project, &mut store, &mut check, &fonts)?;
        let json = serde_json::to_string_pretty(&imported.doc).map_err(|e| e.to_string())?;
        fs::write(work.join(DOC_FILE), json).map_err(|e| e.to_string())?;
        if !imported.references.is_empty() {
            references::save_own(work, &imported.references)?;
        }
        let settings = DocSettings {
            language: Some(imported.language.clone()),
            citation_style: imported.citation_style.clone(),
            layout: Some(imported.layout.clone()),
            ..Default::default()
        };
        settings.save(work)?;
        Ok(imported.notes)
    })
}

/// Makes a new .scrift file beside `source`, with its name. `fill` writes
/// the document into a folder and returns the notes about it.
fn import_beside(
    source: &Path,
    fill: impl FnOnce(&Path) -> Result<Vec<String>, String>,
) -> Result<ImportResult, String> {
    let stem = source
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Imported".into());
    let dir = source.parent().unwrap_or(Path::new("."));
    let mut target = dir.join(format!("{stem}.scrift"));
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{stem} ({n}).scrift"));
        n += 1;
    }
    let work = std::env::temp_dir().join(format!(
        "scrift-import-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let result = fill(&work).and_then(|notes| {
        package::pack(&work, &target)?;
        Ok(ImportResult {
            path: target.display().to_string(),
            notes,
        })
    });
    let _ = fs::remove_dir_all(&work);
    result
}

/// Opens a file (the exported PDF) in its default app.
#[tauri::command]
fn open_file(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .open_path(path, None::<&str>)
        .map_err(|e| format!("Could not open the file: {e}"))
}

/// Opens one of Scrift's own web pages (File → About & updates) in the
/// browser. Only these fixed addresses can be opened.
#[tauri::command]
fn open_project_page(app: AppHandle, page: String) -> Result<(), String> {
    let url = match page.as_str() {
        "home" => "https://github.com/WillyBoj/Scrift",
        "issues" => "https://github.com/WillyBoj/Scrift/issues",
        "guide" => "https://github.com/WillyBoj/Scrift/blob/main/docs/GUIDE.md",
        "releases" => "https://github.com/WillyBoj/Scrift/releases",
        "languagetool" => "https://languagetool.org",
        "privacy" => "https://github.com/WillyBoj/Scrift/blob/main/docs/PRIVACY.md",
        // The updates page of the Microsoft Store app.
        "store" => "ms-windows-store://downloadsandupdates",
        _ => return Err("Unknown page".into()),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Could not open the browser: {e}"))
}

/// The authors of the citation styles and code colouring inside Typst, for
/// the page with third-party licences.
#[tauri::command(async)]
fn bundled_credits() -> scrift_core::credits::Credits {
    scrift_core::credits::all()
}

/// Opens a link from the document (Open on the link bar) in the browser
/// or the mail program. Only web and mail addresses: nothing that could
/// start a program.
#[tauri::command]
fn open_link(app: AppHandle, url: String) -> Result<(), String> {
    let lower = url.trim().to_ascii_lowercase();
    if !(lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:"))
    {
        return Err("Only web and e-mail addresses can be opened".into());
    }
    app.opener()
        .open_url(url.trim(), None::<&str>)
        .map_err(|e| format!("Could not open the link: {e}"))
}

/// Shows a file in File Explorer.
#[tauri::command]
fn show_in_folder(app: AppHandle, path: String) -> Result<(), String> {
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|e| format!("Could not show the file: {e}"))
}

/// Opens a file the system asked Scrift to open: a second launch on
/// Windows, or a double-click in Finder on a Mac. Before the first window
/// has started it opens there; after that in its own window (or the window
/// that already has it).
fn open_system_file(app: &AppHandle, file: PathBuf) {
    let state = app.state::<AppState>();
    if !state.started.load(Ordering::SeqCst) {
        state.pending.lock().unwrap().insert("main".into(), file);
        return;
    }
    if !focus_if_open(app, &state, &file, "") {
        let _ = new_window(app, &state, Some((file, false, None)));
    }
}

/// A .scrift file named on the command line (double-click in Explorer).
fn file_argument(args: &[String], cwd: Option<&str>) -> Option<PathBuf> {
    args.iter().skip(1).find_map(|a| {
        let p = PathBuf::from(a);
        let p = if p.is_relative() {
            cwd.map(|c| Path::new(c).join(&p)).unwrap_or(p)
        } else {
            p
        };
        p.extension().is_some_and(is_document_ending).then_some(p)
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    if !store::has_webview() {
        return;
    }
    tauri::Builder::default()
        // A second launch (double-clicking another file) opens it in this
        // running Scrift, in a new window, as Word does.
        .plugin(tauri_plugin_single_instance::init(
            |app, args, cwd| match file_argument(&args, Some(&cwd)) {
                Some(file) => open_system_file(app, file),
                None => {
                    if let Some(w) = app.webview_windows().values().next() {
                        let _ = w.set_focus();
                    }
                }
            },
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .manage(r::Sessions::default())
        .setup(|app| {
            let args: Vec<String> = std::env::args().collect();
            if let Some(file) = file_argument(&args, None) {
                app.state::<AppState>()
                    .pending
                    .lock()
                    .unwrap()
                    .insert("main".into(), file);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // If a window goes away without closing its document (e.g. the
            // page crashed), still save it.
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<r::Sessions>().end(window.label());
                let state = window.state::<AppState>();
                let doc = state.docs.lock().unwrap().remove(window.label());
                if let Some(doc) = doc {
                    let _ = documents::close(doc);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            startup_file,
            latex_to_math,
            math_to_latex,
            check_abbreviations,
            cv_layout_preset,
            cv_fit,
            table_preview,
            front_page_preview,
            open_project_page,
            store::from_store,
            bundled_credits,
            open_document,
            new_document,
            open_window,
            save_now,
            close_document,
            save_as,
            recent_documents,
            forget_recent,
            convert_folder,
            compile,
            locate_click,
            versions::list_versions,
            versions::keep_version,
            versions::rename_version,
            versions::delete_version,
            versions::version_text,
            versions::save_version_as,
            versions::restore_version,
            versions::backup_info,
            versions::set_backup_settings,
            versions::back_up_now,
            spell::get_dictionary,
            spell::change_dictionary,
            import_figure,
            import_figure_bytes,
            list_assets,
            asset_thumbnail,
            refresh_asset,
            replace_asset,
            rename_asset,
            delete_asset,
            set_language,
            spell::spell_check,
            spell::spell_suggest,
            grammar::grammar_check,
            grammar::consistency_check,
            get_proofing,
            set_proofing,
            get_count_exclude,
            get_layout,
            export_word,
            import_docx,
            import_latex,
            render_math,
            open_math_help,
            get_comments,
            library_entries,
            save_reference,
            delete_references,
            detach_reference,
            lookup_reference,
            import_reference_file,
            export_references,
            set_comments,
            user_name,
            set_layout,
            layout_preset,
            resolved_styles,
            collab_status,
            collab_share,
            collab_stop,
            collab_write,
            collab_read_local,
            collab_scan,
            collab_read,
            collab_sync_assets,
            collab_leave,
            own_references,
            set_own_references,
            list_fonts,
            set_count_exclude,
            get_track_changes,
            set_track_changes,
            save_document,
            bibliography_info,
            link_bibliography,
            list_references,
            set_citation_style,
            document_path,
            export_pdf,
            open_file,
            show_in_folder,
            save_asset_copy,
            set_asset_crop,
            save_figure_as,
            save_table_as,
            file_facts,
            get_signature,
            set_signature,
            figure_preview,
            open_link,
            read_signature_file,
            r::r_info,
            r::r_choose,
            r::r_approved,
            r::r_approve,
            r::r_session,
            r::r_run,
            r::r_stop,
            r::r_install,
            r::r_files,
            r::r_data_list,
            r::r_data_add,
            r::r_data_code,
            r::r_data_remove
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Scrift")
        .run(|_app, _event| {
            if let tauri::RunEvent::Exit = _event {
                _app.state::<r::Sessions>().end_all();
            }
            // On a Mac, files double-clicked in Finder arrive as an event,
            // not on the command line.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = _event {
                for url in urls {
                    if let Ok(path) = url.to_file_path()
                        && path.extension().is_some_and(is_document_ending)
                    {
                        open_system_file(_app, path);
                    }
                }
            }
        });
}

#[cfg(test)]
mod download_tests {

    #[test]
    fn old_typedown_files_still_open() {
        // Opened from Explorer (double-click passes the path).
        let args = |p: &str| vec!["scrift".to_string(), p.to_string()];
        assert!(super::file_argument(&args("C:/docs/Paper.scrift"), None).is_some());
        assert!(super::file_argument(&args("C:/docs/Old paper.TYPEDOWN"), None).is_some());
        assert!(super::file_argument(&args("C:/docs/notes.txt"), None).is_none());
        // Save as keeps an old ending; anything else becomes .scrift.
        assert!(super::with_extension("C:/d/Old.typedown".into()).ends_with("Old.typedown"));
        assert!(super::with_extension("C:/d/New".into()).ends_with("New.scrift"));
    }

    use super::download_target;

    #[test]
    fn replaces_own_export_but_not_other_files() {
        let dir = std::env::temp_dir().join(format!("td-dl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("Paper.pdf");
        assert_eq!(download_target(&dir, "Paper", None), first);
        std::fs::write(&first, b"x").unwrap();
        // Our own earlier export is replaced
        assert_eq!(
            download_target(&dir, "Paper", Some(first.to_str().unwrap())),
            first
        );
        // Someone else's file of that name is kept
        assert_eq!(
            download_target(&dir, "Paper", None),
            dir.join("Paper (2).pdf")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
