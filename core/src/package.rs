//! The `.scrift` file: one document in one file, like a `.docx`.
//!
//! It is a zip of the document folder: `document.json`, `settings.json`,
//! the image library (`assets/`, `assets.json`), `references.bib` and any
//! journal style. While a document is open, the app works on an unpacked
//! copy in a local folder and packs it back into the `.scrift` file when
//! saving, so OneDrive only ever sees whole, finished files.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Files and folders in a working copy that belong in the `.scrift` file.
/// Everything else (`build/`, temporary files) stays out.
pub const PACKED: &[&str] = &[
    "document.json",
    "comments.json",
    "document.backup.json",
    "settings.json",
    "shared.json",
    "assets.json",
    "references.bib",
    "references.json",
    "citation-style.csl",
    "collab.yjs",
    "assets",
    // Datasets attached to the document for its R blocks.
    "data",
];

/// Marks the zip as a Scrift document (first entry, uncompressed, as the
/// `mimetype` entry of OpenDocument files does).
const MIMETYPE: &str = "application/vnd.scrift+zip";

/// Largest single entry accepted when unpacking (guards against zip bombs).
const MAX_ENTRY: u64 = 2 * 1024 * 1024 * 1024;
/// All files of a document together (a guard against zip bombs).
const MAX_TOTAL: u64 = 4 * 1024 * 1024 * 1024;

fn err(context: &str, e: impl std::fmt::Display) -> String {
    format!("{context}: {e}")
}

/// Packs a working folder into a `.scrift` file. Written to a temporary
/// file first and then renamed over the target, so a crash or OneDrive never
/// sees half a document.
pub fn pack(folder: &Path, target: &Path) -> Result<(), String> {
    let tmp = target.with_file_name(format!(
        ".{}.saving",
        target
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document")
    ));
    let result = (|| -> Result<(), String> {
        let file = File::create(&tmp).map_err(|e| err("Could not save", e))?;
        let mut zip = ZipWriter::new(io::BufWriter::new(file));
        let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        zip.start_file("mimetype", stored)
            .map_err(|e| err("Could not save", e))?;
        zip.write_all(MIMETYPE.as_bytes())
            .map_err(|e| err("Could not save", e))?;

        for name in PACKED {
            let path = folder.join(name);
            if path.is_dir() {
                add_dir(&mut zip, folder, &path)?;
            } else if path.is_file() {
                add_file(&mut zip, folder, &path)?;
            }
        }
        let mut inner = zip.finish().map_err(|e| err("Could not save", e))?;
        inner.flush().map_err(|e| err("Could not save", e))?;
        inner
            .get_ref()
            .sync_all()
            .map_err(|e| err("Could not save", e))?;
        Ok(())
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, target).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        err(&format!("Could not save {}", target.display()), e)
    })
}

fn add_dir(
    zip: &mut ZipWriter<io::BufWriter<File>>,
    root: &Path,
    dir: &Path,
) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| err("Could not save", e))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            add_dir(zip, root, &path)?;
        } else if path.is_file() {
            add_file(zip, root, &path)?;
        }
    }
    Ok(())
}

fn add_file(
    zip: &mut ZipWriter<io::BufWriter<File>>,
    root: &Path,
    path: &Path,
) -> Result<(), String> {
    let name = path
        .strip_prefix(root)
        .map_err(|e| err("Could not save", e))?
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    if name.ends_with(".tmp") {
        return Ok(());
    }
    // Images and PDFs are already compressed; storing them is faster and
    // makes the file no bigger.
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let method = if matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "pdf"
    ) {
        CompressionMethod::Stored
    } else {
        CompressionMethod::Deflated
    };
    let options = SimpleFileOptions::default()
        .compression_method(method)
        .large_file(true);
    zip.start_file(name, options)
        .map_err(|e| err("Could not save", e))?;
    let mut file =
        File::open(path).map_err(|e| err(&format!("Could not read {}", path.display()), e))?;
    io::copy(&mut file, zip).map_err(|e| err("Could not save", e))?;
    Ok(())
}

/// Unpacks a `.scrift` file into an empty working folder. Entries that
/// would land outside the folder are refused.
pub fn unpack(file: &Path, folder: &Path) -> Result<(), String> {
    let reader =
        File::open(file).map_err(|e| err(&format!("Could not open {}", file.display()), e))?;
    let mut zip = ZipArchive::new(io::BufReader::new(reader)).map_err(|_| {
        format!(
            "{} is not a Scrift document (or it is damaged)",
            file.display()
        )
    })?;
    fs::create_dir_all(folder).map_err(|e| err("Could not open", e))?;
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| err("The document is damaged", e))?;
        let Some(relative) = entry.enclosed_name() else {
            return Err("The document contains an unsafe file name and was not opened".into());
        };
        if relative.as_os_str() == "mimetype" {
            continue;
        }
        let out = folder.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| err("Could not open", e))?;
            continue;
        }
        if entry.size() > MAX_ENTRY {
            return Err("The document contains a file that is too large".into());
        }
        if let Some(parent) = out.parent() {
            fs::create_dir_all(parent).map_err(|e| err("Could not open", e))?;
        }
        // The sizes a zip states can be false: memory is reserved for at most
        // 64 MB up front, and what is actually read is counted.
        let mut data = Vec::with_capacity(entry.size().min(64 << 20) as usize);
        entry
            .by_ref()
            .take(MAX_ENTRY.min(MAX_TOTAL - total) + 1)
            .read_to_end(&mut data)
            .map_err(|e| err("The document is damaged", e))?;
        total += data.len() as u64;
        if data.len() as u64 > MAX_ENTRY || total > MAX_TOTAL {
            return Err("The document is too large to open".into());
        }
        fs::write(&out, data).map_err(|e| err("Could not open", e))?;
    }
    Ok(())
}

/// True if the file looks like a Scrift document.
pub fn is_scrift(file: &Path) -> bool {
    let Ok(reader) = File::open(file) else {
        return false;
    };
    let Ok(mut zip) = ZipArchive::new(io::BufReader::new(reader)) else {
        return false;
    };
    zip.by_name("document.json").is_ok() || zip.by_name("mimetype").is_ok()
}

/// Converts a document folder from Scrift M0–M3 into a single file next
/// to it, named after the folder. The folder itself is left untouched.
/// Returns the new file's path.
pub fn convert_folder(folder: &Path) -> Result<PathBuf, String> {
    if !folder.join("document.json").is_file() && !folder.join("main.typ").is_file() {
        return Err(format!(
            "{} is not a Scrift document folder",
            folder.display()
        ));
    }
    let stem = folder
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| {
            n.trim_end_matches(".scrift")
                .trim_end_matches(".typedown")
                .to_string()
        })
        .unwrap_or_else(|| "Document".into());
    let parent = folder.parent().ok_or("The folder has no parent folder")?;
    // "Paper.scrift" is the folder's own name, so the file gets a new one.
    let mut target = parent.join(format!("{stem}.scrift"));
    let mut n = 2;
    while target.exists() {
        target = parent.join(format!("{stem} ({n}).scrift"));
        n += 1;
    }
    // M0 documents only have Typst text: carry it as a code block.
    if !folder.join("document.json").is_file() {
        let code = fs::read_to_string(folder.join("main.typ"))
            .map_err(|e| err("Could not read the folder", e))?;
        let doc = serde_json::json!({"type": "doc", "content": [
            {"type": "typstBlock", "content": [{"type": "text", "text": code}]}
        ]});
        let tmp = tempdir_in(parent)?;
        fs::write(tmp.join("document.json"), doc.to_string())
            .map_err(|e| err("Could not convert", e))?;
        let result = pack(&tmp, &target);
        let _ = fs::remove_dir_all(&tmp);
        return result.map(|_| target);
    }
    pack(folder, &target)?;
    Ok(target)
}

fn tempdir_in(parent: &Path) -> Result<PathBuf, String> {
    let dir = parent.join(format!(".scrift-convert-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|e| err("Could not convert", e))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scrift-pkg-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn round_trip_keeps_document_and_skips_build_files() {
        let root = scratch("rt");
        let work = root.join("work");
        fs::create_dir_all(work.join("assets/sub")).unwrap();
        fs::create_dir_all(work.join("build")).unwrap();
        fs::write(work.join("document.json"), r#"{"type":"doc"}"#).unwrap();
        fs::write(work.join("settings.json"), "{}").unwrap();
        fs::write(work.join("assets/trend.pdf"), vec![7u8; 100_000]).unwrap();
        fs::write(work.join("assets/sub/a.png"), b"png").unwrap();
        fs::write(work.join("build/main.typ"), "generated").unwrap();
        fs::write(work.join("document.json.tmp"), "junk").unwrap();

        let file = root.join("Paper æøå.scrift");
        pack(&work, &file).unwrap();
        assert!(is_scrift(&file));
        assert!(!root.join(".Paper æøå.scrift.saving").exists());

        let out = root.join("out");
        unpack(&file, &out).unwrap();
        assert_eq!(
            fs::read_to_string(out.join("document.json")).unwrap(),
            r#"{"type":"doc"}"#
        );
        assert_eq!(
            fs::read(out.join("assets/trend.pdf")).unwrap().len(),
            100_000
        );
        assert_eq!(fs::read(out.join("assets/sub/a.png")).unwrap(), b"png");
        assert!(!out.join("build").exists());
        assert!(!out.join("mimetype").exists());

        // Saving again replaces the file in place.
        fs::write(work.join("document.json"), r#"{"type":"doc","v":2}"#).unwrap();
        pack(&work, &file).unwrap();
        let again = root.join("again");
        unpack(&file, &again).unwrap();
        assert!(
            fs::read_to_string(again.join("document.json"))
                .unwrap()
                .contains("\"v\":2")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn refuses_entries_outside_the_folder_and_non_documents() {
        let root = scratch("evil");
        let file = root.join("evil.scrift");
        {
            let mut zip = ZipWriter::new(File::create(&file).unwrap());
            zip.start_file("../escaped.txt", SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"x").unwrap();
            zip.finish().unwrap();
        }
        assert!(unpack(&file, &root.join("out")).is_err());
        assert!(!root.join("escaped.txt").exists());

        let text = root.join("notes.scrift");
        fs::write(&text, "just text").unwrap();
        assert!(!is_scrift(&text));
        assert!(unpack(&text, &root.join("out2")).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn converts_old_folders() {
        let root = scratch("conv");
        let folder = root.join("My paper.scrift");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("document.json"), r#"{"type":"doc"}"#).unwrap();
        let file = convert_folder(&folder).unwrap();
        assert_eq!(file, root.join("My paper (2).scrift"));
        assert!(is_scrift(&file));
        assert!(
            folder.join("document.json").exists(),
            "the folder is left untouched"
        );

        let m0 = root.join("Old.scrift");
        fs::create_dir_all(&m0).unwrap();
        fs::write(m0.join("main.typ"), "= Hello").unwrap();
        let file = convert_folder(&m0).unwrap();
        let out = root.join("m0out");
        unpack(&file, &out).unwrap();
        assert!(
            fs::read_to_string(out.join("document.json"))
                .unwrap()
                .contains("typstBlock")
        );
        let _ = fs::remove_dir_all(&root);
    }
}
