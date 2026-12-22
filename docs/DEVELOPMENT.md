# Developing Scrift

## Build from source

You need Rust, Node.js LTS, Git, and the Visual Studio Build Tools with
"Desktop development with C++". On Windows:

```powershell
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
winget install Git.Git
winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Then run the app in development mode:

```powershell
git clone https://github.com/WillyBoj/Scrift.git
cd Scrift\app
npm install
npm run tauri dev
```

The first build compiles Typst and takes several minutes. After that, the
app starts in seconds and reloads when you change the code.

To make an installer (in `target\release\bundle\nsis`), run
`npm run tauri build`. Without the update signing key the installer is
still built, with a warning that the update file can't be signed.

The build folder (`target`) is about 3 GB. `cargo clean` empties it, and the
next build then takes a few minutes again.

To run the tests:

```powershell
cargo test --release -p scrift-core
cd app; npx tsc --noEmit
```

## Project layout

```
core/                 Rust library: the engine, with no window
  src/convert.rs        editor document (JSON) to Typst, with safe escaping
  src/template.rs       the set and show rules for a document's design
  src/layout.rs         designs, styles, page settings
  src/lib.rs            compile, preview pages, PDF and PDF/A export, figures
  src/package.rs        the .scrift file (a zip)
  src/assets.rs         image library
  src/bib.rs, refs.rs   reference library and citation styles
  src/docx.rs           Word copy;  src/docx_import.rs  Word import
  fonts/                bundled Source Serif 4 and Source Sans 3
  src/history.rs        earlier versions of a document
  src/locate.rs         click the preview to find the text
  src/starters.rs       the templates on the start screen
  tests/, examples/     converter and Word tests; command-line tools
app/                  The desktop app (Tauri 2)
  src/                  window UI in TypeScript (TipTap editor, ribbon,
                        preview, tables, references, comments, editing
                        together, updates)
  src-tauri/src/        Rust commands the UI calls: documents and saving,
                        reference library, shared editing, spelling
                        and grammar checking
docs/GUIDE.md         user guide (File → Help opens it on GitHub)
docs/FEATURES.md      every feature with pictures;  docs/INSTALL.md  installing
docs/example/         the example document (made by core/examples/demo.rs)
docs/images/          screenshots for the README, features and guide
```

## Publishing a release (maintainers)

Releases are built on GitHub's machines (free for a public repository).

1. Raise the version in `app/src-tauri/tauri.conf.json`, `app/package.json`
   and `app/src-tauri/Cargo.toml`, then commit and push.
2. On GitHub: **Actions → Release → Run workflow**, with *Publish a
   release* ticked. (Pushing a tag with the same version, such as
   `v0.10.0`, does the same.)

GitHub then builds the Windows installer, the Mac app (one `.dmg` for
Apple Silicon and Intel) and the Linux AppImage and `.deb`, signs the
updates, writes `latest.json` and publishes them as one release (about an
hour: the builds run one after the other, so each adds its files to the
same release). Installed copies offer the update the next time
they start. Left unticked, the run only builds: the installer and the
`.dmg` and the Linux files are on the run's page under Artifacts.

The Mac app is signed ad hoc only, not by Apple, so macOS asks people to
allow it once (see [INSTALL.md](INSTALL.md)). Signing it properly would need an Apple
Developer account.

Signing needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`: the update
signing key, without a password. Installed copies only accept updates
signed with this key, so keep a copy of it somewhere safe and never commit
it.

## The example document

`docs/example/Example paper.scrift` is made by an example program from a
figure PDF (all data invented):

```powershell
cargo run --example demo -- figure.pdf "docs/example/Example paper.scrift"
```
