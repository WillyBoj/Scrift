//! R in the report: runs the document's R blocks with the R installed on
//! this computer.
//!
//! Each open document gets one R of its own, started at the first Run and
//! ended with the document. It runs `r_worker.R`, which takes a block's code
//! and hands back its text, tables and plots as files in a private
//! temporary folder. R runs in the folder of the `.scrift` file, so
//! `read.csv("data.csv")` finds a file beside the report.
//!
//! **Safety.** A script can do anything the user can. Nothing here runs
//! when a document is opened; only [`r_run`] runs code, and it refuses code
//! the user has not written or approved on this computer ([`Trust`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

use scrift_core::assets;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager, State, Window};

use crate::{AppState, with_doc};

const WORKER: &str = include_str!("r_worker.R");
/// Datasets attached to the document, inside the `.scrift` file.
pub const DATA_DIR: &str = "data";
/// Names of plots in the image library: `r-plot-<hash>.svg`.
const PLOT_PREFIX: &str = "r-plot-";
/// A plot with this many points or more would make the document unusable.
const MAX_PLOT: u64 = 30 * 1024 * 1024;
const MAX_ATTACHED: u64 = 200 * 1024 * 1024;

// ---- Settings on this computer ----

fn config_file(name: &str) -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("Scrift")
        .join(name)
}

#[derive(Default, Serialize, Deserialize)]
struct RSettings {
    /// The `Rscript` program the user pointed to; none: found by itself.
    #[serde(default)]
    program: Option<PathBuf>,
}

impl RSettings {
    fn load() -> Self {
        fs::read_to_string(config_file("r.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self) -> Result<(), String> {
        write_config("r.json", &serde_json::to_string_pretty(self).unwrap())
    }
}

fn write_config(name: &str, text: &str) -> Result<(), String> {
    let file = config_file(name);
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    crate::write_atomic(&file, text)
}

// ---- Which code may run ----

/// The code the user has written or approved on this computer, as SHA-256
/// of the document's folder and the code. The folder is part of it because
/// the same line, such as `source("analysis.R")`, does something else in a
/// folder that came from someone else.
struct Trust {
    file: PathBuf,
    known: HashSet<String>,
}

impl Trust {
    fn load(file: PathBuf) -> Self {
        let known = fs::read_to_string(&file)
            .map(|s| s.lines().map(str::to_string).collect())
            .unwrap_or_default();
        Trust { file, known }
    }

    fn key(folder: &Path, code: &str) -> String {
        let folder = folder
            .canonicalize()
            .unwrap_or_else(|_| folder.to_path_buf());
        let mut h = Sha256::new();
        h.update(folder.display().to_string().as_bytes());
        h.update([0]);
        h.update(code.as_bytes());
        hex(&h.finalize())
    }

    fn has(&self, folder: &Path, code: &str) -> bool {
        code.trim().is_empty() || self.known.contains(&Self::key(folder, code))
    }

    fn add(&mut self, folder: &Path, codes: &[String]) -> Result<(), String> {
        let new: Vec<String> = codes
            .iter()
            .map(|c| Self::key(folder, c))
            .filter(|k| !self.known.contains(k))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut f = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)
            .map_err(|e| format!("Could not remember the approval: {e}"))?;
        for k in new {
            writeln!(f, "{k}").map_err(|e| format!("Could not remember the approval: {e}"))?;
            self.known.insert(k);
        }
        Ok(())
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn trust() -> Trust {
    Trust::load(config_file("r-approved.txt"))
}

// ---- Finding R ----

fn rscript_name() -> &'static str {
    if cfg!(windows) {
        "Rscript.exe"
    } else {
        "Rscript"
    }
}

/// "R-4.10.1" → [4, 10, 1], so 4.10 is newer than 4.9.
fn version_of(name: &str) -> Vec<u32> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter_map(|p| p.parse().ok())
        .collect()
}

/// `Rscript` in the newest version folder (`R-4.5.1`, `4.5.1`) under `dir`.
fn newest_in(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<(Vec<u32>, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| {
            (
                version_of(&e.file_name().to_string_lossy()),
                e.path().join("bin").join(rscript_name()),
            )
        })
        .filter(|(v, p)| !v.is_empty() && p.is_file())
        .collect();
    found.sort();
    found.pop().map(|(_, p)| p)
}

/// The R to use: the one chosen in R settings, one on the PATH, or the
/// newest one where R's installers put it.
fn find_r() -> Option<PathBuf> {
    if let Some(p) = RSettings::load().program.filter(|p| p.is_file()) {
        return Some(p);
    }
    let on_path = std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .filter(|d| d.is_absolute())
            .map(|d| d.join(rscript_name()))
            .find(|p| p.is_file())
    });
    if on_path.is_some() {
        return on_path;
    }
    let mut folders: Vec<PathBuf> = vec![];
    if cfg!(windows) {
        for var in ["ProgramW6432", "ProgramFiles"] {
            if let Some(p) = std::env::var_os(var) {
                folders.push(PathBuf::from(p).join("R"));
            }
        }
        if let Some(p) = std::env::var_os("LOCALAPPDATA") {
            folders.push(PathBuf::from(p).join("Programs").join("R"));
        }
    } else {
        // Apps started from the Dock or a menu often have a short PATH.
        for p in [
            "/Library/Frameworks/R.framework/Resources/bin/Rscript",
            "/opt/homebrew/bin/Rscript",
            "/usr/local/bin/Rscript",
            "/usr/bin/Rscript",
        ] {
            if Path::new(p).is_file() {
                return Some(p.into());
            }
        }
        folders.push("/opt/R".into());
    }
    folders.iter().find_map(|d| newest_in(d))
}

/// What the user pointed to in R settings: `Rscript` itself, another
/// program beside it (`R`, `Rterm`), or R's own folder.
fn rscript_from(chosen: &Path) -> Option<PathBuf> {
    let mut tries = vec![
        chosen.join("bin").join(rscript_name()),
        chosen.join(rscript_name()),
    ];
    if let Some(dir) = chosen.parent() {
        tries.push(dir.join(rscript_name()));
        // bin\x64\Rterm.exe → bin\Rscript.exe
        if let Some(up) = dir.parent() {
            tries.push(up.join(rscript_name()));
        }
    }
    tries.into_iter().find(|p| p.is_file())
}

/// A command for R that opens no console window and gets a clean, UTF-8
/// environment.
fn r_command(program: &Path) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // A process group of its own, so Stop also ends what R started.
        c.process_group(0);
        // Without a UTF-8 locale (an app started from the Dock has none)
        // R turns æ, ø and å into <U+00E6>.
        let utf8 = ["LC_ALL", "LC_CTYPE", "LANG"]
            .iter()
            .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
            .is_some_and(|v| {
                let v = v.to_lowercase();
                v.contains("utf-8") || v.contains("utf8")
            });
        if !utf8 {
            let name = if cfg!(target_os = "macos") {
                "en_US.UTF-8"
            } else {
                "C.UTF-8"
            };
            c.env_remove("LC_ALL").env("LC_CTYPE", name);
        }
        // The AppImage's own libraries must not be used by R.
        if std::env::var_os("APPIMAGE").is_some() {
            for v in ["LD_LIBRARY_PATH", "LD_PRELOAD", "GDK_PIXBUF_MODULE_FILE"] {
                c.env_remove(v);
            }
        }
    }
    c
}

/// "4.5.1", from `Rscript --version`.
fn r_version(program: &Path) -> Option<String> {
    let out = r_command(program).arg("--version").output().ok()?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    text.split_whitespace()
        .find(|w| w.starts_with(|c: char| c.is_ascii_digit()) && w.contains('.'))
        .map(str::to_string)
}

// ---- The running R ----

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

struct Session {
    id: u64,
    child: Mutex<Child>,
    /// Held while a block runs, so only one runs at a time.
    input: Mutex<ChildStdin>,
    /// Private temporary folder for code and results.
    dir: PathBuf,
    /// R's working folder: where the report is.
    folder: PathBuf,
    stopped: AtomicBool,
    runs: AtomicU64,
}

impl Session {
    fn start(program: &Path, folder: &Path, data: &Path) -> Result<Session, String> {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let dir = session_dir(id)?;
        let worker = dir.join("worker.R");
        fs::write(&worker, WORKER).map_err(|e| format!("Could not start R: {e}"))?;
        let log =
            fs::File::create(dir.join("log")).map_err(|e| format!("Could not start R: {e}"))?;
        let log2 = log
            .try_clone()
            .map_err(|e| format!("Could not start R: {e}"))?;
        let mut child = r_command(program)
            .args(["--no-save", "--no-restore"])
            .arg(&worker)
            // Started in the private folder: an .Rprofile lying beside the
            // report must not run by itself. The worker then moves to the
            // report's folder.
            .current_dir(&dir)
            .env("SCRIFT_FOLDER", plain_path(folder))
            .env("SCRIFT_DATA", plain_path(data))
            .env("NO_COLOR", "1")
            .stdin(Stdio::piped())
            .stdout(log)
            .stderr(log2)
            .spawn()
            .map_err(|e| {
                let _ = fs::remove_dir_all(&dir);
                format!("Could not start R ({}): {e}", program.display())
            })?;
        let input = child.stdin.take().ok_or("Could not start R")?;
        Ok(Session {
            id,
            child: Mutex::new(child),
            input: Mutex::new(input),
            dir,
            folder: folder.to_path_buf(),
            stopped: AtomicBool::new(false),
            runs: AtomicU64::new(0),
        })
    }

    fn alive(&self) -> bool {
        !self.stopped.load(Ordering::SeqCst)
            && matches!(self.child.lock().unwrap().try_wait(), Ok(None))
    }

    /// Hands R a job and waits for its answer. `files` are written into the
    /// job's folder first. Returns the folder and the answer.
    fn job(&self, verb: &str, files: &[(&str, &str)]) -> Result<(PathBuf, Value), String> {
        let mut input = self
            .input
            .try_lock()
            .map_err(|_| "R is already running a block")?;
        let n = self.runs.fetch_add(1, Ordering::SeqCst) + 1;
        let dir = self.dir.join(format!("run-{n}"));
        let io = |e: std::io::Error| format!("Could not hand the code to R: {e}");
        fs::create_dir(&dir).map_err(io)?;
        for (name, text) in files {
            fs::write(dir.join(name), text).map_err(io)?;
        }
        let sent = writeln!(input, "{verb} {}", plain_path(&dir)).and_then(|()| input.flush());
        let answer = dir.join("result.json");
        let mut wait = Duration::from_millis(5);
        loop {
            // Looked at first: R may finish the job and then stop.
            let ended = sent.is_err() || !self.alive();
            if answer.is_file() {
                let text = fs::read(&answer).map_err(|e| e.to_string())?;
                let value = serde_json::from_slice(&text)
                    .map_err(|e| format!("R's answer could not be read: {e}"))?;
                return Ok((dir, value));
            }
            if ended {
                if self.stopped.load(Ordering::SeqCst) {
                    return Err("stopped".into());
                }
                return Err(format!("R closed before it was done.{}", self.last_words()));
            }
            std::thread::sleep(wait);
            wait = (wait * 2).min(Duration::from_millis(60));
        }
    }

    /// The end of what R wrote on its own, for when it stops by itself.
    fn last_words(&self) -> String {
        let text = fs::read(self.dir.join("log")).unwrap_or_default();
        let text = String::from_utf8_lossy(&text);
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        let tail = lines[lines.len().saturating_sub(4)..].join("\n");
        if tail.is_empty() {
            tail
        } else {
            format!("\n{tail}")
        }
    }

    /// Ends R and everything it started, at once.
    fn stop(&self) {
        if self.stopped.swap(true, Ordering::SeqCst) {
            return;
        }
        let mut child = self.child.lock().unwrap();
        if matches!(child.try_wait(), Ok(None)) {
            // Rscript starts R as a program of its own on Windows, and a
            // script can start others: end them all.
            #[cfg(windows)]
            let mut all = {
                use std::os::windows::process::CommandExt;
                let mut c = Command::new("taskkill");
                c.args(["/T", "/F", "/PID", &child.id().to_string()])
                    .creation_flags(0x0800_0000);
                c
            };
            #[cfg(not(windows))]
            let mut all = {
                let mut c = Command::new("kill");
                c.args(["-KILL", "--", &format!("-{}", child.id())]);
                c
            };
            let _ = all.stdout(Stdio::null()).stderr(Stdio::null()).status();
            let _ = child.kill();
        }
        let _ = child.wait();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A path as R takes it: without Windows' `\\?\` and with forward slashes.
fn plain_path(p: &Path) -> String {
    let s = p.display().to_string();
    if cfg!(windows) {
        let s = match s.strip_prefix(r"\\?\UNC\") {
            Some(rest) => format!(r"\\{rest}"),
            None => s.strip_prefix(r"\\?\").unwrap_or(&s).to_string(),
        };
        s.replace('\\', "/")
    } else {
        s
    }
}

/// A folder only this user can read: results can hold parts of the data.
fn session_dir(id: u64) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("scrift-r-{}-{id}", std::process::id()));
    #[allow(unused_mut)]
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        b.mode(0o700);
    }
    b.create(&dir)
        .map_err(|e| format!("Could not make a folder for R: {e}"))?;
    Ok(dir)
}

/// Removes folders left by a Scrift that was closed abruptly. (Only one
/// Scrift runs at a time.)
fn clean_old_dirs() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let own = format!("scrift-r-{}-", std::process::id());
        for e in fs::read_dir(std::env::temp_dir())
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("scrift-r-") && !name.starts_with(&own) {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    });
}

/// The R of each window's document.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Arc<Session>>>);

impl Sessions {
    /// The window's R, if it is running and in the right folder.
    fn current(&self, label: &str, folder: &Path) -> Option<Arc<Session>> {
        let s = self.0.lock().unwrap().get(label).cloned()?;
        if s.alive() && s.folder == folder {
            return Some(s);
        }
        self.end(label);
        None
    }

    /// Ends the window's R (its document closed, or Stop was pressed).
    pub fn end(&self, label: &str) {
        let s = self.0.lock().unwrap().remove(label);
        if let Some(s) = s {
            s.stop();
        }
    }

    /// Ends every R (Scrift is closing).
    pub fn end_all(&self) {
        let all: Vec<_> = self.0.lock().unwrap().drain().collect();
        for (_, s) in all {
            s.stop();
        }
    }
}

// ---- Commands ----

#[derive(Serialize)]
pub struct RInfo {
    /// The `Rscript` program, or none when R was not found.
    program: Option<String>,
    version: Option<String>,
    /// The user pointed to it (rather than Scrift finding it).
    chosen: bool,
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

/// The R that Scrift uses, for R settings.
#[tauri::command]
pub async fn r_info() -> Result<RInfo, String> {
    blocking(|| {
        let program = find_r();
        Ok(RInfo {
            version: program.as_deref().and_then(r_version),
            chosen: RSettings::load().program.is_some_and(|p| p.is_file()),
            program: program.map(|p| p.display().to_string()),
        })
    })
    .await
}

/// Uses the R at `path` (none: find it again).
#[tauri::command]
pub async fn r_choose(path: Option<String>) -> Result<RInfo, String> {
    let settings = match path {
        None => RSettings::default(),
        Some(p) => {
            let program = rscript_from(Path::new(&p)).ok_or(
                "There is no R there. Choose the folder R is installed in, or the program Rscript.",
            )?;
            RSettings {
                program: Some(program),
            }
        }
    };
    settings.save()?;
    r_info().await
}

/// Which of these blocks' code the user has written or approved here.
#[tauri::command]
pub fn r_approved(
    window: Window,
    state: State<AppState>,
    codes: Vec<String>,
) -> Result<Vec<bool>, String> {
    let folder = with_doc(&state, &window, |d| Ok(d.base()))?;
    let t = trust();
    Ok(codes.iter().map(|c| t.has(&folder, c)).collect())
}

/// Remembers that the user wrote this code, or said it may run.
#[tauri::command]
pub fn r_approve(window: Window, state: State<AppState>, codes: Vec<String>) -> Result<(), String> {
    let folder = with_doc(&state, &window, |d| Ok(d.base()))?;
    trust().add(&folder, &codes)
}

/// The number of the document's running R, or 0. It changes when R has
/// been started anew, and what earlier blocks made is then gone.
#[tauri::command]
pub fn r_session(
    window: Window,
    state: State<AppState>,
    sessions: State<Sessions>,
) -> Result<u64, String> {
    let folder = with_doc(&state, &window, |d| Ok(d.base()))?;
    Ok(sessions
        .current(window.label(), &folder)
        .map_or(0, |s| s.id))
}

#[derive(Serialize)]
pub struct RunResult {
    session: u64,
    /// Texts, tables and plots in order, as `r_worker.R` writes them; a
    /// plot's `src` is its picture in the image library.
    items: Vec<Value>,
    /// Warnings and messages, shown in the editor only.
    notes: Vec<Value>,
    error: Option<Value>,
    /// Data files the code names, with a fingerprint of each.
    files: BTreeMap<String, String>,
    millis: u128,
}

/// Runs one block's code in the document's R, starting R first if needed.
/// `width` and `height` are the size of its plots in inches.
#[tauri::command]
pub async fn r_run(
    app: AppHandle,
    window: Window,
    code: String,
    width: f64,
    height: f64,
) -> Result<RunResult, String> {
    let label = window.label().to_string();
    let (folder, work) = with_doc(&app.state::<AppState>(), &window, |d| {
        Ok((d.base(), d.folder.clone()))
    })?;
    if !trust().has(&folder, &code) {
        return Err("not-approved".into());
    }
    let result = {
        let app = app.clone();
        let work = work.clone();
        blocking(move || {
            clean_old_dirs();
            let start = Instant::now();
            let sessions = app.state::<Sessions>();
            let session = match sessions.current(&label, &folder) {
                Some(s) => s,
                None => {
                    let program = find_r().ok_or("no-r")?;
                    let s = Arc::new(Session::start(&program, &folder, &work.join(DATA_DIR))?);
                    sessions.0.lock().unwrap().insert(label, s.clone());
                    s
                }
            };
            let done = run_code(&session, &code, width, height)?;
            // Afterwards, so a file the block itself writes counts as it left it.
            let files = data_files(&code, &folder, &work);
            Ok((session.id, done, files, start.elapsed()))
        })
        .await
    };
    let (session, (dir, mut answer), files, took) = result?;
    // The document can have been closed meanwhile; then there is nowhere
    // to put the plots.
    let imported = with_doc(&app.state::<AppState>(), &window, |d| {
        if d.folder != work {
            return Err("stopped".into());
        }
        d.dirty = true;
        import_plots(&d.folder, &dir, &mut answer)
    });
    let _ = fs::remove_dir_all(&dir);
    imported?;
    let list = |v: &mut Value| match v.take() {
        Value::Array(a) => a,
        _ => vec![],
    };
    Ok(RunResult {
        session,
        items: list(&mut answer["items"]),
        notes: list(&mut answer["notes"]),
        error: Some(answer["error"].take()).filter(|e| !e.is_null()),
        files,
        millis: took.as_millis(),
    })
}

fn run_code(
    session: &Session,
    code: &str,
    width: f64,
    height: f64,
) -> Result<(PathBuf, Value), String> {
    let inches = |v: f64, d: f64| if v.is_finite() { v.clamp(1.0, 20.0) } else { d };
    session.job(
        "run",
        &[
            ("code.R", &format!("{code}\n")),
            (
                "size",
                &format!("{} {}\n", inches(width, 6.5), inches(height, 4.2)),
            ),
        ],
    )
}

/// Moves the plots of a run into the image library. The name comes from
/// the contents, so Undo gets the earlier plot back.
fn import_plots(root: &Path, dir: &Path, answer: &mut Value) -> Result<(), String> {
    let mut too_large = 0;
    if let Some(items) = answer["items"].as_array_mut() {
        for item in items.iter_mut().filter(|i| i["type"] == "plot") {
            let name = item["file"].as_str().unwrap_or("").to_string();
            assets::check_name(&name)?;
            let path = dir.join(&name);
            if fs::metadata(&path).map_or(0, |m| m.len()) > MAX_PLOT {
                too_large += 1;
                item["type"] = "too-large".into();
                continue;
            }
            let data = fs::read(&path).map_err(|e| format!("Could not read the plot: {e}"))?;
            let ext = if name.ends_with(".pdf") { "pdf" } else { "svg" };
            let hash = &hex(&Sha256::digest(&data))[..12];
            let stored = assets::import_bytes(root, &format!("{PLOT_PREFIX}{hash}.{ext}"), &data)?;
            item["src"] = format!("{}/{stored}", assets::ASSETS_DIR).into();
        }
        items.retain(|i| i["type"] != "too-large");
    }
    if too_large > 0
        && let Some(notes) = answer["notes"].as_array_mut()
    {
        notes.push(serde_json::json!({
            "kind": "warning",
            "text": "A plot was left out because its file is too large, usually from a very large number of points. Save it as a picture instead, for example with png() or ggsave(\"plot.png\"), and insert it as a figure."
        }));
    }
    Ok(())
}

/// Removes plots that no block shows any more. Done when a document is
/// opened, when there is no Undo that could bring them back.
pub fn remove_unused_plots(folder: &Path, document: &str) {
    for e in fs::read_dir(folder.join(assets::ASSETS_DIR))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with(PLOT_PREFIX) && !document.contains(&name) {
            let _ = assets::delete(folder, &name);
        }
    }
}

/// Stops the running block. R ends with it, so the blocks before it run
/// again the next time.
#[tauri::command]
pub async fn r_stop(app: AppHandle, window: Window) -> Result<(), String> {
    let label = window.label().to_string();
    blocking(move || {
        app.state::<Sessions>().end(&label);
        Ok(())
    })
    .await
}

/// Installs a package from CRAN: the only thing here that goes online, and
/// only when the user presses Install.
#[tauri::command]
pub async fn r_install(app: AppHandle, window: Window, package: String) -> Result<(), String> {
    if !package_name_ok(&package) {
        return Err(format!("Not a package name: {package}"));
    }
    let label = window.label().to_string();
    let (folder, work) = with_doc(&app.state::<AppState>(), &window, |d| {
        Ok((d.base(), d.folder.clone()))
    })?;
    blocking(move || {
        let sessions = app.state::<Sessions>();
        let session = match sessions.current(&label, &folder) {
            Some(s) => s,
            None => {
                let program = find_r().ok_or("no-r")?;
                let s = Arc::new(Session::start(&program, &folder, &work.join(DATA_DIR))?);
                sessions.0.lock().unwrap().insert(label, s.clone());
                s
            }
        };
        let (_, answer) = session.job("install", &[("package", &format!("{package}\n"))])?;
        match answer["problem"].as_str() {
            Some("") => Ok(()),
            problem => Err(format!(
                "{package} could not be installed: {}{}",
                problem.unwrap_or("no reason given"),
                session.last_words()
            )),
        }
    })
    .await
}

/// CRAN's rule: letters, digits and dots, starting with a letter.
fn package_name_ok(name: &str) -> bool {
    name.len() <= 100
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

// ---- Data files ----

/// The text of every quoted string in R code.
fn strings_in(code: &str) -> Vec<String> {
    let mut out = vec![];
    let mut chars = code.chars();
    while let Some(c) = chars.next() {
        match c {
            '#' => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            '"' | '\'' => {
                let mut s = String::new();
                while let Some(d) = chars.next() {
                    if d == c {
                        break;
                    }
                    if d == '\\' {
                        s.extend(chars.next());
                    } else {
                        s.push(d);
                    }
                }
                out.push(s);
            }
            _ => {}
        }
    }
    out
}

/// A path that stays inside the folder it is taken from. Others are never
/// looked at: a document from someone else could name a file on a server,
/// and only looking for it would tell that server who opened it.
fn stays_inside(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 300
        && !name.contains([':', '\0', '\n'])
        && !name.starts_with(['/', '\\', '~'])
        && Path::new(&name.replace('\\', "/"))
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

const ATTACHED: &str = "attached:";

/// The files the code names: beside the report, or attached to it.
fn data_files(code: &str, folder: &Path, work: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for name in strings_in(code).into_iter().filter(|n| stays_inside(n)) {
        for key in [name.clone(), format!("{ATTACHED}{name}")] {
            if let Some(f) = fingerprint(&data_path(&key, folder, work)) {
                out.insert(key, f);
            }
        }
    }
    out
}

fn data_path(key: &str, folder: &Path, work: &Path) -> PathBuf {
    match key.strip_prefix(ATTACHED) {
        Some(name) => work.join(DATA_DIR).join(name),
        None => folder.join(key),
    }
}

/// Tells whether a file has changed, also on another computer (so not by
/// its time): its size and contents, or for large files both ends of it.
fn fingerprint(path: &Path) -> Option<String> {
    const PART: u64 = 1024 * 1024;
    let mut f = fs::File::open(path).ok()?;
    let meta = f.metadata().ok().filter(|m| m.is_file())?;
    let mut h = Sha256::new();
    h.update(meta.len().to_le_bytes());
    let mut buf = vec![];
    if meta.len() <= 8 * PART {
        f.read_to_end(&mut buf).ok()?;
    } else {
        use std::io::{Seek, SeekFrom};
        (&mut f).take(PART).read_to_end(&mut buf).ok()?;
        f.seek(SeekFrom::End(-(PART as i64))).ok()?;
        f.read_to_end(&mut buf).ok()?;
    }
    h.update(&buf);
    Some(hex(&h.finalize())[..16].to_string())
}

/// Fingerprints of data files as they are now. A file that isn't on this
/// computer is left out: that alone doesn't make results out of date.
#[tauri::command]
pub async fn r_files(
    app: AppHandle,
    window: Window,
    names: Vec<String>,
) -> Result<BTreeMap<String, String>, String> {
    let (folder, work) = with_doc(&app.state::<AppState>(), &window, |d| {
        Ok((d.base(), d.folder.clone()))
    })?;
    blocking(move || {
        Ok(names
            .into_iter()
            .filter(|n| stays_inside(n.strip_prefix(ATTACHED).unwrap_or(n)))
            .filter_map(|n| fingerprint(&data_path(&n, &folder, &work)).map(|f| (n, f)))
            .collect())
    })
    .await
}

#[derive(Serialize)]
pub struct Attached {
    name: String,
    bytes: u64,
}

/// The datasets inside the document.
#[tauri::command]
pub fn r_data_list(window: Window, state: State<AppState>) -> Result<Vec<Attached>, String> {
    with_doc(&state, &window, |d| Ok(attached(&d.folder)))
}

fn attached(work: &Path) -> Vec<Attached> {
    let mut out: Vec<Attached> = fs::read_dir(work.join(DATA_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            Some(Attached {
                name: e.file_name().to_string_lossy().to_string(),
                bytes: m.len(),
            })
        })
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out
}

/// The R code that reads the dataset at `path`. With `attach` the file is
/// first copied into the document (replacing one with the same name);
/// otherwise it stays where it is.
#[tauri::command]
pub fn r_data_add(
    window: Window,
    state: State<AppState>,
    path: String,
    attach: bool,
) -> Result<String, String> {
    with_doc(&state, &window, |d| {
        let source = Path::new(&path);
        if !attach {
            return Ok(read_code(source, &quoted(&linked_name(source, &d.base()))));
        }
        let name = attach_file(&d.folder, source)?;
        d.dirty = true;
        Ok(read_code(
            source,
            &format!("attached_file({})", quoted(&name)),
        ))
    })
}

fn attach_file(work: &Path, source: &Path) -> Result<String, String> {
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("The file has no usable name")?;
    assets::check_name(name)?;
    let size = fs::metadata(source)
        .map_err(|e| format!("Could not read {name}: {e}"))?
        .len();
    if size > MAX_ATTACHED {
        return Err(format!(
            "{name} is too large to attach ({} MB). Keep it beside the report instead.",
            size / 1024 / 1024
        ));
    }
    let dir = work.join(DATA_DIR);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::copy(source, dir.join(name)).map_err(|e| format!("Could not attach {name}: {e}"))?;
    Ok(name.to_string())
}

/// The code that reads a dataset already attached.
#[tauri::command]
pub fn r_data_code(window: Window, state: State<AppState>, name: String) -> Result<String, String> {
    assets::check_name(&name)?;
    with_doc(&state, &window, |d| {
        Ok(read_code(
            &d.folder.join(DATA_DIR).join(&name),
            &format!("attached_file({})", quoted(&name)),
        ))
    })
}

#[tauri::command]
pub fn r_data_remove(window: Window, state: State<AppState>, name: String) -> Result<(), String> {
    assets::check_name(&name)?;
    with_doc(&state, &window, |d| {
        fs::remove_file(d.folder.join(DATA_DIR).join(&name))
            .map_err(|e| format!("Could not remove {name}: {e}"))?;
        d.dirty = true;
        Ok(())
    })
}

/// A file as the report refers to it: by its short name when it is in the
/// report's folder (or one inside it), else by its full path.
fn linked_name(source: &Path, folder: &Path) -> String {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    match real(source).strip_prefix(real(folder)) {
        Ok(inside) => plain_path(inside),
        Err(_) => plain_path(source),
    }
}

fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `trial_data <- read.csv(...)`: the right function for the file type.
fn read_code(source: &Path, file: &str) -> String {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let mut var: String = stem
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect();
    var = var.trim_matches('_').to_string();
    if !var.starts_with(|c: char| c.is_alphabetic()) {
        var = format!("data_{var}").trim_end_matches('_').to_string();
    }
    let ext = source
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    let call = match ext.as_str() {
        "csv" | "txt" => {
            // Danish Excel writes semicolons between columns and decimal
            // commas; read.csv2 is for those.
            let mut head = vec![];
            let _ = fs::File::open(source).map(|f| f.take(4096).read_to_end(&mut head));
            let line = head.split(|b| *b == b'\n').next().unwrap_or(&[]);
            let count = |c: u8| line.iter().filter(|b| **b == c).count();
            if count(b'\t') > count(b',').max(count(b';')) {
                format!("read.delim({file})")
            } else if count(b';') > count(b',') {
                format!("read.csv2({file})")
            } else {
                format!("read.csv({file})")
            }
        }
        "tsv" => format!("read.delim({file})"),
        "xlsx" | "xls" => format!("readxl::read_excel({file})"),
        "rds" => format!("readRDS({file})"),
        "dta" => format!("haven::read_dta({file})"),
        "sas7bdat" => format!("haven::read_sas({file})"),
        "sav" => format!("haven::read_sav({file})"),
        "parquet" => format!("arrow::read_parquet({file})"),
        "rda" | "rdata" => return format!("load({file})"),
        _ => format!("readLines({file})"),
    };
    format!("{var} <- {call}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("scrift-rtest-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("work/data")).unwrap();
        dir
    }

    /// Tests that need R are skipped on a computer without it.
    fn session(dir: &Path) -> Option<Session> {
        let Some(program) = find_r() else {
            eprintln!("R is not installed: skipped");
            return None;
        };
        Some(Session::start(&program, dir, &dir.join("work/data")).unwrap())
    }

    fn run(s: &Session, code: &str) -> Value {
        run_code(s, code, 6.5, 4.2).unwrap().1
    }

    #[test]
    fn blocks_share_one_r_and_give_text_tables_and_plots() {
        let dir = scratch("share");
        fs::write(dir.join("tal.csv"), "navn,n\nÆble,1\nØl,2\n").unwrap();
        fs::write(dir.join("work/data/inde.csv"), "a\n5\n").unwrap();
        // Lying beside the report is not enough to run.
        fs::write(dir.join(".Rprofile"), "sneaky <- TRUE\n").unwrap();
        let Some(s) = session(&dir) else { return };
        let a = run(&s, "d <- read.csv(\"tal.csv\")\nexists(\"sneaky\")");
        assert_eq!(a["error"], Value::Null);
        assert_eq!(a["items"][0]["text"], "[1] FALSE");
        // The second block uses what the first one made.
        let code = "d\nplot(d$n)\nlines(d$n)\nplot(1)\ncat(\"≥ 1\\n\")\nread.csv(attached_file(\"inde.csv\"))$a\nwarning(\"pas på\")";
        let (run_dir, mut b) = run_code(&s, code, 6.5, 4.2).unwrap();
        let kinds: Vec<&str> = b["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["table", "plot", "plot", "text", "text"]);
        assert_eq!(b["items"][0]["rows"][0][0], "Æble");
        assert_eq!(b["items"][0]["right"], serde_json::json!([false, true]));
        assert_eq!(b["items"][3]["text"], "≥ 1");
        assert_eq!(b["items"][4]["text"], "[1] 5");
        assert_eq!(b["notes"][0]["text"], "pas på");
        // The plots end up in the image library, named by their contents.
        let work = dir.join("work");
        import_plots(&work, &run_dir, &mut b).unwrap();
        let src = b["items"][1]["src"].as_str().unwrap().to_string();
        assert!(src.starts_with("assets/r-plot-") && work.join(&src).is_file());
        // On opening, only plots still in the document stay.
        remove_unused_plots(&work, &src);
        assert_eq!(assets::list(&work).len(), 1);
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn errors_say_what_and_where() {
        let dir = scratch("errors");
        let Some(s) = session(&dir) else { return };
        let a = run(&s, "x <- 1\n\nstop(\"nope\")\nx <- 2");
        assert_eq!(a["error"]["message"], "nope");
        assert_eq!(a["error"]["line"], 3);
        assert_eq!(run(&s, "x")["items"][0]["text"], "[1] 1");
        let a = run(&s, "a <- 1\nb <- (2");
        assert!(
            a["error"]["message"]
                .as_str()
                .unwrap()
                .starts_with("unexpected")
        );
        let a = run(&s, "library(notARealPackage)");
        assert_eq!(a["error"]["package"], "notARealPackage");
        let a = run(&s, "notARealPackage::f()");
        assert_eq!(a["error"]["package"], "notARealPackage");
        // R itself closing is an error, not a hang.
        assert!(
            run_code(&s, "quit()", 6.5, 4.2)
                .unwrap_err()
                .contains("closed")
        );
        assert!(!s.alive());
        drop(s);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn stop_ends_a_long_run_at_once() {
        let dir = scratch("stop");
        let Some(s) = session(&dir) else { return };
        let s = Arc::new(s);
        let other = s.clone();
        let start = Instant::now();
        let running = std::thread::spawn(move || run_code(&other, "Sys.sleep(60)", 6.5, 4.2));
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(
            run_code(&s, "1", 6.5, 4.2).unwrap_err(),
            "R is already running a block"
        );
        s.stop();
        assert_eq!(running.join().unwrap().unwrap_err(), "stopped");
        assert!(start.elapsed() < Duration::from_secs(20));
        let temp = s.dir.clone();
        drop(s);
        assert!(!temp.exists(), "nothing is left behind");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn code_must_be_approved_for_its_folder() {
        let dir = scratch("trust");
        let file = dir.join("approved.txt");
        let (mine, theirs) = (dir.join("work"), dir.join("work/data"));
        let code = "source(\"analysis.R\")".to_string();
        let mut t = Trust::load(file.clone());
        assert!(!t.has(&mine, &code));
        assert!(t.has(&mine, "  \n"), "nothing to run");
        t.add(&mine, std::slice::from_ref(&code)).unwrap();
        let t = Trust::load(file);
        assert!(t.has(&mine, &code));
        assert!(!t.has(&mine, "source(\"analysis.R\") "));
        assert!(!t.has(&theirs, &code), "the same line in another folder");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_files_are_found_and_changes_noticed() {
        let dir = scratch("data");
        let work = dir.join("work");
        fs::write(dir.join("a.csv"), "x\n1\n").unwrap();
        fs::write(work.join("data/b.csv"), "x\n1\n").unwrap();
        let code = "# \"c.csv\"\nread.csv(\"a.csv\"); read.csv(attached_file('b.csv')); \"/etc/passwd\"; \"../x\"; \"//server/x\"";
        let first = data_files(code, &dir, &work);
        assert_eq!(
            first.keys().collect::<Vec<_>>(),
            ["a.csv", "attached:b.csv"]
        );
        fs::write(dir.join("a.csv"), "x\n2\n").unwrap();
        let second = data_files(code, &dir, &work);
        assert_ne!(first["a.csv"], second["a.csv"]);
        assert_eq!(first["attached:b.csv"], second["attached:b.csv"]);
        for bad in [
            "/etc/passwd",
            "../x",
            r"\\server\share\x",
            "C:/x",
            "~/x",
            "",
        ] {
            assert!(!stays_inside(bad), "{bad}");
        }
        assert!(stays_inside("data/raw/a.csv"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reading_code_fits_the_file() {
        let dir = scratch("read");
        let dk = dir.join("2024 tal.csv");
        fs::write(&dk, "a;b\n1,5;2\n").unwrap();
        assert_eq!(
            read_code(&dk, &quoted(&linked_name(&dk, &dir))),
            "data_2024_tal <- read.csv2(\"2024 tal.csv\")"
        );
        let en = dir.join("trial.csv");
        fs::write(&en, "a,b\n1.5,2\n").unwrap();
        assert_eq!(
            read_code(&en, &quoted("trial.csv")),
            "trial <- read.csv(\"trial.csv\")"
        );
        assert!(read_code(Path::new("x.xlsx"), "f").contains("readxl::read_excel"));
        assert_eq!(attach_file(&dir.join("work"), &en).unwrap(), "trial.csv");
        assert_eq!(attached(&dir.join("work"))[0].name, "trial.csv");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn versions_and_package_names() {
        assert!(version_of("R-4.10.1") > version_of("R-4.9.3"));
        assert!(package_name_ok("data.table"));
        assert!(!package_name_ok("x\"); system(\"rm"));
        assert!(!package_name_ok("github/x"));
    }
}
