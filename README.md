# Scrift

**Write like in Word. Publish like in LaTeX.**

Scrift is a free desktop app for papers, reports and theses. You write in a
familiar Word-style editor, and beside it you see your pages typeset as a
professional PDF, updated as you type. No code, no markup, no fighting
with formatting.

![Scrift: the editor on the left, the typeset pages on the right](docs/images/editor.png)

Windows 10 and 11 · [Download](https://github.com/WillyBoj/Scrift/releases/latest) · [User guide](docs/GUIDE.md) · Free and open source ([GPL-3.0](LICENSE))

## Why Scrift?

Word is easy to write in, but getting a document to look right is hard work:
headings that number themselves wrongly, figures that turn blurry, tables
that jump around, and a PDF that never quite looks professional. LaTeX
gives beautiful results, but you write code and wait to see what you made.

Scrift sits in between. You get **Word's way of writing** and **LaTeX's
quality**, because every page is typeset by [Typst](https://typst.app), a
modern typesetting engine with LaTeX-quality output.

| | Word | LaTeX | **Scrift** |
| --- | --- | --- | --- |
| Write without code | ✓ | ✗ | **✓** |
| Typeset, print-quality PDF | ✗ | ✓ | **✓** |
| See the result while you write | ✓ | ✗ | **✓** |
| PDF figures stay sharp (vector) | ✗ | ✓ | **✓** |
| Consistent formatting without effort | ✗ | ✓ | **✓** |
| Works offline, your files on your PC | ✓ | ✓ | **✓** |
| Swap Word files with co-authors | ✓ | ✗ | **✓** |

## What makes it different

### Professional PDF in one click

Press **Export PDF** and the finished PDF is in your Downloads folder, no
Acrobat needed. Spacing, hyphenation, numbering and references are done
the way a typesetter would do them. **Export as** also makes a
**PDF/A for archiving**, which many universities require for theses, and an
editable **Word copy** for co-authors and journals.

![Two pages of the exported PDF](docs/images/pdf.png)

<img src="docs/images/export.png" alt="Export as: PDF, PDF/A for archiving, or Word document" width="340">

### Figures stay sharp, and update themselves

Insert your figures as **PDF** straight from R, Stata or Python. They stay
vector graphics, so they are sharp at any zoom and in print. Word can't do
this; it turns them into pictures. The **image library** remembers where each
figure came from, so when your analysis writes a new version, one click
brings it in.

<img src="docs/images/library.png" alt="The image library beside the document" width="640">

### Change the whole layout in one click, and keep it tidy

Pick a design (Paper, Journal, Thesis or Report) and the whole document
follows: fonts, headings, margins, columns. Headings number themselves
correctly and stay consistent, and figures, tables and equations are
numbered and cross-referenced automatically. Fine-tune any style, and
everything that uses it changes with it, as in LaTeX, but with buttons.

![The same document in the Journal design, in two columns](docs/images/designs.png)

### Tables that look like they belong in a journal

Three-line academic tables, merged cells and numbers aligned in columns.
**Table → Design** shows your table exactly as it will be printed and gives
you control of every line, font, column width and note. Wide tables are
fitted to the page by themselves, without breaking words.

![The table designer](docs/images/table-design.png)

### References from Zotero, DOI and PubMed

Link your **Zotero** library and its changes come in by themselves, or add
references by **DOI** or **PubMed ID**, from a `.bib` or `.ris` file, or by
hand. Insert citations, and switch between Vancouver, APA, Harvard, Nature,
IEEE and more, or any journal's own style, at the press of a button.

![The reference library](docs/images/references.png)

### Write together

Put the document in a shared **OneDrive** folder and press
**Edit together** once. Everyone who opens it then edits the same document,
and edits are merged a few seconds after they sync, even edits made offline.
You see who is there and where they are working. *Other sync services, such
as Google Drive or Dropbox, should work the same way but are not tested yet.*

![Two people editing the same document](docs/images/together.png)

### And everything else you expect

Styles and fonts, lists, footnotes, equations with a live preview,
comments with replies, find and replace, a table of contents, word counts
that leave out what your university says, spell checking in English and
Danish, dark mode, and automatic saving that never loses your work.
Word files open too: Scrift converts them into a new document.

**Try it:** download [Example paper.scrift](docs/example/Example%20paper.scrift)
(an invented study) and open it in Scrift.

## Install

1. Download **Scrift_…_x64-setup.exe** from the
   [latest release](https://github.com/WillyBoj/Scrift/releases/latest).
2. Run it. It installs for your user only, without administrator rights.
   The installer isn't signed yet, so Windows may say "Windows protected
   your PC": click **More info → Run anyway**.
3. Start Scrift from the Start menu, or double-click a `.scrift` file.

Scrift tells you when there is a new version and installs it for you.
Documents from before the app was renamed (`.typedown`) open as well.

## Not there yet

- **Windows only for now.** A Mac version is planned.
- **No track changes yet** (comments work). Track changes is planned.
- **Equations are typed** in Typst's simple math notation, with a live
  preview and symbol buttons, not built with buttons as in Word.
- **Word copies are one-way:** edits made in Word come back by opening the
  Word file in Scrift, and equations become pictures in the Word copy.
- **English and Danish** for spell checking and hyphenation; the interface
  is in English.
- **Planned:** a front page designer with university templates, a drawing
  canvas for flowcharts, and colour themes.

## Made with Claude

Scrift was written by **Claude**, Anthropic's AI model, working in Claude
Code: the editor, the typesetting, the Word import and export, editing
together, and this README. The ideas, decisions and testing came from its
maintainer, who wanted a better way to write a thesis than Word or LaTeX.
Thank you, Claude.

## Contributing and building

Ideas and bug reports are welcome as
[issues](https://github.com/WillyBoj/Scrift/issues). To build Scrift
yourself or to help develop it, see [DEVELOPMENT.md](docs/DEVELOPMENT.md)
and [CONTRIBUTING.md](CONTRIBUTING.md). Please report security problems
privately, as [SECURITY.md](SECURITY.md) describes.

## Licence and credits

Scrift is free software under the [GNU General Public License v3.0](LICENSE):
you may use, change and share it, and changed versions you share must stay
under the same licence with their source code.

It is built on [Typst](https://typst.app) (typesetting),
[Tauri](https://tauri.app) (the app), [TipTap](https://tiptap.dev) and
ProseMirror (the editor), [Yjs](https://yjs.dev) (merging shared edits) and
[Hayagriva](https://github.com/typst/hayagriva) with CSL styles (citations).
The bundled Source Serif 4 and Source Sans 3 fonts are by Adobe, under the
[SIL Open Font License](core/fonts/LICENSE.md); New Computer Modern and
Libertinus come with Typst under the same licence.
