# What Scrift can do

A tour with pictures. For how to do each thing, see the
[user guide](GUIDE.md).

| Write | Show | Cite and check | Share and keep |
| --- | --- | --- | --- |
| [The editor and the live pages](#the-editor-and-the-live-pages) | [Figures](#figures-that-stay-up-to-date) | [References](#references) | [Working with Word](#working-with-word) |
| [Designs](#one-document-four-designs) | [Figure panels](#figure-panels) | [Spelling and grammar](#spelling-and-grammar) | [Comments and tracked changes](#comments-and-tracked-changes) |
| [Templates](#templates) | [Drawings](#drawings-and-flowcharts) | [Automatic numbers](#numbers-that-look-after-themselves) | [Editing together](#editing-together) |
| [Front pages](#front-pages) | [Tables](#tables) | | [Version history](#version-history-and-backups) |
| [CVs](#cvs) | [Equations](#equations) | [Word count](#word-and-character-count) | [Export](#export) |
| | [R in the report](#r-in-the-report) | | |

## Writing

### The editor and the live pages

Write on the left with the ribbon and shortcuts you know from Word. The
finished pages on the right are typeset again a moment after you stop typing.
Click anywhere on a finished page to jump to that place in the text.

![The editor and the typeset pages side by side](images/editor.png)

The app comes in light and dark, in the colour you like. The page stays white,
like paper.

![Scrift in dark mode](images/dark.png)

### One document, four designs

Paper, Journal, Thesis and Report each set the fonts, headings, margins and
columns of the whole document. Below is the same text in all four. Try one,
and undo it if you don't like it. Every style can be adjusted afterwards.

![The same document as Paper, Journal, Thesis and Report](images/designs.png)

### Templates

Start a paper, thesis or report with the usual sections in place and a short
note on what goes where. The example paper is there to play with.

![The start screen with its templates](images/start.png)

### Front pages

Fill in the title, authors, supervisors and date, add your own logo, and watch
the page take shape. There are 14 templates, from a plain thesis page to a
full-colour poster, and headings for journal articles and assignments. Colours
can be changed, long titles shrink to fit, and you can save your own.

![The front page window with its templates](images/front-page.png)

### CVs

Fill in a form instead of fighting with a layout. There are six designs to
start from, and you can move sections, change columns and pick colours freely.
One CV can hold several versions, such as a full one and a one-page one, while
you write the text only once.

![The CV form and the finished CV](images/cv-editor.png)

![The six CV designs: Contrast, Monogram, Poster, Ribbon, Margin and Bold](images/cv-designs.png)

## Figures, tables and equations

### Figures that stay up to date

PDF and SVG figures from R, Stata or Python go in as vector graphics, so they
are sharp at any zoom. The image library remembers where each figure came
from. When your analysis writes a new version, it says **Update available**,
and one click updates the document. You can crop a figure without changing the
file, and save it as PDF, SVG, PNG or TIFF when a journal asks for separate
files.

![The image library, with a figure that has a new version](images/library.png)

### R in the report

Write an R script in the text and run it. Its plots and tables appear below
the code as real figures and tables, and keep their captions and numbers when
you run it again. Scrift uses the R and the packages on your computer, marks
results that are out of date, and leaves the code out of the PDF unless you
want it there. Opening a document never runs code.

![An R script in the text with its plot below, and the typeset page](images/r.png)

### Figure panels

Put several figures together as A, B and C in one numbered figure, with no
image editor. You can refer to a single panel, such as "Figure 2B".

![Two figures put together as panels A and B](images/panels.png)

### Drawings and flowcharts

Draw a participant flow or a simple diagram inside the document. STROBE and
CONSORT flows are ready to fill in, and the arrows stay attached when you move
a box. The drawing is typeset in the document's own font.

![The drawing editor with a participant flow](images/drawing.png)

### Tables

Merge cells, shade rows, or paste a table from Excel. The table designer has
ready-made looks, including the three-line tables journals like, and shows the
table exactly as it will be printed. Scrift works out the column widths, so
wide tables fit the page.

![The table designer](images/table-design.png)

### Equations

Build an equation with buttons for fractions, sums, matrices and symbols, or
paste it as LaTeX. The equation as it will be printed is shown as you write.
Equations are numbered and can be referred to in the text.

![An equation with its live preview](images/equation.png)

### Numbers that look after themselves

Headings, figures, tables, equations and text boxes are numbered as you write.
Move a figure, and every "see Figure 2" in the text follows. The table of
contents and the lists of figures and tables build themselves.

Mark where the supplement starts, and what follows is numbered S1, S2 and so
on. Appendices become Appendix A and B, with Figure A1 and Table B1.

### Abbreviations

Scrift builds the list of abbreviations from what the text explains, as in
"hazard ratio (HR)", and points out an abbreviation that is used before it is
explained.

## References

Link a Zotero library (exported with Better BibTeX), and changes in Zotero
come in by themselves. You can also add a source by its DOI, PubMed ID or
ISBN, from a `.bib` or `.ris` file, or by hand. Citation styles include
Vancouver, APA, Harvard, Nature and IEEE, and any journal's `.csl` file works.
Your library can be exported again for Zotero, EndNote, Mendeley, LaTeX or
Word.

![The reference library](images/references.png)

## Spelling and grammar

Grammar mistakes get a blue double line, and style suggestions a dotted one.
Right-click to see what is wrong and fix it. The checker is Scrift's own, for
English and Danish. It runs on your computer and works offline, so your text is
never sent anywhere.

It also catches words that are spelled right but mixed up, such as *affect* and
*effect* or *form* and *from*, by looking at the words around them.

Choose British or American English for each document. Medical and statistical
words are built in. Scrift also compares the whole document, and points out
*follow-up* in one place and *followup* in another, or p-values written in
different ways. **Go through issues** (F7) takes you through everything it found,
one by one, and what you ignore stays ignored.

A section can be in the other language, such as a Danish summary in an English
thesis. It gets its own spell check and hyphenation, and its figures are called
"Figur".

![A grammar mistake explained in English and in Danish](images/grammar.png)

## Working with others

### Working with Word

- **Open a Word file** and get its headings, tables, pictures, footnotes and
  equations. Citations made with Zotero, Mendeley, EndNote or Word itself
  become real citations in Scrift.
- **Open a LaTeX document**, a single file or a whole Overleaf project, with its
  equations, tables, references and most of the template's look.
- **Save a Word copy** that your co-authors can edit, with Word's own heading
  styles, captions and table of contents.
- **Comments and tracked changes go both ways.** Changes your supervisor makes
  in Word come in as suggestions you can accept or reject.

### Comments and tracked changes

Each person's changes have their own colour. The finished page always shows how
the text reads with the changes accepted.

![Comments and tracked changes in a document](images/review.png)

### Editing together

Put the document in a OneDrive folder you share, and press **Edit together**.
Everyone who opens it edits the same text, and you can see where the others are
working. Edits made offline are merged later. If two people change the same
paragraph, you can see both versions and choose. No account with Scrift and no
extra server is needed.

![Two people editing the same document](images/together.png)

## Keeping and exporting

### Version history and backups

Scrift keeps earlier versions while you work. See what has changed since then,
and go back if you need to. Give the important ones a name, such as "Sent to
supervisor". The history stays on your computer, so old drafts never go along
when you send the file. Scrift can also make backup copies as Scrift, PDF or
Word files in a folder you choose.

![The version history, showing what was added and removed](images/history.png)

### Export

- **PDF**, in one step with Ctrl+Shift+E.
- **PDF/A** for archiving, which some universities require for theses.
- **Word**, for co-authors.

![Two pages of the exported PDF](images/pdf.png)

### Word and character count

Choose which sections count towards your word or character limit. Each section
has a tick box and its own number of words, and so do the front page, captions
and tables. Leave out the appendix, and the words, characters (with and without
spaces) and paragraphs are counted again at once. The choice is saved in the
document.

![The word count, with a tick box for each section](images/word-count.png)

### Help and guides inside the app

Press F1 and search for what you want to do, such as "import" or "page numbers".
The whole user guide is built in, with pictures and a list of the
[file formats](GUIDE.md#file-formats) you can open, import and save. It works
without the internet.

### Ready to hand in

- **Line numbers** for manuscripts under review.
- **Inspect before sharing** removes comments, tracked changes and names, so
  you can send a clean copy.
- **Signature** with a picture of your own, a line, your name and the date.

## What Scrift can't do yet

- The Mac and Linux versions have had less testing than the Windows one.
- Track changes covers text. Whole figures, tables and equations, and splitting
  or joining paragraphs, are changed directly.
- Equations are kept in Typst's notation. Most LaTeX can be pasted, but not
  your own LaTeX macros.
- In the Word copy, equations and drawings are pictures and citations are plain
  text. Changes made in Word come back when you open the Word file in Scrift.
- Spelling, grammar and hyphenation are for English and Danish. The app itself
  is in English.
- The grammar checker follows rules and doesn't understand whole sentences, so
  it misses some mistakes.
- Drawings have no curved lines or freehand drawing.
- Front pages are templates with fields; you can't place things freely.
- CVs are exported as PDF only, not Word.
- Editing together is made for OneDrive. Other services, such as Google Drive,
  should work the same way but haven't been tested.
