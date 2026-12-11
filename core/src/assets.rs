//! The document's image library: files in `assets/`, plus a small manifest
//! (`assets.json`) remembering which file each image was imported from, so
//! a new version written by R or Stata can be brought in with one click.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const ASSETS_DIR: &str = "assets";
const MANIFEST: &str = "assets.json";
pub const IMAGE_EXTENSIONS: &[&str] = &["pdf", "svg", "png", "jpg", "jpeg", "gif", "webp"];

#[derive(Default, Serialize, Deserialize)]
struct Manifest {
    #[serde(default)]
    files: BTreeMap<String, Origin>,
    /// Crops (image library → Crop): left, top, right, bottom, each a
    /// fraction of the picture's width or height. The file is not changed.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    crops: BTreeMap<String, [f64; 4]>,
}

/// Where an image came from.
#[derive(Clone, Serialize, Deserialize)]
struct Origin {
    /// Full path of the original file on this or another computer.
    source: String,
    /// The original's modification time (seconds) when last imported.
    source_modified: u64,
}

/// One image in the library, as shown in the side panel.
#[derive(Debug, Clone, Serialize)]
pub struct AssetInfo {
    /// File name inside `assets/`, e.g. `trend.pdf`.
    pub name: String,
    /// Path used in the document, e.g. `assets/trend.pdf`.
    pub src: String,
    pub kind: String,
    pub bytes: u64,
    /// Modification time of the copy (seconds), changes when it is updated.
    pub modified: u64,
    /// The original file, if known.
    pub source: Option<String>,
    /// `none` (unknown origin), `linked` (up to date), `changed` (the
    /// original has a newer version) or `missing` (original not found,
    /// e.g. on another computer).
    pub source_status: String,
    /// The crop, if any: left, top, right, bottom as fractions.
    pub crop: Option<[f64; 4]>,
}

fn secs(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn modified(path: &Path) -> Option<u64> {
    fs::metadata(path).and_then(|m| m.modified()).ok().map(secs)
}

fn load(root: &Path) -> Manifest {
    fs::read_to_string(root.join(MANIFEST))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(root: &Path, manifest: &Manifest) -> Result<(), String> {
    let json = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    fs::write(root.join(MANIFEST), json).map_err(|e| format!("Could not save the image list: {e}"))
}

fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase()
}

fn check_type(name: &str) -> Result<String, String> {
    let ext = extension(name);
    if IMAGE_EXTENSIONS.contains(&ext.as_str()) {
        Ok(ext)
    } else {
        Err(format!(
            "Unsupported image type .{ext}: use PDF, SVG, PNG or JPG"
        ))
    }
}

/// Makes a file name safe and portable: letters, digits, `-`, `_`, `.`.
/// A name from the editor must be a plain file name inside `assets/`, never
/// a path that leads elsewhere ("../settings.json").
pub fn check_name(name: &str) -> Result<(), String> {
    let bad = name.is_empty()
        || name.starts_with('.')
        || name.contains(['/', '\\', ':', '\0'])
        || name.contains("..");
    if bad {
        Err(format!("Not an image name: {name}"))
    } else {
        Ok(())
    }
}

fn clean_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(|c| c == '-' || c == '.');
    if trimmed.is_empty() {
        "image".into()
    } else {
        trimmed.into()
    }
}

/// Writes `data` into `assets/` under `name`, or a numbered variant if a
/// different file already has that name. Returns the name used.
fn store(root: &Path, name: &str, data: &[u8]) -> Result<String, String> {
    let ext = check_type(name)?;
    let assets = root.join(ASSETS_DIR);
    fs::create_dir_all(&assets).map_err(|e| e.to_string())?;
    let name = clean_name(name);
    let stem = Path::new(&name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image")
        .to_string();
    let mut candidate = name.clone();
    let mut n = 2;
    loop {
        let target = assets.join(&candidate);
        match fs::read(&target) {
            Ok(existing) if existing == data => return Ok(candidate),
            Ok(_) => {
                candidate = format!("{stem}-{n}.{ext}");
                n += 1;
            }
            Err(_) => {
                fs::write(&target, data).map_err(|e| format!("Could not copy the image: {e}"))?;
                return Ok(candidate);
            }
        }
    }
}

/// Imports a file from disk, remembering where it came from.
pub fn import(root: &Path, source: &Path) -> Result<String, String> {
    let file_name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("The file has no usable name")?;
    check_type(file_name)?;
    let data = fs::read(source).map_err(|e| format!("Could not read {file_name}: {e}"))?;
    let name = store(root, file_name, &data)?;
    let mut manifest = load(root);
    manifest.files.insert(
        name.clone(),
        Origin {
            source: source.display().to_string(),
            source_modified: modified(source).unwrap_or(0),
        },
    );
    save(root, &manifest)?;
    Ok(name)
}

/// Imports file contents without a known origin (e.g. dropped or pasted).
pub fn import_bytes(root: &Path, file_name: &str, data: &[u8]) -> Result<String, String> {
    store(root, file_name, data)
}

/// Lists every image in `assets/`, sorted by name.
pub fn list(root: &Path) -> Vec<AssetInfo> {
    let manifest = load(root);
    let Ok(entries) = fs::read_dir(root.join(ASSETS_DIR)) else {
        return vec![];
    };
    let mut out: Vec<AssetInfo> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_string();
            let kind = extension(&name);
            if !IMAGE_EXTENSIONS.contains(&kind.as_str()) {
                return None;
            }
            let meta = entry.metadata().ok()?;
            let origin = manifest.files.get(&name);
            let source_status = match origin {
                None => "none",
                Some(o) => match modified(Path::new(&o.source)) {
                    None => "missing",
                    Some(m) if m != o.source_modified => "changed",
                    Some(_) => "linked",
                },
            };
            Some(AssetInfo {
                src: format!("{ASSETS_DIR}/{name}"),
                kind,
                bytes: meta.len(),
                modified: meta.modified().map(secs).unwrap_or(0),
                source: origin.map(|o| o.source.clone()),
                source_status: source_status.into(),
                crop: manifest.crops.get(&name).copied(),
                name,
            })
        })
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// Copies the newest version of the original file over the library copy.
pub fn refresh(root: &Path, name: &str) -> Result<(), String> {
    check_name(name)?;
    let mut manifest = load(root);
    let origin = manifest
        .files
        .get_mut(name)
        .ok_or("This image has no known original file")?;
    let source = PathBuf::from(&origin.source);
    let data = fs::read(&source)
        .map_err(|e| format!("Could not read the original {}: {e}", source.display()))?;
    fs::write(root.join(ASSETS_DIR).join(name), data)
        .map_err(|e| format!("Could not update the image: {e}"))?;
    origin.source_modified = modified(&source).unwrap_or(0);
    save(root, &manifest)
}

/// Replaces an image with another file. The name stays the same when the
/// file type matches; otherwise the extension changes. Returns the new name.
pub fn replace(root: &Path, name: &str, new_source: &Path) -> Result<String, String> {
    check_name(name)?;
    let new_file = new_source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("The file has no usable name")?;
    let new_ext = check_type(new_file)?;
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let new_name = format!("{stem}.{new_ext}");
    let data = fs::read(new_source).map_err(|e| format!("Could not read {new_file}: {e}"))?;
    let assets = root.join(ASSETS_DIR);
    if new_name != name && assets.join(&new_name).exists() {
        return Err(format!("An image called {new_name} already exists"));
    }
    fs::write(assets.join(&new_name), data).map_err(|e| e.to_string())?;
    let mut manifest = load(root);
    manifest.files.remove(name);
    if new_name != name {
        let _ = fs::remove_file(assets.join(name));
    }
    manifest.files.insert(
        new_name.clone(),
        Origin {
            source: new_source.display().to_string(),
            source_modified: modified(new_source).unwrap_or(0),
        },
    );
    save(root, &manifest)?;
    Ok(new_name)
}

/// Renames an image. The extension is kept. Returns the new name.
pub fn rename(root: &Path, name: &str, new_stem: &str) -> Result<String, String> {
    check_name(name)?;
    let ext = extension(name);
    let new_name = clean_name(&format!("{}.{ext}", new_stem.trim()));
    if new_name == name {
        return Ok(new_name);
    }
    let assets = root.join(ASSETS_DIR);
    if assets.join(&new_name).exists() {
        return Err(format!("An image called {new_name} already exists"));
    }
    fs::rename(assets.join(name), assets.join(&new_name))
        .map_err(|e| format!("Could not rename: {e}"))?;
    let mut manifest = load(root);
    if let Some(origin) = manifest.files.remove(name) {
        manifest.files.insert(new_name.clone(), origin);
    }
    if let Some(crop) = manifest.crops.remove(name) {
        manifest.crops.insert(new_name.clone(), crop);
    }
    save(root, &manifest)?;
    Ok(new_name)
}

/// Deletes an image from the library.
pub fn delete(root: &Path, name: &str) -> Result<(), String> {
    check_name(name)?;
    fs::remove_file(root.join(ASSETS_DIR).join(name))
        .map_err(|e| format!("Could not delete {name}: {e}"))?;
    let mut manifest = load(root);
    manifest.files.remove(name);
    manifest.crops.remove(name);
    save(root, &manifest)
}

/// A crop made safe: each side 0–45 %, and at least 10 % of the picture
/// left each way. None if nothing is cut off.
pub fn clean_crop(c: [f64; 4]) -> Option<[f64; 4]> {
    let mut c = c.map(|v| {
        if v.is_finite() {
            v.clamp(0.0, 0.45)
        } else {
            0.0
        }
    });
    for (a, b) in [(0, 2), (1, 3)] {
        let over = c[a] + c[b] - 0.9;
        if over > 0.0 {
            c[a] -= over / 2.0;
            c[b] -= over / 2.0;
        }
    }
    let c = c.map(|v| (v * 10000.0).round() / 10000.0);
    c.iter().any(|v| *v > 0.0).then_some(c)
}

/// Crops a picture (or takes the crop away with None).
pub fn set_crop(root: &Path, name: &str, crop: Option<[f64; 4]>) -> Result<(), String> {
    check_name(name)?;
    let mut manifest = load(root);
    match crop.and_then(clean_crop) {
        Some(c) => manifest.crops.insert(name.to_string(), c),
        None => manifest.crops.remove(name),
    };
    save(root, &manifest)
}

/// The document with each figure given the crop of its picture (as the
/// figure's `crop` attribute), ready to be typeset or exported.
/// The crop of a picture in the image library, if it has one.
pub fn crop_of(root: &Path, name: &str) -> Option<[f64; 4]> {
    load(root).crops.get(name).copied()
}

pub fn apply_crops(doc: &serde_json::Value, root: &Path) -> serde_json::Value {
    let crops = load(root).crops;
    let mut doc = doc.clone();
    if !crops.is_empty() {
        add_crops(&mut doc, &crops);
    }
    doc
}

fn add_crops(node: &mut serde_json::Value, crops: &BTreeMap<String, [f64; 4]>) {
    if node["type"] == "figure"
        && let Some(name) = node["attrs"]["src"]
            .as_str()
            .and_then(|s| s.strip_prefix("assets/"))
        && let Some(c) = crops.get(name)
    {
        node["attrs"]["crop"] = serde_json::json!(c);
    }
    // The pictures in a figure made of panels.
    if node["type"] == "figure"
        && let Some(mut p) = crate::convert::panels_of(&node["attrs"])
    {
        let mut changed = false;
        if let Some(items) = p["panels"].as_array_mut() {
            for item in items {
                if let Some(c) = item["src"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("assets/"))
                    .and_then(|name| crops.get(name))
                {
                    item["crop"] = serde_json::json!(c);
                    changed = true;
                }
            }
        }
        if changed {
            node["attrs"]["panels"] = serde_json::Value::String(p.to_string());
        }
    }
    if let Some(content) = node["content"].as_array_mut() {
        for child in content {
            add_crops(child, crops);
        }
    }
}

#[cfg(test)]
mod name_tests {
    use super::check_name;

    #[test]
    fn names_cannot_leave_the_assets_folder() {
        for bad in [
            "",
            "../settings.json",
            "..\\x.png",
            "a/b.png",
            "C:x.png",
            ".hidden.png",
            "a..png",
        ] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
        for good in ["figure.png", "Figure 1-final.pdf", "kaplan_meier.svg"] {
            assert!(check_name(good).is_ok(), "{good}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_refresh_rename_delete() {
        let dir = std::env::temp_dir().join(format!("scrift-assets-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let src_dir = dir.join("r-output");
        fs::create_dir_all(&src_dir).unwrap();
        let original = src_dir.join("Trend plot.png");
        fs::write(&original, b"v1").unwrap();

        let doc = dir.join("doc");
        let name = import(&doc, &original).unwrap();
        assert_eq!(name, "Trend-plot.png");
        assert_eq!(list(&doc)[0].source_status, "linked");

        // R writes a new version: the library notices and can update.
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(&original, b"v2").unwrap();
        assert_eq!(list(&doc)[0].source_status, "changed");
        refresh(&doc, &name).unwrap();
        assert_eq!(fs::read(doc.join("assets").join(&name)).unwrap(), b"v2");
        assert_eq!(list(&doc)[0].source_status, "linked");

        // Same name, different content: numbered copy. Same content: reused.
        assert_eq!(
            import_bytes(&doc, "Trend plot.png", b"other").unwrap(),
            "Trend-plot-2.png"
        );
        assert_eq!(
            import_bytes(&doc, "Trend plot.png", b"v2").unwrap(),
            "Trend-plot.png"
        );

        let renamed = rename(&doc, &name, "incidence trend").unwrap();
        assert_eq!(renamed, "incidence-trend.png");
        assert_eq!(
            list(&doc)
                .iter()
                .find(|a| a.name == renamed)
                .unwrap()
                .source_status,
            "linked"
        );
        assert!(
            rename(&doc, &renamed, "Trend-plot-2").is_err(),
            "must not overwrite"
        );

        delete(&doc, &renamed).unwrap();
        assert_eq!(list(&doc).len(), 1);
        assert!(check_type("data.csv").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
