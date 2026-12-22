//! Open documents: one `.scrift` file per window.
//!
//! While a document is open, Scrift works on an unpacked copy in the
//! user's local app data (never synced). Edits are saved to that copy at
//! once; the `.scrift` file itself is rewritten a few seconds after the
//! last change, on Ctrl+S, before export and when the window closes. If
//! Scrift crashes, the copy survives and is used the next time the file
//! is opened.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use scrift_core::{Compiled, Engine, package};
use serde::{Deserialize, Serialize};

use crate::references;

pub struct OpenDoc {
    /// The `.scrift` file.
    pub file: PathBuf,
    /// The working copy (unpacked), where the engine reads files.
    pub folder: PathBuf,
    pub engine: Engine,
    pub last: Option<Compiled>,
    pub last_source: String,
    pub saved_json: Option<String>,
    pub language: String,
    /// A second engine for image thumbnails, created on first use.
    pub thumbs: Option<Engine>,
    /// Thumbnail SVGs by image name, with the file time they were made from.
    pub thumb_cache: HashMap<String, (u64, String)>,
    pub bib: references::BibCache,
    /// The working copy has changes not yet in the `.scrift` file.
    pub dirty: bool,
    /// The file's modification time when we last read or wrote it; if it
    /// changes behind our back (OneDrive brought another PC's version), we
    /// save to a copy instead of overwriting.
    pub file_stamp: Option<u128>,
    /// Where earlier versions of it are kept (see `versions.rs`).
    pub history: Option<PathBuf>,
}

impl OpenDoc {
    /// The document `file`, unpacked in `folder`.
    pub fn in_folder(file: &Path, folder: PathBuf) -> OpenDoc {
        OpenDoc {
            file: file.to_path_buf(),
            engine: Engine::new(folder.clone()),
            folder,
            last: None,
            last_source: String::new(),
            saved_json: None,
            language: "en".into(),
            thumbs: None,
            thumb_cache: HashMap::new(),
            bib: references::BibCache::default(),
            dirty: false,
            file_stamp: stamp(file),
            history: None,
        }
    }

    pub fn name(&self) -> String {
        file_title(&self.file)
    }

    /// Where exports and other paths next to the document are relative to.
    pub fn base(&self) -> PathBuf {
        self.file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.folder.clone())
    }
}

pub fn file_title(file: &Path) -> String {
    file.file_stem()
        .and_then(|n| n.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

pub fn stamp(path: &Path) -> Option<u128> {
    let t = fs::metadata(path).and_then(|m| m.modified()).ok()?;
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis())
}

/// The same file always gets the same working folder, which is how a crash
/// copy is found again.
pub fn work_folder(file: &Path) -> PathBuf {
    let key = file
        .canonicalize()
        .unwrap_or_else(|_| file.to_path_buf())
        .display()
        .to_string()
        .to_lowercase();
    // FNV-1a: stable across runs and platforms.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    base.join("Scrift")
        .join("open")
        .join(format!("{}-{h:016x}", sanitize(&file_title(file))))
}

fn sanitize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric() || *c == '-')
        .take(24)
        .collect()
}

/// What opening found.
pub struct Opened {
    pub doc: OpenDoc,
    /// The previous session ended without saving; its work was recovered.
    pub recovered: bool,
}

/// Opens an existing `.scrift` file, or creates it if `create` is set.
pub fn open(file: &Path, create: bool) -> Result<Opened, String> {
    let folder = work_folder(file);
    let mut recovered = false;
    let mut dirty = false;

    if create {
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).map_err(|e| format!("Could not create the document: {e}"))?;
        dirty = true;
    } else {
        if !file.is_file() {
            return Err(format!("{} was not found", file.display()));
        }
        // A working copy newer than the file means Scrift stopped before
        // saving last time: keep that work.
        let copy = stamp(&folder.join("document.json"));
        let saved = stamp(file);
        if copy.is_some() && copy > saved {
            recovered = true;
            dirty = true;
        } else {
            let _ = fs::remove_dir_all(&folder);
            package::unpack(file, &folder)?;
        }
    }

    let mut doc = OpenDoc::in_folder(file, folder);
    doc.dirty = dirty;
    if create {
        // Write the file at once, so it exists where the user chose.
        save(&mut doc)?;
    }
    Ok(Opened { doc, recovered })
}

/// Result of writing the `.scrift` file.
#[derive(Serialize, Default)]
pub struct Saved {
    pub file: String,
    pub name: String,
    /// Set when the file had been changed elsewhere and a copy was saved.
    pub conflict: Option<String>,
    /// Saved, but a version or backup copy could not be made.
    pub notice: Option<String>,
}

/// Writes the working copy into the `.scrift` file if anything changed.
pub fn save(doc: &mut OpenDoc) -> Result<Saved, String> {
    let mut conflict = None;
    if doc.dirty && crate::collab::is_shared(&doc.file) {
        // Shared: everyone's edits are in the shared folder already. The
        // .scrift file is rewritten only by someone working alone, so two
        // PCs never write it at once (OneDrive would make a conflict copy).
        if !crate::collab::others_active(&doc.file) {
            package::pack(&doc.folder, &doc.file)?;
            doc.file_stamp = stamp(&doc.file);
            doc.dirty = false;
        }
        return Ok(Saved {
            file: doc.file.display().to_string(),
            name: doc.name(),
            conflict: None,
            notice: None,
        });
    }
    if doc.dirty {
        let now = stamp(&doc.file);
        if doc.file.exists() && now.is_some() && doc.file_stamp.is_some() && now != doc.file_stamp {
            // Someone else (OneDrive, another PC) changed the file since we
            // opened it. Never overwrite their version: save ours beside it.
            let copy = conflict_name(&doc.file);
            conflict = Some(format!(
                "{} was changed on another device. Your version was saved as {}.",
                doc.name(),
                file_title(&copy)
            ));
            doc.file = copy;
        }
        package::pack(&doc.folder, &doc.file)?;
        doc.file_stamp = stamp(&doc.file);
        doc.dirty = false;
    }
    Ok(Saved {
        file: doc.file.display().to_string(),
        name: doc.name(),
        conflict,
        notice: None,
    })
}

fn conflict_name(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(Path::new("."));
    let stem = file_title(file);
    let when = chrono_like_now();
    let mut n = 1;
    loop {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!(" {n}")
        };
        // Same ending as the document (.scrift, or .typedown for older ones).
        let ending = file
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_else(|| "scrift".into());
        let candidate = parent.join(format!("{stem} (my version {when}{suffix}).{ending}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

/// "2026-12-02 14.05" (UTC), without pulling in a date library.
fn chrono_like_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0) as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // Civil date from days since 1970 (Howard Hinnant's algorithm), UTC.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}.{:02}",
        rem / 3600,
        (rem % 3600) / 60
    )
}

/// Saves and removes the working copy after a clean close.
pub fn close(mut doc: OpenDoc) -> Result<Saved, String> {
    let mut saved = save(&mut doc)?;
    saved.notice = crate::versions::after_save(&mut doc, true);
    let folder = doc.folder.clone();
    drop(doc);
    let _ = fs::remove_dir_all(folder);
    Ok(saved)
}

// ---- Recent documents ----

#[derive(Serialize, Deserialize, Clone)]
pub struct RecentDoc {
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub folder: String,
    #[serde(skip_deserializing, default)]
    pub exists: bool,
}

fn recent_file() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("recent.json")
}

pub fn recent() -> Vec<RecentDoc> {
    let list: Vec<RecentDoc> = fs::read_to_string(recent_file())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    list.into_iter()
        .map(|mut r| {
            r.exists = Path::new(&r.path).is_file();
            r
        })
        .collect()
}

pub fn add_recent(file: &Path) {
    let path = file.display().to_string();
    let mut list: VecDeque<RecentDoc> = recent().into_iter().filter(|r| r.path != path).collect();
    list.push_front(RecentDoc {
        name: file_title(file),
        folder: file
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        path,
        exists: true,
    });
    list.truncate(15);
    let target = recent_file();
    if let Some(dir) = target.parent() {
        let _ = fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(target, json);
    }
}

pub fn remove_recent(path: &str) {
    let list: Vec<RecentDoc> = recent().into_iter().filter(|r| r.path != path).collect();
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(recent_file(), json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_edit_save_reopen_and_conflict() {
        let dir = std::env::temp_dir().join(format!("scrift-docs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("Paper.scrift");

        let mut doc = open(&file, true).unwrap().doc;
        assert!(file.is_file(), "new documents exist on disk at once");
        fs::write(doc.folder.join("document.json"), r#"{"v":1}"#).unwrap();
        doc.dirty = true;
        save(&mut doc).unwrap();
        close(doc).unwrap();

        let opened = open(&file, false).unwrap();
        assert!(!opened.recovered);
        let doc = opened.doc;
        assert_eq!(
            fs::read_to_string(doc.folder.join("document.json")).unwrap(),
            r#"{"v":1}"#
        );

        // Crash: the working copy has newer work than the file.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(doc.folder.join("document.json"), r#"{"v":2}"#).unwrap();
        drop(doc);
        let opened = open(&file, false).unwrap();
        assert!(opened.recovered);
        let mut doc = opened.doc;
        assert_eq!(
            fs::read_to_string(doc.folder.join("document.json")).unwrap(),
            r#"{"v":2}"#
        );

        // Another device replaces the file meanwhile: our save goes to a copy.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::write(&file, b"from the other PC").unwrap();
        let saved = save(&mut doc).unwrap();
        assert!(saved.conflict.is_some());
        assert!(saved.name.starts_with("Paper (my version "));
        assert_eq!(fs::read(&file).unwrap(), b"from the other PC");
        assert!(package::is_scrift(Path::new(&saved.file)));
        close(doc).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }
}
