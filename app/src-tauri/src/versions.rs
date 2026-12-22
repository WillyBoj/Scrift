//! Earlier versions of the open document, and backup copies.
//!
//! Versions are kept by Scrift itself (`scrift_core::history`) in the
//! user's local app data. Backup copies are ordinary files in a folder the
//! user chooses, as Scrift, PDF or Word, made only when switched on.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use scrift_core::history::{self, History, Kind, Version};
use scrift_core::{Engine, package};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{Manager, State, Window};

use crate::documents::{self, OpenDoc};
use crate::{AppState, DOC_FILE, DocInfo, DocSettings, doc_info, with_doc, write_whole};

/// Scrift keeps a version by itself at most this often (seconds).
const AUTO_EVERY: i64 = 10 * 60;
const HOUR: i64 = 3600;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn history_root() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("history")
}

/// What is known about a document's backup copies (and where it was last),
/// kept with its versions.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    file: String,
    fingerprint: String,
    runs: Vec<Run>,
    /// Why the last backup failed; empty when it went well.
    problem: String,
}

/// The files made by one backup.
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Run {
    at: i64,
    files: Vec<String>,
}

impl Record {
    fn load(dir: &Path) -> Record {
        fs::read_to_string(dir.join("backups.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self, dir: &Path) {
        let _ = fs::create_dir_all(dir);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(dir.join("backups.json"), json);
        }
    }
}

/// Finds the document's versions. The document carries the name of its
/// history, so it is found again after the file is moved or renamed; a copy
/// of a file that is still there gets a history of its own.
pub fn attach(doc: &mut OpenDoc) {
    attach_in(doc, &history_root());
}

fn attach_in(doc: &mut OpenDoc, root: &Path) {
    let own = documents::work_folder(&doc.file)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "document".into());
    let mut settings = DocSettings::load(&doc.folder);
    let here = doc.file.display().to_string();
    // The name comes from the file, so only plain ones are used.
    let plain = |id: &String| {
        !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let id = settings
        .history_id
        .clone()
        .filter(plain)
        .filter(|id| {
            let before = Record::load(&root.join(id)).file;
            let before = Path::new(&before);
            crate::same_file(before, &doc.file) || !before.is_file()
        })
        .unwrap_or(own);
    let dir = root.join(&id);
    let mut record = Record::load(&dir);
    if record.file != here {
        record.file = here;
        record.save(&dir);
    }
    if settings.history_id.as_ref() != Some(&id) {
        // Written into the .scrift file with the next real change.
        settings.history_id = Some(id);
        let _ = settings.save(&doc.folder);
    }
    doc.history = Some(dir);
}

fn history(doc: &OpenDoc) -> Result<History, String> {
    doc.history
        .as_ref()
        .map(History::at)
        .ok_or_else(|| "This document has no version history".into())
}

/// Keeps the document as it was opened, before anything is changed.
pub fn opened(doc: &OpenDoc) {
    if let Ok(h) = history(doc) {
        let _ = h.keep(&doc.folder, Kind::Auto, "", now());
    }
}

/// After the document was saved: keeps a version and makes a backup copy
/// when it is time. Returns what went wrong, if anything; saving itself has
/// succeeded.
pub fn after_save(doc: &mut OpenDoc, closing: bool) -> Option<String> {
    let h = history(doc).ok()?;
    let t = now();
    let due = h.list().last().is_none_or(|v| t - v.at >= AUTO_EVERY);
    let mut problem = None;
    if closing || due {
        problem = h.keep(&doc.folder, Kind::Auto, "", t).err();
    }
    let settings = BackupSettings::load();
    if settings.on {
        let dir = doc.history.clone()?;
        let record = Record::load(&dir);
        if settings.is_due(&record, t, closing)
            && record.fingerprint != history::fingerprint(&doc.folder)
            && let Err(e) = back_up(doc, &settings, t)
        {
            problem = Some(e);
        }
    }
    problem
}

// ---- Backup copies ----

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    pub on: bool,
    /// `scrift`, `pdf` and `docx`; one or more.
    pub formats: Vec<String>,
    pub folder: String,
    /// `close`: each time a document is closed; `hour`; `day`.
    pub when: String,
    /// Backups kept of each document; 0: all of them.
    pub keep: usize,
}

impl Default for BackupSettings {
    fn default() -> Self {
        let documents = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(std::env::temp_dir);
        BackupSettings {
            on: false,
            formats: vec!["scrift".into()],
            folder: documents.join("Scrift backups").display().to_string(),
            when: "close".into(),
            keep: 10,
        }
    }
}

fn settings_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("backups.json")
}

impl BackupSettings {
    fn load() -> Self {
        fs::read_to_string(settings_file())
            .ok()
            .and_then(|s| serde_json::from_str::<BackupSettings>(&s).ok())
            .unwrap_or_default()
            .checked()
    }

    fn checked(mut self) -> Self {
        let known = ["scrift", "pdf", "docx"];
        self.formats = known
            .iter()
            .filter(|k| self.formats.iter().any(|f| f == *k))
            .map(|k| k.to_string())
            .collect();
        if self.formats.is_empty() {
            self.formats = vec!["scrift".into()];
        }
        if !["close", "hour", "day"].contains(&self.when.as_str()) {
            self.when = "close".into();
        }
        if self.folder.trim().is_empty() {
            self.folder = BackupSettings::default().folder;
        }
        self.keep = self.keep.min(1000);
        self
    }

    fn is_due(&self, record: &Record, t: i64, closing: bool) -> bool {
        let since = record.runs.last().map_or(i64::MAX, |r| t - r.at);
        match self.when.as_str() {
            "hour" => closing || since >= HOUR,
            "day" => closing || since >= 24 * HOUR,
            _ => closing,
        }
    }
}

/// Makes a backup copy now, in every chosen format, and clears out this
/// document's oldest ones. Only files made here are ever deleted.
fn back_up(doc: &mut OpenDoc, settings: &BackupSettings, t: i64) -> Result<Vec<String>, String> {
    let dir = doc
        .history
        .clone()
        .ok_or("This document has no version history")?;
    let mut record = Record::load(&dir);
    let result = write_copies(doc, settings, t);
    match &result {
        Ok(files) => {
            // Once a day: today's copy takes the place of the one from
            // earlier today.
            let mut old = Vec::new();
            let day = |t: i64| {
                scrift_core::local_time(t)
                    .chars()
                    .take(10)
                    .collect::<String>()
            };
            if settings.when == "day" && record.runs.last().is_some_and(|r| day(r.at) == day(t)) {
                old.extend(record.runs.pop());
            }
            record.runs.push(Run {
                at: t,
                files: files.clone(),
            });
            if settings.keep > 0 && record.runs.len() > settings.keep {
                let extra = record.runs.len() - settings.keep;
                old.extend(record.runs.drain(..extra));
            }
            for f in old.iter().flat_map(|r| &r.files) {
                if !files.contains(f) {
                    let _ = fs::remove_file(f);
                }
            }
            record.fingerprint = history::fingerprint(&doc.folder);
            record.problem = String::new();
        }
        Err(e) => record.problem = e.clone(),
    }
    record.save(&dir);
    result
}

fn write_copies(
    doc: &mut OpenDoc,
    settings: &BackupSettings,
    t: i64,
) -> Result<Vec<String>, String> {
    let folder = Path::new(&settings.folder).join(doc.name());
    fs::create_dir_all(&folder).map_err(|e| {
        format!(
            "No backup was made: could not use the folder {}: {e}",
            folder.display()
        )
    })?;
    let is_cv = saved_text(&doc.folder).is_ok_and(|d| scrift_core::cv::block_of(&d).is_some());
    let mut files = Vec::new();
    for format in &settings.formats {
        // A CV has no Word copy: a PDF instead, unless there is one already.
        let format = match format.as_str() {
            "docx" if is_cv && settings.formats.iter().any(|f| f == "pdf") => continue,
            "docx" if is_cv => "pdf",
            f => f,
        };
        let name = format!("{} {}", doc.name(), scrift_core::local_time(t));
        let mut target = folder.join(format!("{name}.{format}"));
        let mut n = 2;
        while target.exists() {
            target = folder.join(format!("{name} ({n}).{format}"));
            n += 1;
        }
        write_copy(doc, format, &target).map_err(|e| format!("No backup was made: {e}"))?;
        files.push(target.display().to_string());
    }
    Ok(files)
}

fn saved_text(folder: &Path) -> Result<Value, String> {
    fs::read_to_string(folder.join(DOC_FILE))
        .map_err(|e| e.to_string())
        .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
        .map_err(|e| format!("Could not read the document: {e}"))
}

/// Writes the document, as last saved in its working copy, to a file.
fn write_copy(doc: &mut OpenDoc, format: &str, target: &Path) -> Result<(), String> {
    match format {
        "pdf" => {
            let text = saved_text(&doc.folder)?;
            write_whole(target, &crate::pdf_bytes(doc, &text)?)
        }
        "docx" => {
            let text = saved_text(&doc.folder)?;
            write_whole(target, &crate::word_bytes(doc, &text)?)
        }
        "scrift" => package::pack(&doc.folder, target),
        _ => Err("Unknown file type".into()),
    }
}

#[derive(Serialize)]
pub struct BackupInfo {
    settings: BackupSettings,
    /// When this document was last backed up (seconds since 1970).
    last: Option<i64>,
    /// The folder with this document's copies, once there are any.
    folder: Option<String>,
    problem: String,
}

#[tauri::command]
pub fn backup_info(window: Window, state: State<AppState>) -> Result<BackupInfo, String> {
    with_doc(&state, &window, |doc| {
        let record = doc.history.as_deref().map(Record::load).unwrap_or_default();
        let run = record.runs.last();
        Ok(BackupInfo {
            settings: BackupSettings::load(),
            last: run.map(|r| r.at),
            folder: run
                .and_then(|r| r.files.first())
                .and_then(|f| Path::new(f).parent())
                .filter(|p| p.is_dir())
                .map(|p| p.display().to_string()),
            problem: record.problem,
        })
    })
}

#[tauri::command]
pub fn set_backup_settings(settings: BackupSettings) -> Result<BackupSettings, String> {
    let settings = settings.checked();
    let file = settings_file();
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    write_whole(&file, json.as_bytes())?;
    Ok(settings)
}

/// Makes a backup copy now, whatever the schedule. Returns the files.
#[tauri::command(async)]
pub fn back_up_now(window: Window, state: State<AppState>) -> Result<Vec<String>, String> {
    with_doc(&state, &window, |doc| {
        back_up(doc, &BackupSettings::load(), now())
    })
}

// ---- Versions ----

#[derive(Serialize)]
pub struct VersionList {
    versions: Vec<Version>,
    /// Edited together with others: versions can be looked at and saved as
    /// files, but not restored over everyone's text.
    shared: bool,
}

#[tauri::command]
pub fn list_versions(window: Window, state: State<AppState>) -> Result<VersionList, String> {
    with_doc(&state, &window, |doc| {
        Ok(VersionList {
            versions: history(doc)?.list(),
            shared: crate::collab::is_shared(&doc.file),
        })
    })
}

/// Keeps the document as it is now, under a name.
#[tauri::command]
pub fn keep_version(window: Window, state: State<AppState>, name: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| {
        history(doc)?
            .keep(&doc.folder, Kind::Named, &name, now())?
            .map(|_| ())
            .ok_or_else(|| "There is nothing to keep yet".into())
    })
}

#[tauri::command]
pub fn rename_version(
    window: Window,
    state: State<AppState>,
    id: String,
    name: String,
) -> Result<(), String> {
    with_doc(&state, &window, |doc| history(doc)?.rename(&id, &name))
}

#[tauri::command]
pub fn delete_version(window: Window, state: State<AppState>, id: String) -> Result<(), String> {
    with_doc(&state, &window, |doc| history(doc)?.delete(&id))
}

/// The text of a version, to show what changed since.
#[tauri::command]
pub fn version_text(window: Window, state: State<AppState>, id: String) -> Result<Value, String> {
    with_doc(&state, &window, |doc| history(doc)?.document(&id))
}

/// A folder for a version while it is being read, removed afterwards.
struct Scratch(PathBuf);

impl Scratch {
    fn new(doc: &OpenDoc) -> Scratch {
        let mut name = doc.folder.file_name().unwrap_or_default().to_os_string();
        name.push("-version");
        let dir = doc.folder.with_file_name(name);
        let _ = fs::remove_dir_all(&dir);
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Saves a version as a file of its own: Scrift, PDF or Word.
#[tauri::command(async)]
pub fn save_version_as(
    window: Window,
    state: State<AppState>,
    id: String,
    path: String,
    format: String,
) -> Result<String, String> {
    let target = crate::with_ending(path, &format, &[]);
    with_doc(&state, &window, |doc| {
        if crate::same_file(&target, &doc.file) {
            return Err("Choose another name: this would replace the document that is open".into());
        }
        let scratch = Scratch::new(doc);
        history(doc)?.unpack(&id, &scratch.0)?;
        let mut version = OpenDoc::in_folder(&doc.file, scratch.0.clone());
        version.language = crate::language_of(&scratch.0);
        write_copy(&mut version, &format, &target)?;
        Ok(target.display().to_string())
    })
}

/// Brings an earlier version back. The text as it was just before is kept
/// as a version first, so restoring can be undone the same way.
#[tauri::command(async)]
pub fn restore_version(
    window: Window,
    state: State<AppState>,
    id: String,
) -> Result<DocInfo, String> {
    with_doc(&state, &window, |doc| {
        if crate::collab::is_shared(&doc.file) {
            return Err("This document is shared. Save the version as a file instead, or stop sharing first.".into());
        }
        restore(doc, &id)?;
        // R still holds the data of the text that was replaced.
        window.state::<crate::r::Sessions>().end(window.label());
        doc_info(doc, false)
    })
}

fn restore(doc: &mut OpenDoc, id: &str) -> Result<(), String> {
    let h = history(doc)?;
    let scratch = Scratch::new(doc);
    h.unpack(id, &scratch.0)?;
    // Only a version that can be read replaces anything.
    saved_text(&scratch.0)?;
    h.keep(&doc.folder, Kind::Restore, "", now())?;

    // Where this document lives stays as it is now.
    let current = DocSettings::load(&doc.folder);
    let mut settings = DocSettings::load(&scratch.0);
    settings.history_id = current.history_id;
    settings.export_path = current.export_path;
    settings.last_download = current.last_download;
    settings.save(&scratch.0)?;

    let failed = |e: std::io::Error| format!("Could not restore the version: {e}");
    for entry in package::PACKED {
        let (from, to) = (scratch.0.join(entry), doc.folder.join(entry));
        if to.is_dir() {
            fs::remove_dir_all(&to).map_err(failed)?;
        } else if to.exists() {
            fs::remove_file(&to).map_err(failed)?;
        }
        if from.exists() {
            fs::rename(&from, &to).map_err(failed)?;
        }
    }
    doc.engine = Engine::new(doc.folder.clone());
    doc.last = None;
    doc.last_source.clear();
    doc.saved_json = None;
    doc.thumbs = None;
    doc.thumb_cache.clear();
    doc.bib = Default::default();
    doc.dirty = true;
    documents::save(doc)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn text(s: &str) -> String {
        json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": s}]}]}).to_string()
    }

    fn setup(name: &str) -> (PathBuf, OpenDoc) {
        let dir = std::env::temp_dir().join(format!("scrift-ver-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut doc = documents::open(&dir.join("Paper.scrift"), true)
            .unwrap()
            .doc;
        attach_in(&mut doc, &dir.join("history"));
        (dir, doc)
    }

    fn write(doc: &mut OpenDoc, s: &str) {
        fs::write(doc.folder.join(DOC_FILE), text(s)).unwrap();
        doc.dirty = true;
        documents::save(doc).unwrap();
    }

    #[test]
    fn restoring_brings_the_text_back_and_can_be_undone() {
        let (dir, mut doc) = setup("restore");
        write(&mut doc, "first");
        opened(&doc);
        let first = history(&doc).unwrap().list()[0].id.clone();
        write(&mut doc, "second");
        fs::create_dir_all(doc.folder.join("assets")).unwrap();
        fs::write(doc.folder.join("assets/new.png"), b"x").unwrap();
        restore(&mut doc, &first).unwrap();
        assert_eq!(
            fs::read_to_string(doc.folder.join(DOC_FILE)).unwrap(),
            text("first")
        );
        assert!(!doc.folder.join("assets/new.png").exists());
        let before = history(&doc).unwrap().list().pop().unwrap();
        assert_eq!(before.kind, Kind::Restore);
        restore(&mut doc, &before.id).unwrap();
        assert_eq!(
            fs::read_to_string(doc.folder.join(DOC_FILE)).unwrap(),
            text("second")
        );
        assert!(doc.folder.join("assets/new.png").exists());
        // The .scrift file has it too.
        package::unpack(&doc.file, &dir.join("check")).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join("check").join(DOC_FILE)).unwrap(),
            text("second")
        );
        documents::close(doc).unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn history_follows_a_moved_file_but_not_a_copy() {
        let (dir, mut doc) = setup("move");
        let root = dir.join("history");
        write(&mut doc, "text");
        let (file, home) = (doc.file.clone(), doc.history.clone());
        documents::close(doc).unwrap();

        let copy = dir.join("Copy.scrift");
        fs::copy(&file, &copy).unwrap();
        let mut doc = documents::open(&copy, false).unwrap().doc;
        attach_in(&mut doc, &root);
        assert_ne!(doc.history, home);
        documents::close(doc).unwrap();

        let moved = dir.join("Moved.scrift");
        fs::rename(&file, &moved).unwrap();
        let mut doc = documents::open(&moved, false).unwrap().doc;
        attach_in(&mut doc, &root);
        assert_eq!(doc.history, home);
        documents::close(doc).unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn backups_in_every_format_and_only_the_newest_kept() {
        let (dir, mut doc) = setup("backup");
        write(&mut doc, "Some text");
        let folder = dir.join("copies");
        let settings = BackupSettings {
            on: true,
            formats: vec!["docx".into(), "scrift".into(), "pdf".into(), "exe".into()],
            folder: folder.display().to_string(),
            when: "close".into(),
            keep: 2,
        }
        .checked();
        assert_eq!(settings.formats, ["scrift", "pdf", "docx"]);
        fs::create_dir_all(folder.join("Paper")).unwrap();
        let mine = folder.join("Paper/Paper notes.pdf");
        fs::write(&mine, b"mine").unwrap();
        let first = back_up(&mut doc, &settings, 1_000_000).unwrap();
        assert_eq!(first.len(), 3);
        assert!(package::is_scrift(Path::new(&first[0])));
        assert!(fs::read(&first[1]).unwrap().starts_with(b"%PDF"));
        assert!(fs::read(&first[2]).unwrap().starts_with(b"PK"));
        back_up(&mut doc, &settings, 1_100_000).unwrap();
        let last = back_up(&mut doc, &settings, 1_200_000).unwrap();
        assert!(first.iter().all(|f| !Path::new(f).exists()));
        assert!(last.iter().all(|f| Path::new(f).exists()));
        assert!(mine.exists(), "other files in the folder are left alone");
        assert_eq!(fs::read_dir(folder.join("Paper")).unwrap().count(), 7);

        // Once a day: the later copy replaces the one from the same day.
        let daily = BackupSettings {
            when: "day".into(),
            formats: vec!["pdf".into()],
            ..settings.clone()
        };
        let a = back_up(&mut doc, &daily, 2_000_000).unwrap();
        let b = back_up(&mut doc, &daily, 2_000_060).unwrap();
        assert!(!Path::new(&a[0]).exists() && Path::new(&b[0]).exists());

        // A folder that can't be used is reported, not fatal.
        fs::write(dir.join("a-file"), b"").unwrap();
        let bad = BackupSettings {
            folder: dir.join("a-file").display().to_string(),
            ..settings
        };
        assert!(back_up(&mut doc, &bad, 3_000_000).is_err());
        assert!(
            !Record::load(doc.history.as_ref().unwrap())
                .problem
                .is_empty()
        );
        documents::close(doc).unwrap();
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn backups_are_made_when_they_are_due() {
        let made = |when: &str| BackupSettings {
            when: when.into(),
            ..BackupSettings::default()
        };
        let record = Record {
            runs: vec![Run {
                at: 1000,
                files: vec![],
            }],
            ..Record::default()
        };
        assert!(!made("close").is_due(&record, 1_000_000, false));
        assert!(made("close").is_due(&record, 1001, true));
        assert!(!made("hour").is_due(&record, 1000 + 60, false));
        assert!(made("hour").is_due(&record, 1000 + HOUR, false));
        assert!(!made("day").is_due(&record, 1000 + HOUR, false));
        assert!(made("day").is_due(&Record::default(), 5, false));
    }
}
