//! Earlier versions of a document (File → Version history).
//!
//! Each document has a folder of its own on this computer, outside the
//! `.scrift` file, so sending the file never sends old drafts:
//!
//! ```text
//! versions.json      the list, oldest first
//! v/<id>/            the text, settings, references… of one version
//! pictures/<hash>    pictures, kept once however many versions use them
//! ```

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::package::PACKED;

const LIST: &str = "versions.json";
/// Files of a document that say nothing about its content.
const NOT_KEPT: &[&str] = &["collab.yjs", "shared.json", "document.backup.json"];

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// Why a version was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// By Scrift, while working or when closing. Thinned out with time.
    Auto,
    /// By the user, with a name. Kept until deleted.
    Named,
    /// The text as it was just before an older version was restored.
    Restore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub kind: Kind,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub words: usize,
    /// Tells whether anything changed since this version.
    fingerprint: String,
    /// Pictures: path in the document and its file in `pictures/`.
    #[serde(default)]
    pictures: Vec<(String, String)>,
}

/// The versions of one document.
pub struct History {
    dir: PathBuf,
}

fn err(e: impl std::fmt::Display) -> String {
    format!("Could not keep the version: {e}")
}

fn hash(bytes: &[u8]) -> String {
    format!("{:032x}-{}", typst::utils::hash128(bytes), bytes.len())
}

impl History {
    pub fn at(dir: impl Into<PathBuf>) -> History {
        History { dir: dir.into() }
    }

    /// The versions, oldest first.
    pub fn list(&self) -> Vec<Version> {
        fs::read_to_string(self.dir.join(LIST))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save_list(&self, list: &[Version]) -> Result<(), String> {
        let json = serde_json::to_string_pretty(list).map_err(err)?;
        let tmp = self.dir.join("versions.tmp");
        fs::write(&tmp, json)
            .and_then(|_| fs::rename(&tmp, self.dir.join(LIST)))
            .map_err(err)
    }

    /// Keeps the document in `folder` (a working copy) as a version. One
    /// kept by Scrift is skipped (`None`) when nothing changed since the last.
    pub fn keep(
        &self,
        folder: &Path,
        kind: Kind,
        name: &str,
        now: i64,
    ) -> Result<Option<Version>, String> {
        let Ok(text) = fs::read_to_string(folder.join("document.json")) else {
            return Ok(None); // nothing written yet
        };
        let mut list = self.list();
        let mark = fingerprint(folder);
        if kind == Kind::Auto && list.last().is_some_and(|v| v.fingerprint == mark) {
            return Ok(None);
        }
        let mut n = 0;
        let id = loop {
            let id = if n == 0 {
                now.to_string()
            } else {
                format!("{now}-{n}")
            };
            if !self.dir.join("v").join(&id).exists() {
                break id;
            }
            n += 1;
        };
        let target = self.dir.join("v").join(&id);
        fs::create_dir_all(&target).map_err(err)?;
        fs::create_dir_all(self.dir.join("pictures")).map_err(err)?;

        let mut pictures = Vec::new();
        for entry in PACKED.iter().filter(|p| !NOT_KEPT.contains(p)) {
            let path = folder.join(entry);
            if path.is_file() {
                fs::copy(&path, target.join(entry)).map_err(err)?;
            } else if path.is_dir() {
                for file in files_in(&path) {
                    let bytes = fs::read(&file).map_err(err)?;
                    let stored = hash(&bytes);
                    let blob = self.dir.join("pictures").join(&stored);
                    if !blob.exists() {
                        let tmp = blob.with_extension("tmp");
                        fs::write(&tmp, bytes)
                            .and_then(|_| fs::rename(&tmp, &blob))
                            .map_err(err)?;
                    }
                    let inside = file.strip_prefix(folder).map_err(err)?;
                    let inside: Vec<_> = inside
                        .components()
                        .map(|c| c.as_os_str().to_string_lossy())
                        .collect();
                    pictures.push((inside.join("/"), stored));
                }
            }
        }
        let version = Version {
            id,
            at: now,
            kind,
            name: name.trim().chars().take(120).collect(),
            words: serde_json::from_str(&text)
                .map(|d: Value| crate::convert::word_count(&d))
                .unwrap_or(0),
            fingerprint: mark,
            pictures,
        };
        list.push(version.clone());
        self.save_list(&list)?;
        self.thin(now)?;
        Ok(Some(version))
    }

    /// Writes a version into the empty folder `target`, as a working copy.
    pub fn unpack(&self, id: &str, target: &Path) -> Result<(), String> {
        let gone = |e: std::io::Error| format!("Could not open the version: {e}");
        let version = self.find(id)?;
        fs::create_dir_all(target).map_err(gone)?;
        for file in files_in(&self.dir.join("v").join(&version.id)) {
            if let Some(name) = file.file_name() {
                fs::copy(&file, target.join(name)).map_err(gone)?;
            }
        }
        for (path, stored) in &version.pictures {
            // The list is a file on disk: never write outside the folder.
            let relative = Path::new(path);
            if !relative
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
            {
                continue;
            }
            let out = target.join(relative);
            if let Some(dir) = out.parent() {
                fs::create_dir_all(dir).map_err(gone)?;
            }
            fs::copy(self.dir.join("pictures").join(stored), out).map_err(gone)?;
        }
        Ok(())
    }

    /// The text of a version.
    pub fn document(&self, id: &str) -> Result<Value, String> {
        let version = self.find(id)?;
        let path = self.dir.join("v").join(version.id).join("document.json");
        fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
            .map_err(|e| format!("Could not open the version: {e}"))
    }

    /// Names a version (it is then kept until deleted); an empty name
    /// makes it an ordinary one again.
    pub fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        let mut list = self.list();
        let v = list
            .iter_mut()
            .find(|v| v.id == id)
            .ok_or("The version is gone")?;
        v.name = name.trim().chars().take(120).collect();
        v.kind = if v.name.is_empty() {
            Kind::Auto
        } else {
            Kind::Named
        };
        self.save_list(&list)
    }

    pub fn delete(&self, id: &str) -> Result<(), String> {
        let list = self.list().into_iter().filter(|v| v.id != id).collect();
        self.keep_only(list)
    }

    fn find(&self, id: &str) -> Result<Version, String> {
        self.list()
            .into_iter()
            .find(|v| v.id == id)
            .ok_or_else(|| "The version is gone".into())
    }

    /// Of the versions Scrift kept by itself: all from the last day, the
    /// last of each day for a month, then the last of each week. The newest
    /// always stays, as do named ones.
    fn thin(&self, now: i64) -> Result<(), String> {
        let list = self.list();
        let mut seen = HashSet::new();
        let mut kept: Vec<Version> = Vec::new();
        for v in list.iter().rev() {
            let age = now - v.at;
            let keep = match v.kind {
                Kind::Named => true,
                Kind::Restore if age < 30 * DAY => true,
                _ if age < DAY || kept.is_empty() => true,
                _ if age < 30 * DAY => seen.insert(("day", v.at.div_euclid(DAY))),
                _ => seen.insert(("week", v.at.div_euclid(7 * DAY))),
            };
            if keep {
                kept.push(v.clone());
            }
        }
        if kept.len() == list.len() {
            return Ok(());
        }
        kept.reverse();
        self.keep_only(kept)
    }

    /// Makes `list` the versions there are, and clears out what the others left.
    fn keep_only(&self, list: Vec<Version>) -> Result<(), String> {
        self.save_list(&list)?;
        let ids: HashSet<&str> = list.iter().map(|v| v.id.as_str()).collect();
        let used: HashSet<&str> = list
            .iter()
            .flat_map(|v| v.pictures.iter().map(|(_, stored)| stored.as_str()))
            .collect();
        for entry in fs::read_dir(self.dir.join("v"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if !ids.contains(entry.file_name().to_string_lossy().as_ref()) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
        for entry in fs::read_dir(self.dir.join("pictures"))
            .into_iter()
            .flatten()
            .flatten()
        {
            if !used.contains(entry.file_name().to_string_lossy().as_ref()) {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }
}

/// What the document in `folder` holds, as one short text: the same until
/// something in it changes. Where it was last exported to doesn't count.
pub fn fingerprint(folder: &Path) -> String {
    let mut all = String::new();
    for entry in PACKED.iter().filter(|p| !NOT_KEPT.contains(p)) {
        let path = folder.join(entry);
        if path.is_dir() {
            for f in files_in(&path) {
                let size = fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                all += &format!("{:?} {size}\n", f.file_name());
            }
        } else if let Ok(mut bytes) = fs::read(&path) {
            if *entry == "settings.json"
                && let Ok(Value::Object(mut settings)) = serde_json::from_slice(&bytes)
            {
                for key in [
                    "export_path",
                    "last_download",
                    "bib_source_modified",
                    "history_id",
                ] {
                    settings.remove(key);
                }
                bytes = Value::Object(settings).to_string().into_bytes();
            }
            all += &format!("{entry} {}\n", hash(&bytes));
        }
    }
    hash(all.as_bytes())
}

/// Every file in a folder and the folders in it, in a steady order.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            out.extend(files_in(&path));
        } else if path.extension().is_none_or(|x| x != "tmp") {
            out.push(path);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(name: &str) -> (PathBuf, History) {
        let dir =
            std::env::temp_dir().join(format!("scrift-history-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("doc/assets")).unwrap();
        let h = History::at(dir.join("history"));
        (dir, h)
    }

    fn write(dir: &Path, text: &str) {
        let doc = serde_json::json!({"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]});
        fs::write(dir.join("doc/document.json"), doc.to_string()).unwrap();
    }

    #[test]
    fn keeps_changes_once_and_brings_them_back() {
        let (dir, h) = setup("keep");
        let doc = dir.join("doc");
        fs::write(doc.join("assets/a.png"), b"picture").unwrap();
        write(&dir, "one two");
        let first = h.keep(&doc, Kind::Auto, "", 1000).unwrap().unwrap();
        assert_eq!(first.words, 2);
        assert!(h.keep(&doc, Kind::Auto, "", 2000).unwrap().is_none());
        // Exporting is not a change.
        fs::write(doc.join("settings.json"), r#"{"language":"en"}"#).unwrap();
        h.keep(&doc, Kind::Auto, "", 2100).unwrap().unwrap();
        fs::write(
            doc.join("settings.json"),
            r#"{"language":"en","last_download":"x"}"#,
        )
        .unwrap();
        assert!(h.keep(&doc, Kind::Auto, "", 2200).unwrap().is_none());

        write(&dir, "three");
        fs::remove_file(doc.join("assets/a.png")).unwrap();
        h.keep(&doc, Kind::Named, " Sent ", 3000).unwrap().unwrap();
        assert_eq!(h.list().last().unwrap().name, "Sent");
        // Pictures are stored once.
        assert_eq!(
            fs::read_dir(dir.join("history/pictures")).unwrap().count(),
            1
        );

        h.unpack(&first.id, &dir.join("back")).unwrap();
        assert_eq!(fs::read(dir.join("back/assets/a.png")).unwrap(), b"picture");
        assert_eq!(
            h.document(&first.id).unwrap()["content"][0]["content"][0]["text"],
            "one two"
        );
        // Deleting the versions that used the picture deletes it too.
        for v in h.list().iter().filter(|v| v.kind == Kind::Auto) {
            h.delete(&v.id).unwrap();
        }
        assert_eq!(h.list().len(), 1);
        assert_eq!(
            fs::read_dir(dir.join("history/pictures")).unwrap().count(),
            0
        );
        assert!(h.unpack(&first.id, &dir.join("again")).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn old_versions_thin_out_but_named_ones_stay() {
        let (dir, h) = setup("thin");
        let doc = dir.join("doc");
        write(&dir, "named");
        h.keep(&doc, Kind::Named, "First draft", DAY * 100).unwrap();
        // Every six hours for sixty days.
        for i in 0..240 {
            write(&dir, &format!("text {i}"));
            h.keep(&doc, Kind::Auto, "", DAY * 100 + i * 6 * HOUR)
                .unwrap();
        }
        let list = h.list();
        assert_eq!(list[0].name, "First draft");
        assert!((35..45).contains(&list.len()), "{}", list.len());
        assert_eq!(
            h.document(&list.last().unwrap().id).unwrap()["content"][0]["content"][0]["text"],
            "text 239"
        );
        assert_eq!(
            fs::read_dir(dir.join("history/v")).unwrap().count(),
            list.len()
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_damaged_list_never_writes_outside_the_folder() {
        let (dir, h) = setup("safe");
        let doc = dir.join("doc");
        fs::write(doc.join("assets/a.png"), b"x").unwrap();
        write(&dir, "text");
        let v = h.keep(&doc, Kind::Auto, "", 1).unwrap().unwrap();
        let list = dir.join("history").join(LIST);
        let bad = fs::read_to_string(&list)
            .unwrap()
            .replace("assets/a.png", "../escaped.png");
        fs::write(&list, bad).unwrap();
        h.unpack(&v.id, &dir.join("out")).unwrap();
        assert!(!dir.join("escaped.png").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
