<img src="docs/images/logo.svg" alt="" width="64" align="right">

# Scrift

**Write as in Word. Get a PDF that looks like LaTeX.**

Scrift is a free desktop app for papers, reports and theses. You write in a
normal editor, and the finished pages are typeset beside it as you type.
There is no code to learn, no account, and your files stay on your own computer.

**[Download](https://github.com/WillyBoj/Scrift/releases/latest)** (Windows, Mac and Linux) ·
**[All features, with pictures](docs/FEATURES.md)** ·
**[User guide](docs/GUIDE.md)**

![The editor on the left and the finished, typeset pages on the right](docs/images/editor.png)

## The problem

- **Word** is easy to write in, but keeping a long document consistent is
  hard. Heading numbers and styles rarely behave as I want, and PDF figures
  can't be inserted as vector graphics.
- **LaTeX** gives a very good result, but you write code, wait to see the
  output, and co-authors who use Word can't easily take part.

Scrift combines the two.

## Why you might like it

**Change the whole look in one click.** The same document as a paper, a
two-column journal article, a thesis or a report. Headings, figures, tables
and equations are numbered and cross-referenced by themselves.

![One document in the four designs: Paper, Journal, Thesis and Report](docs/images/designs.png)

**Figures that keep up with your analysis.** PDF figures from R, Stata or
Python stay sharp at any zoom. When your script writes a new version, Scrift
shows *Update available*, and one click brings it in.

**Tables ready for a journal.** Pick a look, see the table exactly as it will
be printed, and let Scrift fit the columns to the page.

![The table designer, with ready-made looks and the table as it will be printed](docs/images/table-design.png)

**Citations without the trouble.** Link your Zotero library, or add a source
from its DOI, PubMed ID or ISBN. Switch between Vancouver, APA, Nature or any
journal's own style, and every citation follows.

**Works with people who use Word.** Open a `.docx` and its Zotero, Mendeley
or EndNote citations become real citations in Scrift. Send a Word copy back.
Comments and tracked changes go both ways.

**Write together without a new service.** Put the document in a shared
OneDrive folder and edit it at the same time, also offline.

![Two people editing the same document](docs/images/together.png)

**Grammar checking that stays on your computer.** Built in for English and
Danish. Your text is never sent anywhere to be checked.

There is much more: [flowcharts](docs/FEATURES.md#drawings-and-flowcharts),
[figure panels](docs/FEATURES.md#figure-panels),
[front pages](docs/FEATURES.md#front-pages),
[version history](docs/FEATURES.md#version-history-and-backups),
[PDF/A](docs/FEATURES.md#export) and even a
[CV editor](docs/FEATURES.md#cvs).
**[See all the features](docs/FEATURES.md)**

## Get started

1. **[Download the latest version](https://github.com/WillyBoj/Scrift/releases/latest)**:
   `.exe` for Windows 10 and 11, `.dmg` for macOS 11 or newer, `.AppImage` or
   `.deb` for Linux.
2. **Expect a warning the first time.** Scrift is a hobby project and isn't
   signed with a paid certificate, so Windows and macOS ask if you trust it.
   [How to install it, and why the warning appears](docs/INSTALL.md).
3. **Open the Example paper** from the start screen to look around, or follow
   [Your first document](docs/GUIDE.md#your-first-document) in the user guide.

Scrift is new, above all on Mac and Linux, so keep backups of work that
matters. [What it can't do yet](docs/FEATURES.md#what-scrift-cant-do-yet).

## Contributing

Bug reports and ideas are welcome as
[issues](https://github.com/WillyBoj/Scrift/issues). To build Scrift yourself,
see [DEVELOPMENT.md](docs/DEVELOPMENT.md) and
[CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems as
described in [SECURITY.md](SECURITY.md).

## Licence and credits

Scrift is free software under the [GNU General Public License v3.0](LICENSE).
It was made with [Claude](https://claude.ai) (Anthropic).

It is built on [Typst](https://typst.app) (typesetting),
[Tauri](https://tauri.app) (the app), [TipTap](https://tiptap.dev) and
ProseMirror (the editor), [Yjs](https://yjs.dev) (merging shared edits) and
[Hayagriva](https://github.com/typst/hayagriva) with CSL styles (citations).
The bundled Source Serif 4 and Source Sans 3 fonts are by Adobe, under the
[SIL Open Font License](core/fonts/LICENSE.md); New Computer Modern and
Libertinus come with Typst under the same licence.
