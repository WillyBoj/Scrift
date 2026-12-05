# Scrift

**Write like in Word, publish like in LaTeX.**

Scrift is a desktop writing app for papers, reports and theses. You write
in a familiar Word-style editor, with a ribbon, styles, tables and comments,
and never see any markup. Every page is typeset by [Typst](https://typst.app),
so the PDF looks as if it came from LaTeX: proper hyphenation and spacing,
figures that stay vector, and numbering and references that are always right.

It was built for academic writing, starting with epidemiology papers that
have R or Stata figures and a Zotero library.

Version 0.9.0 · Windows 10 and 11 · [GPL-3.0 licence](LICENSE)

## What it does

- **Live typeset preview.** The real pages update beside the editor a moment
  after you stop typing. Only pages that changed are redrawn, so long
  documents stay fast.
- **Word-style editing.** You get styles (Title, Heading 1–4, Body text,
  Quote), fonts, sizes, colours, paragraph spacing and alignment, lists,
  find and replace, a navigation pane, zoom and dark mode.
- **Designs.** Paper, Journal, Thesis and Report restyle the whole document
  in one click. A style editor then lets you change every style, heading
  numbering, columns, margins, page numbers, and headers and footers.
- **Figures that stay sharp.** You can insert PDF, SVG or image figures, and
  PDF figures stay vector in the export. An image library remembers where
  each figure came from: when R or Stata writes a new version, one click
  brings it in.
- **Tables.** Tables support merged cells, shading, lines under rows and
  pasting from Excel. *Table → Design…* shows the table typeset as in the
  PDF and sets every line, font, alignment, cell space, column width (in
  cm, % or fitted to the text) and note; looks can be saved and reused.
  Column widths follow the text, so a wide Table 1 fits the page without
  breaking words; long tables can continue on the next page or go on a
  page turned sideways.
- **References.** Scrift links your Zotero library (Better BibTeX) and
  picks up its changes. You can insert citations, switch between Vancouver,
  APA, Harvard, Nature, IEEE and others, or use any journal's `.csl` file.
  A built-in reference manager adds sources by DOI or PubMed ID, or from
  `.bib` and `.ris` files.
- **Numbering and cross-references.** Figures, tables, equations and
  headings are numbered and cross-referenced automatically, and the table
  of contents and lists of figures and tables build themselves.
- **Equations and footnotes.** Equations are written in Typst math with a
  live preview, either in the text or numbered on their own line.
- **Comments.** Comments come with replies and Resolve, as in Word. They are
  never printed in the PDF.
- **Word in and out.** Scrift opens a `.docx` by converting it to a new
  document. It can also save an editable Word copy for co-authors, with
  real heading styles, captions, cross-references and comments.
- **Edit together through OneDrive.** Co-authors open the same file from a
  shared OneDrive folder, and their edits are merged automatically, also
  edits made offline. You see who else is there and where they are working,
  and a paragraph two people changed at once is marked for you to choose.
- **One file per document.** A `.scrift` file is a zip, like a `.docx`,
  holding the text, images, references and settings. Saving is automatic,
  and a crash never loses work.
- **Counts that fit the rules.** The word count can leave out the front
  page, captions, tables, references or any section you choose.
- **Spell checking** in English and Danish uses Windows' own spell checker.
  Typst's hyphenation follows the document language.
- **One-click PDF export.** The PDF goes to your Downloads folder, and
  *Export as…* saves a PDF, a PDF/A for archiving (as many universities
  require for theses) or a Word copy anywhere you like.

The [user guide](docs/GUIDE.md) goes through every feature and lists the
keyboard shortcuts.

## How it differs

| | Scrift | Word | LaTeX / Overleaf | Typst web app |
| --- | --- | --- | --- | --- |
| Writing | Word-style editor, no markup | Word-style editor | Markup | Markup |
| PDF quality | Typeset (Typst) | Word layout | Typeset | Typeset |
| Preview | Live typeset pages beside the text | What you see is the page | Compile to see | Live |
| Vector PDF figures | Yes, and they update from R/Stata | Converted or rasterised | Yes | Yes |
| Zotero | Linked library, any CSL style | Plugin | BibTeX export | BibTeX/YAML |
| Co-authors | Shared OneDrive file, or a Word copy | Native | Shared project online | Shared project online |
| Works offline | Yes, a local app | Yes | Overleaf: no | No |

In short, Scrift is for people who want LaTeX-quality output without
learning LaTeX, and who still need to swap Word files with co-authors and
journals. Scrift keeps your documents in ordinary files on your own PC
and uses no account or server.

## Install

1. Download **Scrift_…_x64-setup.exe** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
2. Run it. It installs for your user only, so you don't need administrator
   rights. The installer isn't code-signed yet, so Windows may say "Windows
   protected your PC". Click **More info → Run anyway**. To avoid the
   warning, right-click the downloaded file, choose **Properties**, tick
   **Unblock**, then run it.
3. Start Scrift from the Start menu, or double-click a `.scrift` file.

Scrift looks for new versions when it starts and offers them in a bar:
**Install and restart** saves your work first. To uninstall it, use Windows
Settings → Apps. Your documents are not touched.

## Not there yet

These are known gaps. Some are planned, and some are simply not built.

- **Windows only.** The code is cross-platform (Tauri), but macOS and Linux
  builds are not made or tested.
- **Unsigned installer.** Windows shows a warning the first time you run
  the installer.
- **No live co-editing.** Shared editing runs through OneDrive, so a
  co-author's changes appear when OneDrive has synced them (seconds to a
  minute), not as you type. Live typing with others' cursors would need a
  relay server and is planned for later.
- **No track changes.** Comments work, but there is no suggestion or
  track-changes mode like Word's.
- **Word round trip is one-way at a time.** Edits made in the Word copy
  don't flow back by themselves; you import the changed Word file as a new
  document. In the Word copy, equations are pictures. On import, text boxes
  are left out and Zotero fields become plain text (a report lists what
  was left behind).
- **Equations are typed, not built with buttons.** You write them in
  Typst's math notation (with a live preview and symbol buttons). There is
  no visual equation editor like Word's.
- **Two languages.** Spell checking, hyphenation and words like
  "Figure"/"Figur" cover English and Danish. The interface is in English.
- **Planned for later:** a drawing canvas for flowcharts (such as a STROBE
  diagram), a front page designer, and reordering sections by dragging in
  the navigation pane.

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

### Project layout

```
core/                 Rust library: the engine, with no window
  src/convert.rs        editor document (JSON) to Typst, with safe escaping
  src/template.rs       the set and show rules for a document's design
  src/layout.rs         designs, styles, page settings
  src/lib.rs            compile, preview pages, PDF export, figures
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
scripts/release.ps1   build and publish a release from your PC
```

### Publishing a release (maintainers)

Releases are built and published from your own PC, so they cost nothing.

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
It never runs by itself, and it uses Actions minutes while the repository
is private.

## Contributing

Bug reports and ideas are welcome as
[issues](https://github.com/WillyBoj/Scrift/issues). See
[CONTRIBUTING.md](CONTRIBUTING.md) before you open a pull request. Please
report security problems privately, as described in
[SECURITY.md](SECURITY.md).

## Licence and credits

Scrift is free software under the [GNU General Public License v3.0](LICENSE).
You may use, change and share it; if you share a changed version, it must
stay under the same licence with its source code available.

It is built on [Typst](https://typst.app) (typesetting),
[Tauri](https://tauri.app) (the app), [TipTap](https://tiptap.dev) and
ProseMirror (the editor), [Yjs](https://yjs.dev) (merging shared edits)
and [Hayagriva](https://github.com/typst/hayagriva) with CSL styles
(citations). The bundled Source Serif 4 and Source Sans 3 fonts are by
Adobe, under the [SIL Open Font License](core/fonts/LICENSE.md), and New
Computer Modern and Libertinus come with Typst under the same licence.
