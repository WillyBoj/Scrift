//! Editing together through OneDrive (M5c).
//!
//! A shared document has a folder next to it, `<name>.scrift-shared`. Each
//! person (each PC) writes only its own files there, so OneDrive never sees
//! two people write the same file and never makes conflict copies:
//!
//! - `changes-<key>.yjs`: that person's copy of the document as a Yjs state.
//!   Yjs states merge in any order, so reading everyone's file and merging
//!   gives the same document on every PC.
//! - `presence-<key>.json`: who it is, where they last edited, and when.
//! - `assets/`: the figures, copied both ways.
//!
//! The `.scrift` file itself is only rewritten when nobody else has the
//! document open, for the same reason.
//!
//! Sharing belongs to the document: `shared.json` inside the `.scrift` file
//! says it is shared, so whoever opens it joins, even if OneDrive has not
//! delivered the shared folder yet (it is made, and OneDrive merges it with
//! the others' copy). Stopping writes `stopped.json` into the shared folder,
//! so everyone who has it open sees it within seconds.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use scrift_core::assets::ASSETS_DIR;
use serde::Serialize;
use serde_json::Value;

/// The Yjs state inside the working copy (and so inside the .scrift file).
pub const STATE_FILE: &str = "collab.yjs";
/// Inside the working copy (and so the .scrift file): the document is shared.
pub const SHARED_FILE: &str = "shared.json";
/// In the shared folder: someone stopped sharing the document.
const STOPPED_FILE: &str = "stopped.json";
/// Someone whose presence file is older than this has left.
const ACTIVE: Duration = Duration::from_secs(150);

/// The shared folder of a document (whether or not it exists). Documents
/// shared before the app was renamed keep their `.typedown-shared` folder.
pub fn shared_dir(file: &Path) -> PathBuf {
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Document");
    let dir = file.with_file_name(format!("{stem}.scrift-shared"));
    let old = file.with_file_name(format!("{stem}.typedown-shared"));
    if !dir.is_dir() && old.is_dir() {
        old
    } else {
        dir
    }
}

/// Whether the document is being edited together right now.
pub fn is_shared(file: &Path) -> bool {
    shared_dir(file).is_dir() && !stopped(file)
}

/// Someone stopped sharing: (their name, when).
fn stopped(file: &Path) -> bool {
    shared_dir(file).join(STOPPED_FILE).is_file()
}

/// Whether the document itself says it is shared.
fn marked(folder: &Path) -> bool {
    fs::read_to_string(folder.join(SHARED_FILE))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .is_some_and(|v| v["shared"].as_bool() == Some(true))
}

fn mark(folder: &Path, shared: bool) -> Result<(), String> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let v = serde_json::json!({"shared": shared, "since": since});
    write_atomic(&folder.join(SHARED_FILE), v.to_string().as_bytes())
}

fn make_folder(file: &Path) -> Result<(), String> {
    let dir = shared_dir(file);
    fs::create_dir_all(dir.join(ASSETS_DIR))
        .map_err(|e| format!("Could not make the shared folder: {e}"))?;
    let readme = dir.join("README.txt");
    if !readme.exists() {
        let _ = fs::write(
            readme,
            "This folder lets several people edit the Scrift document next to it at the same time.\n\
             Keep it in the same OneDrive folder as the document and do not change or delete its files.\n",
        );
    }
    Ok(())
}

/// This PC's own key, made once and kept with the app's settings.
pub fn my_key() -> String {
    let path = dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join("client-key");
    if let Ok(k) = fs::read_to_string(&path) {
        let k = k.trim();
        if k.len() >= 8 && k.chars().all(|c| c.is_ascii_alphanumeric()) {
            return k.to_string();
        }
    }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    SystemTime::now().hash(&mut h);
    std::process::id().hash(&mut h);
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_default()
        .hash(&mut h);
    let key = format!("{:016x}", h.finish());
    let _ = fs::create_dir_all(path.parent().unwrap());
    let _ = fs::write(&path, &key);
    key
}

/// Whether someone else has had the document open in the last few minutes.
pub fn others_active(file: &Path) -> bool {
    let dir = shared_dir(file);
    let mine = format!("presence-{}.json", my_key());
    let Ok(list) = fs::read_dir(&dir) else {
        return false;
    };
    list.flatten().any(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        name.starts_with("presence-")
            && name.ends_with(".json")
            && name != mine
            && age(&e.path()).is_some_and(|a| a < ACTIVE)
    })
}

fn age(path: &Path) -> Option<Duration> {
    let modified = fs::metadata(path).ok()?.modified().ok()?;
    SystemTime::now()
        .duration_since(modified)
        .ok()
        .or(Some(Duration::ZERO))
}

fn stamp(path: &Path) -> u128 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Writes a file so a reader (or OneDrive) never sees half of it.
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

#[derive(Serialize)]
pub struct Status {
    pub shared: bool,
    pub folder: String,
    pub key: String,
    /// The document's own mark changed (the .scrift file should be saved).
    pub marked_changed: bool,
    /// Who stopped sharing, if someone did.
    pub stopped_by: Option<String>,
}

/// Whether the document is shared, keeping the document's own mark and the
/// shared folder in step: a document marked shared whose folder hasn't
/// arrived gets it; one found shared through its folder is marked; one
/// whose sharing was stopped is no longer marked.
pub fn status(file: &Path, folder: &Path) -> Status {
    let mut changed = false;
    let is_stopped = stopped(file);
    let is_marked = marked(folder);
    if is_marked && !is_stopped && !shared_dir(file).is_dir() {
        let _ = make_folder(file);
    }
    let shared = is_shared(file);
    if shared != is_marked && mark(folder, shared).is_ok() {
        changed = true;
    }
    let stopped_by = is_stopped.then(|| {
        fs::read_to_string(shared_dir(file).join(STOPPED_FILE))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v["by"].as_str().map(str::to_string))
            .unwrap_or_else(|| "A co-author".into())
    });
    Status {
        shared,
        folder: shared_dir(file).display().to_string(),
        key: my_key(),
        marked_changed: changed,
        stopped_by,
    }
}

/// Starts sharing: makes the shared folder and marks the document.
pub fn share(file: &Path, folder: &Path) -> Result<Status, String> {
    make_folder(file)?;
    let _ = fs::remove_file(shared_dir(file).join(STOPPED_FILE));
    mark(folder, true)?;
    let mut s = status(file, folder);
    s.marked_changed = true;
    Ok(s)
}

/// Stops sharing for everyone: the document is a normal one again. The
/// others see it at their next look at the shared folder.
pub fn stop(file: &Path, folder: &Path, by: &str) -> Result<(), String> {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let v = serde_json::json!({"by": by, "time": since});
    if shared_dir(file).is_dir() {
        write_atomic(
            &shared_dir(file).join(STOPPED_FILE),
            v.to_string().as_bytes(),
        )?;
    }
    leave(file);
    mark(folder, false)
}

pub fn decode(data: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(data)
        .map_err(|e| format!("Bad data: {e}"))
}

pub fn encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Saves this PC's Yjs state: in the shared folder for the others, and in
/// the working copy for the .scrift file.
pub fn write_state(file: &Path, folder: &Path, data: &str) -> Result<(), String> {
    let bytes = decode(data)?;
    write_atomic(&folder.join(STATE_FILE), &bytes)?;
    if is_shared(file) {
        write_atomic(
            &shared_dir(file).join(format!("changes-{}.yjs", my_key())),
            &bytes,
        )?;
    }
    Ok(())
}

pub fn read_local_state(folder: &Path) -> Option<String> {
    fs::read(folder.join(STATE_FILE)).ok().map(|b| encode(&b))
}

#[derive(Serialize)]
pub struct ChangeFile {
    pub name: String,
    pub stamp: u128,
}

#[derive(Serialize)]
pub struct Scan {
    /// The others' change files, with their times (read the new ones).
    pub changes: Vec<ChangeFile>,
    /// The others who are here now (their presence files).
    pub people: Vec<Value>,
    /// Someone stopped sharing the document.
    pub stopped: bool,
}

/// Writes this PC's presence and lists the others' files.
pub fn scan(file: &Path, presence: &Value) -> Result<Scan, String> {
    let dir = shared_dir(file);
    let key = my_key();
    let mut me = presence.clone();
    me["key"] = Value::from(key.clone());
    me["time"] = Value::from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    );
    write_atomic(
        &dir.join(format!("presence-{key}.json")),
        me.to_string().as_bytes(),
    )?;
    let mut out = Scan {
        changes: vec![],
        people: vec![],
        stopped: stopped(file),
    };
    if out.stopped {
        return Ok(out);
    }
    for e in fs::read_dir(&dir)
        .map_err(|e| format!("Could not read the shared folder: {e}"))?
        .flatten()
    {
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with(".tmp") || name.contains(&key) || name == STOPPED_FILE {
            continue;
        }
        if name.starts_with("changes-") && name.ends_with(".yjs") {
            out.changes.push(ChangeFile {
                stamp: stamp(&e.path()),
                name,
            });
        } else if name.starts_with("presence-")
            && name.ends_with(".json")
            && age(&e.path()).is_some_and(|a| a < ACTIVE)
            && let Some(v) = fs::read_to_string(e.path())
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        {
            out.people.push(v);
        }
    }
    Ok(out)
}

/// This PC leaves the document: its presence file goes, so the others
/// know at once (and may save the .scrift file again).
pub fn leave(file: &Path) {
    let _ = fs::remove_file(shared_dir(file).join(format!("presence-{}.json", my_key())));
}

/// Reads another person's change file.
pub fn read_change(file: &Path, name: &str) -> Result<String, String> {
    if !(name.starts_with("changes-") && name.ends_with(".yjs"))
        || name.contains(['/', '\\'])
        || name.contains("..")
    {
        return Err("Not a change file".into());
    }
    fs::read(shared_dir(file).join(name))
        .map(|b| encode(&b))
        .map_err(|e| format!("Could not read {name}: {e}"))
}

/// Copies figures, and datasets attached for R, both ways between the
/// working copy and the shared folder; the newer file wins. Returns the
/// figures that arrived here.
pub fn sync_assets(file: &Path, folder: &Path) -> Result<Vec<String>, String> {
    let data = crate::r::DATA_DIR;
    if shared_dir(file).join(data).is_dir() || folder.join(data).is_dir() {
        sync_folder(file, folder, data)?;
    }
    sync_folder(file, folder, ASSETS_DIR)
}

fn sync_folder(file: &Path, folder: &Path, name: &str) -> Result<Vec<String>, String> {
    let shared = shared_dir(file).join(name);
    let local = folder.join(name);
    fs::create_dir_all(&shared).map_err(|e| e.to_string())?;
    fs::create_dir_all(&local).map_err(|e| e.to_string())?;
    let files = |d: &Path| -> Vec<String> {
        fs::read_dir(d)
            .map(|r| {
                r.flatten()
                    .filter(|e| e.path().is_file())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .filter(|n| !n.ends_with(".tmp"))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut arrived = vec![];
    for name in files(&local) {
        let (a, b) = (local.join(&name), shared.join(&name));
        if !b.exists() || stamp(&a) > stamp(&b) + 2000 {
            let bytes = fs::read(&a).map_err(|e| e.to_string())?;
            write_atomic(&b, &bytes)?;
        }
    }
    for name in files(&shared) {
        let (a, b) = (shared.join(&name), local.join(&name));
        if !b.exists() || stamp(&a) > stamp(&b) + 2000 {
            let bytes = fs::read(&a).map_err(|e| e.to_string())?;
            write_atomic(&b, &bytes)?;
            arrived.push(name);
        }
    }
    Ok(arrived)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_files_and_assets_go_both_ways() {
        let root = std::env::temp_dir().join(format!("td-collab-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("work/assets")).unwrap();
        let file = root.join("Paper.scrift");
        fs::write(&file, b"zip").unwrap();
        assert!(!is_shared(&file));
        share(&file, &root.join("work")).unwrap();
        assert!(shared_dir(&file).ends_with("Paper.scrift-shared"));
        write_state(&file, &root.join("work"), &encode(b"state")).unwrap();
        assert_eq!(
            read_local_state(&root.join("work")).unwrap(),
            encode(b"state")
        );
        // Someone else's files.
        fs::write(shared_dir(&file).join("changes-other.yjs"), b"theirs").unwrap();
        fs::write(
            shared_dir(&file).join("presence-other.json"),
            r#"{"name":"Anna"}"#,
        )
        .unwrap();
        fs::write(shared_dir(&file).join("assets/fig.png"), b"png").unwrap();
        fs::write(root.join("work/assets/mine.pdf"), b"pdf").unwrap();
        let s = scan(&file, &serde_json::json!({"name": "Bo"})).unwrap();
        assert_eq!(s.changes.len(), 1, "only the others' change files");
        assert_eq!(s.people[0]["name"], "Anna");
        assert!(others_active(&file));
        assert_eq!(
            decode(&read_change(&file, "changes-other.yjs").unwrap()).unwrap(),
            b"theirs"
        );
        assert!(read_change(&file, "../Paper.scrift").is_err());
        let arrived = sync_assets(&file, &root.join("work")).unwrap();
        assert_eq!(arrived, vec!["fig.png".to_string()]);
        assert!(shared_dir(&file).join("assets/mine.pdf").exists());
        let _ = fs::remove_dir_all(&root);
    }

    /// Two PCs, each with its own working copy of the same document.
    fn two_pcs(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("td-share-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        let file = root.join("Paper.scrift");
        fs::write(&file, b"zip").unwrap();
        (root.clone(), file, root.join("a"), root.join("b"))
    }

    #[test]
    fn sharing_belongs_to_the_document() {
        let (root, file, a, b) = two_pcs("doc");
        // A shares: the folder is made and the document is marked.
        let s = share(&file, &a).unwrap();
        assert!(s.shared && s.marked_changed && marked(&a));
        // B opens it: the folder is there, so B joins and marks its copy.
        let s = status(&file, &b);
        assert!(s.shared && s.marked_changed && marked(&b));
        // Asked again, nothing changes.
        assert!(!status(&file, &b).marked_changed);

        // The .scrift file arrived but OneDrive hasn't delivered the
        // folder yet: the document says it is shared, so B joins anyway
        // and the folder is made (OneDrive merges it with A's).
        fs::remove_dir_all(shared_dir(&file)).unwrap();
        let s = status(&file, &b);
        assert!(s.shared && shared_dir(&file).is_dir());

        // A stops sharing: B sees who did, and is no longer shared.
        stop(&file, &a, "Anna").unwrap();
        assert!(!marked(&a));
        let scan_b = scan(&file, &serde_json::json!({"name": "Bo"})).unwrap();
        assert!(scan_b.stopped);
        let s = status(&file, &b);
        assert!(!s.shared && s.marked_changed && !marked(&b));
        assert_eq!(s.stopped_by.as_deref(), Some("Anna"));
        // Stopped stays stopped, even for a copy still marked shared.
        mark(&b, true).unwrap();
        assert!(!status(&file, &b).shared);

        // Sharing again works.
        assert!(share(&file, &a).unwrap().shared);
        assert!(status(&file, &b).shared);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn documents_shared_before_the_rename_keep_their_folder() {
        let (root, file, a, _) = two_pcs("old");
        let old = root.join("Paper.typedown-shared");
        fs::create_dir_all(&old).unwrap();
        assert_eq!(shared_dir(&file), old);
        assert!(status(&file, &a).shared);
        // A new share (no old folder) uses the new name.
        let (root2, file2, a2, _) = two_pcs("new");
        share(&file2, &a2).unwrap();
        assert!(shared_dir(&file2).ends_with("Paper.scrift-shared"));
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&root2);
    }
}
