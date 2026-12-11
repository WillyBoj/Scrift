<img src="docs/images/logo.svg" alt="" width="64" align="right">


# Scrift

Scrift is a desktop writing app for papers, reports and theses. You write
in an editor that works like Word, and the document is typeset with
[Typst](https://typst.app), so the PDF looks like it came from LaTeX. The
typeset pages are shown next to the editor while you write.

![The editor on the left and the typeset pages on the right](docs/images/editor.png)

Windows 10 and 11, macOS 11 or newer, and Linux · [Download](https://github.com/WillyBoj/Scrift/releases/latest) · [User guide](docs/GUIDE.md) · [GPL-3.0](LICENSE)

## The problem

- **Word** is easy to write in, but keeping a long document consistent is
  hard. Heading numbering and styles rarely behave as I want, PDF
  figures can't be inserted as vector graphics, and a good quality PDF usually needs Acrobat.
- **LaTeX** gives a very good result, but you write code, wait to see the
  output, and co-authors who use Word can't easily take part.

Scrift tries to combine the two: editing as in Word, and layout and output
as in LaTeX, without writing any code.


## What it does

**Writing.** A Word-style editor with a ribbon, styles (Title, Heading 1–4,
Body text, Quote), fonts, lists, footnotes, comments, track changes, find
and replace, and a navigation pane. Documents are single `.scrift` files that save
automatically. The app has light and dark modes and a choice of colours.

**Layout.** A design (Paper, Journal, Thesis or Report) sets fonts, headings,
margins and columns for the whole document, and each style can be adjusted.
Headings, figures, tables and equations are numbered and cross-referenced
automatically, and the table of contents builds itself.

![The example in the Journal design, in two columns](docs/images/designs.png)

**Figures.** Figures can be PDF, SVG or images. PDF figures from R, Stata
or Python stay vector graphics in the output. An image library keeps track
of where each figure came from, so a new version can be brought in when
the analysis changes, and can crop a picture without changing the file.

<img src="docs/images/library.png" alt="The image library beside the document" width="640">

**Tables.** Merged cells, three-line academic tables, shading and lines
under rows. Table → Design shows the table as it will be typeset and sets
lines, fonts, alignment, column widths and notes. Column widths are fitted
to the text, so wide tables fit the page.

![The table designer](docs/images/table-design.png)

**Front pages.** Insert → Front page puts a title page at the start, from
a template: thesis (on A4 or B5 paper), classic, report, modern, or a
journal-style title block. You fill in the title, authors,
supervisors, institution and date, add your own logo, and see the page
as you type. Your own versions can be kept as templates for later.

![The front page dialog](docs/images/front-page.png)

**CVs.** File → New CV makes a CV from a form: header with photo and
contact details, then sections of entries, text, skills (with years of
experience if you like), languages, short lists and publications from the
reference library. Four designs to start from (Ink, Margin, Bold, Column),
and every part of the layout can be changed: one column, a sidebar on
either side or two columns, which section goes where, colours, fonts,
headings, photo or none. One CV can hold several versions, such as a full
one and a one-page one, each with its own layout and its own choice of
what is shown, while the text is written once. CVs are exported as PDF.

![The four CV designs](docs/images/cv-designs.png)

**Drawings.** Insert → Drawing makes flowcharts such as a STROBE or
CONSORT participant flow, with ready-made starting points. Arrows stay
attached to the boxes when they are moved. The drawing is typeset as a
vector figure in the document's font, with a caption and number like any
other figure, and can be opened and changed again later.

![The drawing editor](docs/images/drawing.png)

**References.** A Zotero library (exported with Better BibTeX) can be
linked and stays up to date, and references can also be added by DOI,
PubMed ID, ISBN (books), from `.bib` or `.ris` files, or by hand. Citation styles include
Vancouver, APA, Harvard, Nature and IEEE, or any journal's `.csl` file.

![The reference library](docs/images/references.png)

**Export.** Export PDF saves the PDF to Downloads. Export as can also make a
PDF/A for archiving, which some universities require for theses, and an
editable Word copy. Word files can be opened too; they are converted into
a new document. Comments and tracked changes go both ways, so a
supervisor's changes made in Word come in as suggestions to accept or
reject.

![Two pages of the exported PDF](docs/images/pdf.png)

**Editing together.** A document in a shared OneDrive folder can be edited
by several people. One person turns on Edit together, and anyone who opens
the file after that joins. Edits are merged a few seconds after they sync,
including edits made offline. Other sync services such as Google Drive
should work the same way but haven't been tested.

![Two people editing the same document](docs/images/together.png)

There is an example document with invented data in
[docs/example](docs/example/Example%20paper.scrift).

## Install
### Status
Currently the exe installer is not signed and therefore you'll most likely get a "windows protected your pc from letting a unknown app start" first time you run the installer. 
You should of course never trust anyhting that haven't been verified or that you are not confident is safe to run.

If you trust the application you can for now, when the windows notifications pops up, press "more info" and then you get the possibility to press "run anyway" which will initialise the installation. 

For mac applications, it runs on both Apple Silicon and Intel Macs (macOS 11 or newer). Tbh i have no idea if it works i don't have a mac...
Upon launching the install for the first time macOS will probably say it can't check the app and won't open it: click Done, then go to System Settings → Privacy & Security, scroll down to the message about Scrift and click Open Anyway. After that it opens normally.

### Why the warnings?

Scrift is a hobby project. It isn't signed with a Microsoft or Apple
developer certificate, because that costs money every year and takes time
and paperwork that I don't want to spend on a free spare-time project. That
is why Windows and macOS warn you the first time you open it. The source
code is all here, so you can see what it does, or build it yourself.

Scrift is provided as it is, without any warranty. You use it on your own
responsibility, so keep backups of work that matters.

### Windows

1. Download **Scrift_…_x64-setup.exe** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
2. Run it. It installs for your user only. Windows may show "Windows
   protected your PC": click **More info → Run anyway**.
3. Start Scrift from the Start menu, or double-click a `.scrift` file.

### Mac

1. Download **Scrift_…_universal.dmg** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
   It runs on both Apple Silicon and Intel Macs (macOS 11 or newer).
2. Open it and drag **Scrift** into **Applications**.
3. Open Scrift. The first time, macOS says it can't check the app and
   won't open it: click **Done**, then go to **System Settings → Privacy &
   Security**, scroll down to the message about Scrift and click **Open
   Anyway**. After that it opens normally.
4. If macOS instead says that Scrift "is damaged and can't be opened",
   open Terminal and run:
   ```
   xattr -dr com.apple.quarantine /Applications/Scrift.app
   ```
   then open Scrift again.

### Linux

Two choices, both in the
[latest release](https://github.com/WillyBoj/Scrift/releases/latest), for
64-bit PCs (x86-64):

- **Scrift_…_amd64.AppImage** runs on most distributions and updates
  itself. Make it executable and run it:
  ```
  chmod +x Scrift_*_amd64.AppImage
  ./Scrift_*_amd64.AppImage
  ```
  If it says FUSE is missing, install `libfuse2` (on Ubuntu 22.04 and
  newer: `sudo apt install libfuse2t64` or `libfuse2`).
- **Scrift_…_amd64.deb** installs Scrift on Ubuntu, Debian and the like,
  with a menu entry and `.scrift` files opening in it:
  ```
  sudo apt install ./Scrift_*_amd64.deb
  ```
  A new version is installed the same way.

Spell checking on Linux uses the system's dictionaries (hunspell); install
`hunspell-da` for Danish.

Scrift checks for new versions when it starts, on Windows, Mac and the
Linux AppImage.


## Build it yourself

If you'd rather not run the ready-made installer, you can build Scrift from
its source code on your own computer. It takes about half an hour the first
time, mostly waiting while Typst is compiled, and about 3 GB of disk space.

**1. Install the tools** (once):

- **Everywhere:** [Rust](https://rustup.rs) (1.85 or newer) and
  [Node.js](https://nodejs.org) 22 LTS, plus [Git](https://git-scm.com).
- **Windows:** the Visual Studio Build Tools with *Desktop development with
  C++*. WebView2 is already part of Windows 10 and 11. In a terminal:
  ```powershell
  winget install Rustlang.Rustup
  winget install OpenJS.NodeJS.LTS
  winget install Git.Git
  winget install Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
  ```
- **Mac:** Apple's command line tools (`xcode-select --install`), then Rust
  from [rustup.rs](https://rustup.rs) and Node.js from
  [nodejs.org](https://nodejs.org) (or `brew install rustup node`).
- **Linux:** a C compiler and the WebKitGTK libraries. On Ubuntu or
  Debian:
  ```
  sudo apt install build-essential curl wget file libssl-dev libxdo-dev \
    libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
  ```
  On Fedora: `sudo dnf install webkit2gtk4.1-devel openssl-devel curl wget
  file libxdo-devel libappindicator-gtk3-devel librsvg2-devel` and
  `sudo dnf group install c-development`. On Arch: `sudo pacman -S
  webkit2gtk-4.1 base-devel curl wget file openssl xdotool
  libappindicator-gtk3 librsvg`.

**2. Get the code and build it:**

```
git clone https://github.com/WillyBoj/Scrift.git
cd Scrift/app
npm ci
npm run tauri build
```

`npm ci` installs exactly the package versions the project has checked
(from `package-lock.json`); `npm install` works too. On a Mac use
`npm run tauri build -- --bundles app,dmg`, and on Linux
`npm run tauri build -- --bundles appimage,deb` (or just `deb`), because
the plain command makes the Windows installer.

**3. Find the result** in `target/release/bundle/` at the top of the
`Scrift` folder:

| System | What you get | Where |
| --- | --- | --- |
| Windows | `Scrift_…_x64-setup.exe`, an installer | `target\release\bundle\nsis\` |
| Mac | `Scrift.app` (drag it to Applications) and a `.dmg` | `target/release/bundle/macos/` and `dmg/` |
| Linux | an AppImage and a `.deb` | `target/release/bundle/appimage/` and `deb/` |

At the end the build may say it couldn't sign the update file: that key
belongs to the official releases, and your installer is made anyway. A
copy you built yourself doesn't update itself; build it again from the
newest code (`git pull`, then step 2 from `npm ci`) to update. More on
the code and how to run it while working on it is in
[DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Limitations

- The Mac and Linux versions are new and have had less testing than the
  Windows one.
- Track changes covers text. Whole figures, tables and equations, and
  splitting or joining paragraphs, are changed directly.
- Equations are written in Typst's math notation, with a live preview.
- The Word copy is one-way: changes made in Word come back by opening the
  Word file in Scrift, and equations and drawings become pictures in Word.
- Spell checking and hyphenation in English and Danish; the interface is in
  English.
- Drawings have boxes, ellipses, diamonds, text and straight or bent
  arrows; there are no curved lines or freehand drawing.
- Front page templates are fixed layouts with fields; there is no free
  placement of elements on the page.
- CVs are in English and exported as PDF only (no Word copy). The details
  of an entry take **bold**, *italic* and bullets written as `**`, `*`
  and `- `.

## Made with Claude

Scrift was made with [Claude](https://claude.ai) (Anthropic).

## Contributing and building

Bug reports and ideas are welcome as
[issues](https://github.com/WillyBoj/Scrift/issues). Building and the
project layout are described in [DEVELOPMENT.md](docs/DEVELOPMENT.md); see
also [CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems
privately, as described in [SECURITY.md](SECURITY.md).

## Licence and credits

Scrift is free software under the [GNU General Public License v3.0](LICENSE).

It is built on [Typst](https://typst.app) (typesetting),
[Tauri](https://tauri.app) (the app), [TipTap](https://tiptap.dev) and
ProseMirror (the editor), [Yjs](https://yjs.dev) (merging shared edits) and
[Hayagriva](https://github.com/typst/hayagriva) with CSL styles (citations).
The bundled Source Serif 4 and Source Sans 3 fonts are by Adobe, under the
[SIL Open Font License](core/fonts/LICENSE.md); New Computer Modern and
Libertinus come with Typst under the same licence.
