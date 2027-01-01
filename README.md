<img src="docs/images/logo.svg" alt="" width="64" align="right">

# Scrift

**Write as in Word. Get a PDF that looks like LaTeX.**

Scrift is a desktop writing app for papers, reports and theses. You write
in an editor that works like Word, and the document is typeset with
[Typst](https://typst.app), so the PDF looks like it came from LaTeX. The
typeset pages are shown next to the editor while you write.

> **Scrift 1.0 is on the [Microsoft Store](https://apps.microsoft.com/detail/9NWMQB6DQL4S)**, signed by Microsoft,
> so it installs on Windows without a security warning.
>
> **Scrift is still free here on GitHub.** The downloads here are version 0.14.0
> for now and are not signed: see [how to install](#install) and
> [what "not signed" means](#why-the-warnings).

**[Download](https://github.com/WillyBoj/Scrift/releases/latest)** for Windows 10 and 11, macOS 11 or newer, and Linux · [How to install](#install) · [All features](docs/FEATURES.md) · [User guide](docs/GUIDE.md) · [GPL-3.0](LICENSE)

![The editor on the left and the typeset pages on the right](docs/images/editor.png)

## The problem

- **Word** is easy to write in, but keeping a long document consistent is
  hard. Heading numbering and styles rarely behave as I want, PDF
  figures can't be inserted as vector graphics, and a good quality PDF usually needs Acrobat.
- **LaTeX** gives a very good result, but you write code, wait to see the
  output, and co-authors who use Word can't easily take part.

Scrift tries to combine the two: editing as in Word, and layout and output
as in LaTeX, without writing any code.

## Highlights

- **See the finished page while you write**, and click it to jump to that place in the text.
- **Change the whole look in one click**: paper, two-column journal, thesis or report.
- **Figures that follow your analysis.** When R, Stata or Python writes a new version, one click brings it in.
- **Run R inside the document.** The plots and tables appear under your code, numbered and captioned.
- **Journal-ready tables**, fitted to the page by themselves.
- **STROBE and CONSORT flowcharts** drawn inside the document.
- **Equations built with buttons, or pasted as LaTeX.**
- **Supplements and appendices** with their own numbers: Table S1, Figure A1.
- **A list of abbreviations that builds itself**, with a warning when one isn't explained.
- **Citations from Zotero, a DOI, a PubMed ID or an ISBN**, in any journal's style.
- **Word citations stay citations.** Open a `.docx` made with Zotero, Mendeley or EndNote and keep working.
- **Grammar checking in English and Danish** that works offline and never sends your text anywhere.
- **Write together through OneDrive**, with no new account and no server.
- **Choose what counts in the word count.** Tick the sections that count towards your word or character limit.
- **Go back to any earlier version**, and see what changed since.
- **Free and open source.** Your documents are ordinary files that you keep.

## What it does

[Writing](#writing) · [Figures, tables and equations](#figures-tables-and-equations) · [References](#references) · [Working with others](#working-with-others) · [Finishing and exporting](#finishing-and-exporting) · [CVs](#cvs)

### Writing

**Writing.** A Word-style editor with a ribbon, styles (Title, Heading 1–4,
Body text, Quote), fonts, lists, footnotes, comments, track changes, find
and replace, spelling and grammar checking, and a navigation pane. Click the typeset page to jump to that place
in the text. Documents are single `.scrift` files that save
automatically, with a version history to go back in and optional backup copies as Scrift, PDF or Word. The app has light and dark modes and a choice of colours.

**Layout.** A design (Paper, Journal, Thesis or Report) sets fonts, headings,
margins and columns for the whole document, and each style can be adjusted.
Headings, figures, tables and equations are numbered and cross-referenced
automatically, and the table of contents builds itself. After a "supplement
starts here" mark the numbers are S1, S2 and so on, and appendices are A, B.

![One document in the four designs: Paper, Journal, Thesis and Report](docs/images/designs.png)

**Grammar.** Right-click an underlined word to see what is wrong and fix it.
The checker is Scrift's own. It finds wrong verb forms, mix-ups such as
*could of*, missing commas and wordy phrases, in English and in Danish. It also
points out what is written in two ways in the same document, such as *follow-up*
and *followup*, or British and American spelling.
A section in the other language, such as a Danish summary, is checked in that one.

**Abbreviations.** The list of abbreviations is built from what the text
explains, and one that is used before it is explained is underlined.

![A grammar mistake explained in English and in Danish](docs/images/grammar.png)

**Templates.** Start a paper, thesis or report with the usual sections in
place and a note on what goes where, or open the example paper to look around.

**Front pages.** Insert → Front page puts a title page at the start, from
one of 14 templates: plain ones for a thesis or report, eight with a design
of their own (a frame, waves, tiles, your photo across the top and more), and
two title blocks that sit above the text. You fill in the title, authors,
supervisors, institution and date, add your own logo, change the colours, and
see the page as you type. Your own versions can be kept as templates for later.

<img src="docs/images/start.png" alt="The start screen with its templates" width="49%"> <img src="docs/images/front-page.png" alt="The front page dialog" width="49%">

### Figures, tables and equations

**Figures.** Figures can be PDF, SVG or images. PDF figures from R, Stata
or Python stay vector graphics in the output. An image library keeps track
of where each figure came from, so a new version can be brought in when
the analysis changes, and can crop a picture without changing the file.

![The image library, showing that a figure has a new version](docs/images/library.png)

**R in the report.** Insert → R code puts an R script in the text. Run it,
and its plots and tables appear below it as real figures and tables, with
captions, numbers and cross-references that stay when you run it again.
Scrift uses the R and the packages already on your computer, marks results
that are out of date, and never runs code just because you opened a
document.

![An R script in the text with its plot below, and the typeset page](docs/images/r.png)

**Figure panels.** Put several figures together as A, B and C in one numbered
figure, without an image editor, and refer to a single panel ("Figure 2B").
Any figure can also be saved on its own as PDF, SVG, PNG or TIFF, up to
1200 dpi, when a journal asks for separate files.

**Equations.** Build an equation with buttons for fractions, sums, matrices and
symbols, or paste it as LaTeX, and see it typeset at once. Equations are numbered and can be referred to in the text.

<img src="docs/images/panels.png" alt="Two figures put together as panels A and B" width="49%"> <img src="docs/images/equation.png" alt="An equation with its live preview" width="49%">

**Tables.** Merged cells, three-line academic tables, shading and lines
under rows. Table → Design shows the table as it will be typeset and sets
lines, fonts, alignment, column widths and notes. Column widths are fitted
to the text, so wide tables fit the page.

**Drawings.** Insert → Drawing makes flowcharts such as a STROBE or
CONSORT participant flow, with ready-made starting points. Arrows stay
attached to the boxes when they are moved. The drawing is typeset as a
vector figure in the document's font, with a caption and number like any
other figure, and can be opened and changed again later.

<img src="docs/images/table-design.png" alt="The table designer" width="49%"> <img src="docs/images/drawing.png" alt="The drawing editor" width="49%">

### References

A Zotero library (exported with Better BibTeX) can be
linked and stays up to date, and references can also be added by DOI,
PubMed ID, ISBN (books), from `.bib` or `.ris` files, or by hand. Citation styles include
Vancouver, APA, Harvard, Nature and IEEE, or any journal's `.csl` file.
Citations in a Word document made with Zotero, Mendeley, EndNote or Word's
own citation tool come across as real citations when it is opened, and the
library can be exported as `.bib`, `.ris` or a Word source list.

<img src="docs/images/references.png" alt="The reference library" width="640">

### Working with others

**Editing together.** A document in a shared OneDrive folder can be edited
by several people. One person turns on Edit together, and anyone who opens
the file after that joins. Edits are merged a few seconds after they sync,
including edits made offline. Other sync services such as Google Drive
should work the same way but haven't been tested.

![Two people editing the same document](docs/images/together.png)

**Comments and track changes.** Each person's changes have their own colour,
and can be accepted or rejected one by one or all at once. The preview always
shows how the text reads with the changes accepted.

![Comments and tracked changes in a document](docs/images/review.png)

### Finishing and exporting

**Export.** Export saves the PDF to Downloads, or where you choose. It can also make a
PDF/A for archiving, which some universities require for theses, and an
editable Word copy. Word files can be opened too; they are converted into
a new document. Comments and tracked changes go both ways, so a
supervisor's changes made in Word come in as suggestions to accept or
reject.

![Two pages of the exported PDF](docs/images/pdf.png)

**Version history.** Scrift keeps earlier versions while you work. See what was
added and removed since then, restore one, or give the important ones a name,
such as "Sent to supervisor". The history stays on your computer, so old
drafts are never sent along with the file.

![The version history, showing what was added and removed](docs/images/history.png)

**Word and character count.** Choose which sections count towards your limit.
Untick a section, the front page, captions or tables, and the number of words
and characters, with and without spaces, changes at once. The choice is saved
in the document, and the word count is always shown at the bottom of the window.

<img src="docs/images/word-count.png" alt="The word count, with a tick box for each section" width="640">

**Help and guides.** Press F1 and search for how something works. The
[user guide](docs/GUIDE.md) is built in, with a list of the
[file formats](docs/GUIDE.md#file-formats) you can open, import and save.

**Ready to hand in.** Line numbers for manuscripts under review, and *Inspect
before sharing*, which removes comments, tracked changes and names before you
send the file.

### CVs

File → New CV makes a CV from a form: header with photo and
contact details, then sections of entries, text, skills (with years of
experience if you like), languages, short lists and publications from the
reference library. Six designs to start from (Contrast, Monogram, Poster, Ribbon, Margin, Bold),
and every part of the layout can be changed: one column, a sidebar on
either side or two columns, which section goes where, colours, fonts,
headings, photo or none. One CV can hold several versions, such as a full
one and a one-page one, each with its own layout and its own choice of
what is shown, while the text is written once. CVs are exported as PDF.

![The six CV designs](docs/images/cv-designs.png)

### Try it

There is an example document with invented data in
[docs/example](docs/example/Example%20paper.scrift).

To get going, follow [Your first document](docs/GUIDE.md#your-first-document) in
the user guide.

## Install
### Status
Version 1.0, signed by Microsoft, is available on the [Microsoft Store](https://apps.microsoft.com/detail/9NWMQB6DQL4S). It installs without the warning described below.

The exe installer here on GitHub is currently [not signed](#why-the-warnings) and therefore you'll most likely get a "windows protected your pc from letting a unknown app start" first time you run the installer. 
You should of course never trust anything that hasn't been verified or that you are not confident is safe to run.

If you trust the application you can for now, when the windows notifications pops up, press "more info" and then you get the possibility to press "run anyway" which will initialise the installation. 

For mac applications, it runs on both Apple Silicon and Intel Macs (macOS 11 or newer). Tbh I have no idea if it works, I don't have a Mac...
Upon launching the install for the first time macOS will probably say it can't check the app and won't open it: click Done, then go to System Settings → Privacy & Security, scroll down to the message about Scrift and click Open Anyway. After that it opens normally.

### Why the warnings?

The downloads here on GitHub are not signed with a Microsoft or Apple
developer certificate. A signature tells your computer who made an app, and
that nobody has changed it since. Without one:

- Windows and macOS can't check who made the file, so they warn you the first
  time you open it.
- The warning doesn't mean that something harmful was found. It doesn't mean
  that the file is safe either, so the choice to trust it is yours.
- Only download Scrift from the
  [releases page](https://github.com/WillyBoj/Scrift/releases) here or from the
  Microsoft Store, not from other sites.

On Windows, the [Microsoft Store version](https://apps.microsoft.com/detail/9NWMQB6DQL4S)
is signed by Microsoft, so you don't get the warning. There is no signed
version for Mac.

Scrift is a hobby project, and a certificate of my own costs money every year
and takes time and paperwork that I don't want to spend on a free spare-time
project. The source code is all here, so you can see what it does, or build it
yourself.

Scrift is provided as it is, without any warranty. You use it on your own
responsibility, so keep backups of work that matters.

### Windows

**From the Microsoft Store:** get [Scrift on the Microsoft Store](https://apps.microsoft.com/detail/9NWMQB6DQL4S).
It is signed by Microsoft, and the Store keeps it up to date.

**From GitHub, for free:**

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

## Limitations

- The Mac and Linux versions are new and have had less testing than the
  Windows one.
- Track changes covers text. Whole figures, tables and equations, and
  splitting or joining paragraphs, are changed directly.
- Equations are kept in Typst's math notation. Most LaTeX can be pasted, but
  not your own LaTeX macros.
- The Word copy is one-way: changes made in Word come back by opening the
  Word file in Scrift, and equations and drawings become pictures in Word.
- Spell checking and hyphenation in English and Danish; the interface is in
  English. Grammar checking is built in for English and Danish and works
  offline; it follows rules and does not understand whole sentences.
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
[issues](https://github.com/WillyBoj/Scrift/issues). Please report security problems
privately, as described in [SECURITY.md](SECURITY.md).

## Licence and credits

Scrift is free software under the [GNU General Public License v3.0](LICENSE).

It is built on [Typst](https://typst.app) (typesetting),
[Tauri](https://tauri.app) (the app), [TipTap](https://tiptap.dev) and
ProseMirror (the editor), [Yjs](https://yjs.dev) (merging shared edits),
[MathLive](https://mathlive.io) (the visual equation field) and
[Hayagriva](https://github.com/typst/hayagriva) with CSL styles (citations).
The bundled Source Serif 4 and Source Sans 3 fonts are by Adobe, under the
[SIL Open Font License](core/fonts/LICENSE.md); New Computer Modern and
Libertinus come with Typst, under free font licences. The licences of every
package, font and citation style in Scrift are in the app, under **File →
About & updates → Third-party licences**.

Scrift collects nothing about you: see the [privacy policy](docs/PRIVACY.md).
