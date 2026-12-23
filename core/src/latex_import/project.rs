//! The files of a LaTeX project: a `.tex` file with what lies beside it, or
//! a zipped project such as Overleaf's "Download source". Files are only
//! ever read, and only from inside the project's own folder.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Everything in a zipped project together (a guard against zip bombs).
const MAX_TOTAL: u64 = 1_000_000_000;
/// One file of the project.
const MAX_FILE: u64 = 300_000_000;
const MAX_ENTRIES: usize = 20_000;
/// The LaTeX text with every included file in place.
const MAX_TEXT: usize = 30_000_000;
/// How deep files may include each other.
const MAX_DEPTH: usize = 12;

enum Source {
    /// The folder the .tex file is in.
    Folder(PathBuf),
    /// File name in the zip -> contents.
    Zip(HashMap<String, Vec<u8>>),
}

pub struct Project {
    source: Source,
    /// The main file, as a path in the project.
    pub main: String,
    /// Other complete documents in a zip, for the report.
    pub others: Vec<String>,
    /// Included files that were not there, or outside the project's folder.
    pub missing: RefCell<BTreeSet<String>>,
    pub outside: RefCell<BTreeSet<String>>,
}

impl Project {
    /// Opens a `.tex` file or a zipped project.
    pub fn open(path: &Path) -> Result<Project, String> {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let size = fs::metadata(path)
            .map_err(|e| format!("Could not read the LaTeX file: {e}"))?
            .len();
        if size > MAX_TOTAL {
            return Err("The LaTeX project is too large to import (over 1 GB).".into());
        }
        if ext == "zip" {
            let data =
                fs::read(path).map_err(|e| format!("Could not read the LaTeX project: {e}"))?;
            return Project::from_zip(&data);
        }
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
        let folder = folder
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| format!("Could not read the LaTeX file: {e}"))?;
        let main = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("The LaTeX file has no usable name.")?
            .to_string();
        Ok(Project::new(Source::Folder(folder), main))
    }

    fn new(source: Source, main: String) -> Project {
        Project {
            source,
            main,
            others: vec![],
            missing: RefCell::default(),
            outside: RefCell::default(),
        }
    }

    /// Opens a zipped project and finds its main file.
    pub fn from_zip(data: &[u8]) -> Result<Project, String> {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(data))
            .map_err(|_| "This zip file is damaged and could not be opened.".to_string())?;
        if zip.len() > MAX_ENTRIES {
            return Err("The zip file holds too many files to be a LaTeX project.".into());
        }
        let mut files = HashMap::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let mut f = zip
                .by_index(i)
                .map_err(|e| format!("The zip file is damaged: {e}"))?;
            if f.is_dir() {
                continue;
            }
            // Names that lead out of the project are not used.
            let Some(name) = f.enclosed_name() else {
                continue;
            };
            let name = name
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            if name.starts_with("__MACOSX/")
                || name.rsplit('/').next().unwrap_or("").starts_with('.')
            {
                continue;
            }
            // The sizes a zip states can be false, so what is read counts.
            let limit = MAX_FILE.min(MAX_TOTAL - total);
            let mut buf = Vec::with_capacity(f.size().min(16 << 20) as usize);
            (&mut f)
                .take(limit + 1)
                .read_to_end(&mut buf)
                .map_err(|e| format!("The zip file is damaged: {e}"))?;
            if buf.len() as u64 > limit {
                return Err("The LaTeX project is too large to import.".into());
            }
            total += buf.len() as u64;
            files.insert(name, buf);
        }
        let mut candidates = main_files(&files);
        if candidates.is_empty() {
            return Err(
                "There is no LaTeX document in this zip file: Scrift looked for a .tex file with \\documentclass."
                    .into(),
            );
        }
        let main = candidates.remove(0);
        let mut project = Project::new(Source::Zip(files), main);
        project.others = candidates;
        Ok(project)
    }

    /// The main file's folder in the project ("" at the top).
    fn base(&self) -> &str {
        self.main.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
    }

    /// A path as written in the LaTeX, as a path in the project. `None`
    /// when it leads out of the project's folder.
    fn resolve(&self, path: &str) -> Option<String> {
        let path = path.trim().trim_matches('"').replace('\\', "/");
        if path.starts_with('/') || path.starts_with('~') || path.contains([':', '\0']) {
            return None;
        }
        let mut parts: Vec<&str> = self.base().split('/').filter(|p| !p.is_empty()).collect();
        for p in path.split('/') {
            match p {
                "" | "." => {}
                ".." => {
                    parts.pop()?;
                }
                p => parts.push(p),
            }
        }
        (!parts.is_empty()).then(|| parts.join("/"))
    }

    /// Reads a file of the project, by its path as written in the LaTeX.
    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let Some(name) = self.resolve(path) else {
            self.outside.borrow_mut().insert(path.trim().to_string());
            return None;
        };
        match &self.source {
            Source::Zip(files) => files.get(&name).cloned().or_else(|| {
                // Projects made on Windows do not always match in case.
                files
                    .iter()
                    .filter(|(k, _)| k.eq_ignore_ascii_case(&name))
                    .min_by_key(|(k, _)| k.as_str())
                    .map(|(_, v)| v.clone())
            }),
            Source::Folder(root) => {
                let file = root.join(&name).canonicalize().ok()?;
                // A link in the folder can point anywhere.
                if !file.starts_with(root) {
                    self.outside.borrow_mut().insert(path.trim().to_string());
                    return None;
                }
                let meta = fs::metadata(&file).ok()?;
                if !meta.is_file() || meta.len() > MAX_FILE {
                    return None;
                }
                fs::read(&file).ok()
            }
        }
    }

    /// A text file of the project, trying `path` and `path.ext`.
    pub fn read_text(&self, path: &str, ext: &str) -> Option<String> {
        let path = path.trim().trim_matches('"');
        let with = format!("{path}.{ext}");
        let first = if path.to_lowercase().ends_with(&format!(".{ext}")) {
            [path, &with]
        } else {
            [&with, path]
        };
        first
            .iter()
            .find_map(|p| self.read(p))
            .filter(|d| d.len() <= MAX_TEXT)
            .map(|d| decode(&d))
    }

    /// The main document with the files it includes in their places,
    /// without comments.
    pub fn text(&self) -> Result<String, String> {
        let file = self.main.rsplit('/').next().unwrap_or(&self.main);
        let data = self.read(file).ok_or("The LaTeX file could not be read.")?;
        if data.len() > MAX_TEXT {
            return Err("The LaTeX file is too large to import.".into());
        }
        let mut out = String::new();
        self.include(&decode(&data), "", 0, &mut out)?;
        Ok(out)
    }

    /// Copies `text` to `out`, dropping comments and putting included files
    /// in place. `dir` is where `\import` found the file.
    fn include(&self, text: &str, dir: &str, depth: usize, out: &mut String) -> Result<(), String> {
        let mut rest = text;
        while let Some(i) = rest.find(['%', '\\']) {
            out.push_str(&rest[..i]);
            rest = &rest[i..];
            if out.len() > MAX_TEXT {
                return Err("The LaTeX project is too large to import.".into());
            }
            if rest.starts_with('%') {
                // A comment takes its line end and the next line's indent
                // with it, but a blank line after it still ends a paragraph.
                let end = rest.find('\n').map(|e| e + 1).unwrap_or(rest.len());
                rest = rest[end..].trim_start_matches([' ', '\t']);
                continue;
            }
            // Verbatim text is copied as it is.
            if let Some(end) = verbatim_end(rest) {
                out.push_str(&rest[..end]);
                rest = &rest[end..];
                continue;
            }
            let name: String = rest[1..]
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .collect();
            let after = &rest[1 + name.len()..];
            match name.as_str() {
                "" => {
                    // `\%`, `\\` and the like: two characters.
                    let n = 1 + rest[1..].chars().next().map(char::len_utf8).unwrap_or(0);
                    out.push_str(&rest[..n]);
                    rest = &rest[n..];
                }
                "endinput" => return Ok(()),
                "input" | "include" | "subfile" | "import" | "subimport" | "subinputfrom"
                | "inputfrom" => {
                    let two = !matches!(name.as_str(), "input" | "include" | "subfile");
                    let Some((first, mut tail)) = file_argument(after) else {
                        out.push_str(&rest[..1 + name.len()]);
                        rest = after;
                        continue;
                    };
                    let mut folder = dir.to_string();
                    let mut file = first;
                    if two {
                        let Some((second, t)) = file_argument(tail) else {
                            rest = tail;
                            continue;
                        };
                        folder = format!("{dir}{}/", file.trim_end_matches('/'));
                        file = second;
                        tail = t;
                    }
                    rest = tail;
                    let found = (depth < MAX_DEPTH)
                        .then(|| {
                            let near = format!("{folder}{file}");
                            self.read_text(&near, "tex").or_else(|| {
                                (!folder.is_empty())
                                    .then(|| self.read_text(&file, "tex"))
                                    .flatten()
                            })
                        })
                        .flatten();
                    match found {
                        Some(t) => {
                            // A subfile is a document of its own: only its
                            // body belongs here.
                            let t = match (t.find("\\begin{document}"), t.find("\\end{document}")) {
                                (Some(a), Some(b)) if a < b => {
                                    t[a + "\\begin{document}".len()..b].to_string()
                                }
                                _ => t,
                            };
                            let page = name == "include";
                            out.push('\n');
                            if page {
                                out.push('\n');
                            }
                            self.include(&t, &folder, depth + 1, out)?;
                            out.push('\n');
                            if page {
                                out.push('\n');
                            }
                        }
                        // Parts of the TeX system itself are not missed.
                        None if file.ends_with(".sty") || file.starts_with("glyphtounicode") => {}
                        None => {
                            self.missing.borrow_mut().insert(file);
                        }
                    }
                }
                _ => {
                    out.push_str(&rest[..1 + name.len()]);
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        Ok(())
    }
}

/// `{file}` or a bare file name after `\input`.
fn file_argument(s: &str) -> Option<(String, &str)> {
    let t = s.trim_start_matches([' ', '\t', '\n', '\r']);
    if let Some(inner) = t.strip_prefix('{') {
        let end = inner.find('}')?;
        let name = inner[..end].trim();
        return (!name.is_empty() && !name.contains(['\\', '#']))
            .then(|| (name.to_string(), &inner[end + 1..]));
    }
    // `\input file` ends at a space or line end.
    if t.len() == s.len() {
        return None;
    }
    let end = t
        .find(|c: char| c.is_whitespace() || matches!(c, '\\' | '{' | '}' | '%'))
        .unwrap_or(t.len());
    (end > 0).then(|| (t[..end].to_string(), &t[end..]))
}

/// Environments whose text is taken letter by letter.
pub const VERBATIM: &[&str] = &[
    "verbatim",
    "verbatim*",
    "Verbatim",
    "BVerbatim",
    "lstlisting",
    "minted",
    "alltt",
    "filecontents",
    "filecontents*",
];

/// Where verbatim text starting at the beginning of `s` ends.
fn verbatim_end(s: &str) -> Option<usize> {
    if let Some(r) = s.strip_prefix("\\begin{") {
        let name = &r[..r.find('}')?];
        if !VERBATIM.contains(&name) {
            return None;
        }
        let close = format!("\\end{{{name}}}");
        return s.find(&close).map(|i| i + close.len());
    }
    let r = s
        .strip_prefix("\\verb*")
        .or_else(|| s.strip_prefix("\\verb"))
        .or_else(|| s.strip_prefix("\\lstinline"))?;
    let c = r.chars().next()?;
    // \url and \href are not verbatim, but `%` in an address is not a comment.
    if c.is_alphanumeric() || c.is_whitespace() || matches!(c, '{' | '[') {
        return None;
    }
    let body = &r[c.len_utf8()..];
    let end = body.find([c, '\n'])?;
    Some(s.len() - body.len() + end + c.len_utf8())
}

/// UTF-8, or else the Windows (Latin 1) letters older projects use.
pub fn decode(data: &[u8]) -> String {
    let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    let text = match std::str::from_utf8(data) {
        Ok(s) => s.to_string(),
        Err(_) => data
            .iter()
            .map(|&b| match b {
                0x80 => '€',
                0x85 => '…',
                0x91 => '‘',
                0x92 => '’',
                0x93 => '“',
                0x94 => '”',
                0x96 => '–',
                0x97 => '—',
                b => b as char,
            })
            .collect(),
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The complete documents in a zip, the most likely main file first.
fn main_files(files: &HashMap<String, Vec<u8>>) -> Vec<String> {
    let mut found: Vec<(i64, String)> = files
        .iter()
        .filter(|(n, d)| n.to_lowercase().ends_with(".tex") && d.len() <= MAX_TEXT)
        .filter_map(|(name, data)| {
            let text = decode(data);
            let live: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with('%'))
                .collect::<Vec<_>>()
                .join("\n");
            let class = live.find("\\documentclass").map(|i| &live[i..])?;
            if !live.contains("\\begin{document}") {
                return None;
            }
            let class: String = class.chars().take_while(|c| *c != '}').collect();
            let file = name.rsplit('/').next().unwrap_or(name).to_lowercase();
            let depth = name.matches('/').count() as i64;
            let mut score = (live.len() as i64 / 1000).min(200) - depth * 300;
            if class.contains("subfiles") || class.contains("standalone") {
                score -= 2000;
            }
            if class.contains("beamer") || class.contains("letter") {
                score -= 500;
            }
            if matches!(file.as_str(), "main.tex" | "thesis.tex" | "paper.tex") {
                score += 1000;
            }
            if [
                "cover", "response", "rebuttal", "supp", "letter", "readme", "doc",
            ]
            .iter()
            .any(|w| file.contains(w))
            {
                score -= 400;
            }
            Some((score, name.clone()))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    found.into_iter().map(|(_, n)| n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scrift-tex-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (f, t) in files {
            let p = dir.join(f);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, t).unwrap();
        }
        dir
    }

    #[test]
    fn files_are_put_in_place_and_comments_left_out() {
        let dir = folder(
            "include",
            &[
                (
                    "p/main.tex",
                    "A % gone\n  b 5\\% c \\verb|%x| \\input{ch/one}\\input ch/two.tex\nend",
                ),
                ("p/ch/one.tex", "ONE\\endinput never"),
                ("p/ch/two.tex", "TWO \\input{nowhere}"),
            ],
        );
        let p = Project::open(&dir.join("p/main.tex")).unwrap();
        let t = p.text().unwrap();
        let words: Vec<&str> = t.split_whitespace().collect();
        assert_eq!(
            words,
            ["A", "b", "5\\%", "c", "\\verb|%x|", "ONE", "TWO", "end"]
        );
        assert!(p.missing.borrow().contains("nowhere"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_outside_the_folder_is_read() {
        let dir = folder(
            "outside",
            &[
                (
                    "p/main.tex",
                    "\\input{../secret}\\input{/etc/hostname}\\input{main}",
                ),
                ("secret.tex", "SECRET"),
            ],
        );
        #[cfg(unix)]
        std::os::unix::fs::symlink(dir.join("secret.tex"), dir.join("p/link.tex")).unwrap();
        let p = Project::open(&dir.join("p/main.tex")).unwrap();
        // A file that includes itself stops too.
        assert!(!p.text().unwrap().contains("SECRET"));
        #[cfg(unix)]
        assert!(p.read("link.tex").is_none());
        assert!(p.outside.borrow().contains("../secret.tex"));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn older_letters_are_read() {
        assert_eq!(decode(b"K\xf8benhavn\r\n"), "København\n");
    }
}
