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
  tests/, examples/     converter and Word tests; command-line tools
app/                  The desktop app (Tauri 2)
  src/                  window UI in TypeScript (TipTap editor, ribbon,
                        preview, tables, references, comments, editing
                        together, updates)
  src-tauri/src/        Rust commands the UI calls: documents and saving,
                        reference library, shared editing
docs/GUIDE.md         user guide
docs/example/         the example document (made by core/examples/demo.rs)
docs/images/          screenshots for the README
scripts/release.ps1   build and publish a release from your PC
```

## Publishing a release (maintainers)

The usual way: raise the version in `app/src-tauri/tauri.conf.json`,
`app/package.json` and `app/src-tauri/Cargo.toml`, commit and push, then
push a tag with the same version:

```powershell
git tag v0.10.0
git push origin v0.10.0
```

GitHub then builds the installer, signs it and publishes the release
(about 20 minutes; see the Actions tab). Instead of the tag, you can also
start it on GitHub: Actions → Release → Run workflow, with *Publish a
release* ticked. This needs the repository secret
`TAURI_SIGNING_PRIVATE_KEY`, holding the update signing key.

Releases can also be built and published from your own PC:

1. Once: install the GitHub CLI (`winget install GitHub.cli`), reopen
   PowerShell and run `gh auth login`.
2. Raise the version in `app/src-tauri/tauri.conf.json`, `app/package.json`
   and `app/src-tauri/Cargo.toml`, then commit and push.
3. Run, from the repository folder:

   ```powershell
   .\scripts\release.ps1 -Key C:\path\to\scrift-update.key
   ```

   The script checks that everything is committed and pushed, builds the
   installer (about 10 minutes), signs it, writes `latest.json` and
   publishes both as a release of this repository. Installed copies offer
   the update the next time they start. Add `-BuildOnly` to just make the
   installer.

`-Key` is the update signing key, without a password. Installed copies
only accept updates signed with this key, so keep a copy of it somewhere
safe and never commit it.

GitHub can also build the installer: **Actions → Release → Run workflow**.
It never runs by itself; on a public repository it is free.

## The example document

`docs/example/Example paper.scrift` is made by an example program from a
figure PDF (all data invented):

```powershell
cargo run --example demo -- figure.pdf "docs/example/Example paper.scrift"
```
