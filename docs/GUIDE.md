# Scrift user guide

New to Scrift? Follow [Your first document](#your-first-document); it takes
about ten minutes. After that, use this page to look things up.

To install Scrift, see [Install](../README.md#install). For a tour with
pictures, see [What Scrift can do](FEATURES.md). On a Mac, use ⌘ where this
guide says Ctrl.

| Start | Write | Add | Finish |
| --- | --- | --- | --- |
| [Your first document](#your-first-document) | [Text and styles](#text-and-styles) | [Figures](#figures) | [Spelling and grammar](#spelling-and-grammar) |
| [The window](#the-window) | [Lists and paragraphs](#lists-and-paragraphs) | [Tables](#tables) | [Comments and tracked changes](#comments-and-tracked-changes) |
| [Files and saving](#files-and-saving) | [Layout and design](#layout-and-design) | [Equations](#equations) | [Editing together](#editing-together) |
| [File formats](#file-formats) | [Front pages](#front-pages) | [Drawings](#drawings) | [Export and Word files](#export-and-word-files) |
| [Version history](#version-history) | [CVs](#cvs) | [References](#references-and-citations) | [Keyboard shortcuts](#keyboard-shortcuts) |
| [Problems and answers](#problems-and-answers) | | [R in the report](#r-in-the-report) | |

## Your first document

### 1. Create it

Start Scrift and choose **New document**, or one of the templates: *Paper*,
*Thesis* or *Report*. The templates have the usual sections in place, with a
note in italics about what goes where. Write over the notes.

![The start screen](images/start.png)

Give the file a name and a place. From then on, Scrift saves by itself.

> Want to look around first? Open **Example paper**. You get your own copy, so
> you can't break anything.

### 2. Write

You write on the left. The finished pages appear on the right.

![The editor and the finished pages](images/editor.png)

Click in a line and pick **Heading 1** on the **Home** tab to make it a
heading. Don't type the number yourself: Scrift numbers the headings.

### 3. Add a figure and refer to it

1. Choose **Insert → Figure** and pick a PDF, SVG or image, or drag a file into
   the text.
2. Write the caption in the box under it.
3. In your text, type "see " and choose **Insert → Cross-reference**. Pick the
   figure.

The text now says "see Figure 1", and the number stays right if you add more
figures.

### 4. Add a citation

1. Choose **References → Manage references → Add by DOI / PubMed ID** and paste
   a DOI.
2. Close the window, and choose **References → Insert citation** where you want
   the citation. Search by author, year or title and press Enter.

The reference list appears at the end of the document by itself. Choose the
citation style, such as Vancouver or APA, under **References → Style**.

### 5. Choose how it looks

On the **Layout** tab, click **Paper**, **Journal**, **Thesis** or **Report**.
The whole document changes. If you don't like it, click **Undo** at the bottom
of the window.

### 6. Get the PDF

Click **Export → PDF to Downloads**, or press Ctrl+Shift+E. Then click **Open
PDF** in the message.

That's it. The rest of this guide explains each part in more detail.

## The window

| Where | What you find |
| --- | --- |
| **File** | New, open, save, version history, document info, help and updates |
| **Home** | Styles, font, lists, paragraph, find and replace |
| **Insert** | Front page, supplement and appendices, tables, figures, drawings, links, text boxes, signature, equations |
| **Layout** | Design, paper, margins, columns, line numbers, page numbers, header and footer |
| **References** | Citations, reference library, footnotes, cross-references, table of contents, abbreviations |
| **Review** | Language (also of a part), spelling, grammar, word count, tracked changes, comments, editing together |
| **View** | What is shown: editor, preview, and the side panes |
| **Table** | Appears when the cursor is in a table |

- **Undo and Redo** are the arrows at the top left.
- **Click a finished page** to go to that place in the text.
- **Hide the preview** with the **Preview** button or Ctrl+\\. This keeps
  typing fast in very long documents. Exporting still typesets everything.
- **Navigation** (View tab) lists the headings. Click one to go there.
- **Resize** the panes by dragging the bar between them. Double-click the bar
  for the standard size.
- **Zoom** the editor with Ctrl+mouse wheel or the slider at the bottom right.
  Click the percentage to go back to 100 %.
- **Colours**: the button at the top right switches between light and dark and
  sets the colour of the app. It never changes the page or the PDF.
- **Help and guides**: press F1, or click **?** at the top right, to search this guide
  inside Scrift.
- **About & updates** (File) shows the version, looks for a newer one, and
  lists the licences of everything Scrift is built from.

In a small window, opening a side pane closes another one when there would be
too little room for the text.

## Files and saving

- A document is **one `.scrift` file**. It holds the text, images, references
  and settings. Keep it in OneDrive to use it on several computers.
- **Saving is automatic.** The top of the window shows *Unsaved changes* and
  then *Saved* a few seconds after you stop typing. Click it, or press Ctrl+S,
  to save at once.
- **Each document has its own window**, as in Word.
- **If Scrift crashes**, your work is there when you open the file again.
- **If the file was changed on another computer** while you had it open, Scrift
  never overwrites it. Your version is saved beside it as "*name* (my version
  *date*).scrift".

### Document info

**File → Info** holds the title, authors, subject, keywords and description.
They are written into the PDF and Word files, and fill in an empty front page.
You also see the number of pages and words, and who has edited the document.

**Inspect before sharing**, on the same page, makes a clean copy to send. It
can remove comments, accept or reject tracked changes, and replace names with
"Author".

## File formats

### Files you can open

Choose **File → Open**.

| File | What happens |
| --- | --- |
| **Scrift** (`.scrift`) | It opens as it is. So does `.typedown`, Scrift's earlier name. |
| **Word** (`.docx`) | It is converted to a new Scrift document next to it. See [Open a Word file](#open-a-word-file). |
| **LaTeX** (`.tex`, or a project in a `.zip`, such as from Overleaf) | It is converted in the same way. See [Open a LaTeX document or template](#open-a-latex-document-or-template). |

The Word or LaTeX file itself is never changed.

**Other documents**, such as `.doc`, `.odt`, `.rtf`, Pages and Google Docs, can't
be opened directly. Save or download them as Word (`.docx`) first, and open that.
A **PDF** can't be opened for editing, but you can insert it as a figure.

### Files you can import into a document

| What | File types | Where |
| --- | --- | --- |
| **Figures and pictures** | `.pdf`, `.svg`, `.png`, `.jpg`, `.jpeg`, `.gif`, `.webp` | **Insert → Figure**, or drag the file into the text. Also for logos, front pages and CV photos. |
| **References** | `.bib`, `.ris`, and Word's source list (`Sources.xml`) | **References → Manage references → Add from file** |
| **Zotero library**, kept up to date | `.bib` | **References → Link library** |
| **Journal's citation style** | `.csl` | **References → Journal style** |
| **Data for R** | `.csv`, `.tsv`, `.txt`, `.xlsx`, `.xls`, `.rds`, `.rda`, `.rdata`, `.dta` (Stata), `.sas7bdat` (SAS), `.sav` (SPSS), `.parquet` | **Data** in an R block. Excel, Stata, SAS, SPSS and Parquet files need an R package. |
| **Picture of a signature** | `.png`, `.jpg`, `.jpeg`, `.svg` | **Insert → Signature** |

- **Tables from Excel**: copy the cells in Excel and paste them into the text.
- **Pictures of other types**, such as TIFF, EPS, EMF and HEIC, can't be used.
  Save them as PDF or PNG first.
- **PubMed's own file** (`.nbib`) can't be read. Add the article with its PubMed ID
  instead.

### Files you can save

| What | File types | Where |
| --- | --- | --- |
| **The document** | PDF, PDF/A, Word (`.docx`) | **Export**. A CV is PDF or PDF/A only. |
| **One figure** | PDF, SVG, PNG, TIFF | Right-click it → **Save figure as** |
| **One table** | Word, PDF | Right-click it → **Save table as** |
| **The references** | `.bib`, `.ris`, `.xml` for Word | **References → Manage references → Export…** |

## Version history

![The version history](images/history.png)

Scrift keeps earlier versions by itself: when you open the document, about
every ten minutes while you work, and when you close it.

1. Choose **File → Version history**.
2. Pick a version to see what has changed since then.
3. Choose **Restore this version** to go back, or **Save as a file** to save it
   as a separate Scrift, PDF or Word file.

Restoring is safe: the text as it was just before is kept as a version too.

To keep an important version, type a name such as "Sent to supervisor" and
click **Save a version now**. Versions with a name stay until you delete them.
Of the others, Scrift keeps all from the last day, one a day for a month, and
then one a week.

The history is kept on your computer and not in the `.scrift` file. Old drafts
are never sent along with the file, and another computer has its own history.
A document you edit together with others can't be restored over everyone's
text; save the version as a file instead.

### Backup copies

Backup copies are ordinary files in a folder you choose. They are off until you
turn on **Make backup copies** at the bottom of the version history page.

Choose the format (Scrift, PDF, Word or several), how often, and how many to
keep. The settings are for all your documents. Scrift only ever deletes copies
it made itself.

## Text and styles

**Use styles for headings and titles.** Click in a line and pick a style on the
Home tab: Title, Heading 1 to 4, Body text or Quote. Styles are what make the
numbers, the table of contents and the designs work.

- **Change how a style looks**: right-click it, or choose **Edit styles**. You
  can set the font, size, colour, alignment and spacing. A dot marks a style
  you changed. **Reset to design** takes it back.
- **Heading numbers** sets how headings are numbered, how many levels have
  numbers, and whether chapters start on a new page.
- **Format a few words** (bold, italic, underline, size or colour) with the Font
  buttons. Type in the font box to search for a font. **Clear formatting** removes
  it again.
- **Find and replace** with Ctrl+F and Ctrl+H. F3 goes to the next match.

You can use any font on your computer. New Computer Modern, Libertinus, Source
Serif 4 and Source Sans 3 come with Scrift.

### Links

Select some words and press **Ctrl+K**. A link can go to a web page, an e-mail
address, or a heading, figure, table or box in the document. Click a link to
open, edit or remove it. Links also work in the PDF and in Word, where they are
blue and underlined, unless you gave the words a colour of their own.

### Footnotes

**References → Footnote**, or Ctrl+Alt+F. Click the number to edit the note.

### Text boxes

**Insert → Text box** makes a frame for key points, a definition or a note.
**Box style** sets the frame, background and place: full width, half width with
the text beside it, or placed freely on the page. A free box lies on top of the
text. Give a box a caption, and it is numbered "Box 1" and can be referred to.

### Signature

**Insert → Signature** lets you draw your signature or pick a picture of it, and
add your name, title, place and date. *Remember my signature* keeps it for next
time. It is a picture, not a certified digital signature.

### Typst code

For something the editor has no button for, **Insert → Typst code** takes raw
[Typst](https://typst.app/docs) code. Most people never need it.

## Lists and paragraphs

- **Lists**: click the bullet or number button. **Tab** moves an item one level
  down, and **Shift+Tab** one level up.
- **Bullet shape and numbering**: the small arrow beside each button. At the
  bottom of the menu, **List settings…** sets the spacing and indents of every
  list.
- **Line spacing and space between paragraphs**: the spacing button in the
  Paragraph group.
- **Indent the first line**: press **Tab** at a paragraph, and **Shift+Tab** to
  take it out.
- **New page**: Ctrl+Enter.

## Layout and design

Pick a design on the **Layout** tab to restyle the whole document. Then change
what you like: paper size (A4, Letter or B5), margins, one to three columns, and
a title page. **Undo** in the message at the bottom takes a design back. Styles
you changed yourself stay when you switch.

- **Page numbers**: click a small picture to choose the place and the look, such
  as "Page 3 of 12", and whether the first page has one.
- **Header & footer**: text at the left, centre and right. Use {page}, {pages},
  {title}, {authors}, {section} and {date}, and Scrift fills them in.
- **Line numbers**, for manuscripts under review: every line or every fifth,
  per page or through the whole document. The front page, tables and reference
  list are left out unless you say otherwise.
- **In two or three columns**, set a figure or table to **Across all columns** to
  use the full width.
- **Another number of columns in some sections**, such as a two-column report with
  the appendices in one: click **Columns → Choose for each section…**. Every
  Heading 1 is listed, and the supplement or appendices as a whole. A section
  with another number of columns than the one before it starts on a new page.

### Table of contents

**References → Contents** inserts a table of contents. It updates itself.
**List of figures** and **List of tables** are beside it, and **Contents
design** sets how they look.

### Supplement and appendices

![The mark where the supplement starts, and Table S1 after it](images/supplement.png)

Put the cursor at the start of the heading where the supplement begins, or
after the last paragraph of the main text, and choose **Insert → Supplement**.
A mark in the text shows where it starts.

| Choose | What follows it is numbered |
| --- | --- |
| **Supplement** | Figure S1, Table S1, Equation S1, Section S1 |
| **Appendices** | Each Heading 1 is *Appendix A*, *Appendix B*. Inside it: Figure A1, Table A1, Section A.1 |

- Cross-references follow: "see Table 5" becomes "see Table S1" when you move
  the table to the supplement.
- **Title** is a heading without a number, such as "Supplementary material".
  Leave it empty for none.
- The reference list goes at the end of the main text, before the supplement.
  To have it elsewhere, place it yourself with **References → Bibliography**.
- Double-click the mark to change it. Select it and press Delete to remove it.

A document can have both: first a supplement, then appendices.

## Front pages

![Filling in a front page](images/front-page.png)

1. Choose **Insert → Front page** and pick a template on the left: a
   simple one, one with a design, or a heading above the text (journal article
   and assignment).
2. Fill in the fields. Empty fields are left out of the page.
3. Click **Insert front page**.

To change it later, double-click it or choose **Edit front page**.

- **Logo**: use *Choose picture* and choose where it goes. No university logos
  are included, because they are trademarks; get yours from your university.
- **Colours**: most designs have two. *Template's colours* brings the original
  ones back. Text on a colour turns dark or white, so it can be read.
- **Picture**: goes in the middle of the page, or across the top in *Photo*.
- **B5**: many printed PhD theses are B5. Choose it under **Layout → Paper**, and
  the front page follows.
- **Use it again**: *Save as my template* keeps the parts that stay the same,
  such as your institution and logo.
- The title of the document moves onto the front page. The front page has no
  number, and the page after it is page 1.

## Figures

**Insert a figure** with **Insert → Figure**, or drag or paste an image into the
text. Write the caption in the box. PDF and SVG figures stay sharp at any size.

**Select a figure** by clicking its grey bar. You can then move, copy or delete
it. The menus on it set the width and the place on the page. **Other size** in the
width menu takes any share of the text width, or a width in centimetres.

**Save a figure** for a journal that wants separate files: right-click it and
choose **Save figure as**. You can choose PDF, SVG, PNG or TIFF, at 300, 600 or
1200 dpi.

### Update a figure from R, Stata or Python

![The image library with an update available](images/library.png)

1. Insert the figure with **Insert → Figure**, so that Scrift knows where the
   file is.
2. Run your script again and save the figure to the same file.
3. Open **Insert → Image library**. The figure says **Update available**. Click
   it, or **Update all**.

A figure you *dragged* in doesn't know its original file. Use **Replace** in the
image library to link it.

For R you can also keep the script itself in the document: see
[R in the report](#r-in-the-report).

### The image library

It shows every image in the document and where it is used. You can also:

- **Import** images without putting them in the text yet.
- **Crop** a picture. The file itself isn't changed, so you can change the crop
  later, and it stays when the figure is updated.
- **Show original** opens the folder the figure came from. **Save a copy** saves
  the picture from the document.
- **Rename**, **Replace**, or **Delete** images you don't use.

### Figure panels

![Two figures as panels A and B](images/panels.png)

To put several figures in one, as A, B and C:

1. Add the pictures to the document or the image library first.
2. Choose **Insert → Figure panels** and click the pictures you want.
3. Drag the panels to reorder them. **Wide** makes a panel fill two places.
4. Set the columns, spacing and letters at the top, and click **Insert**.

You can refer to the whole figure or to one panel ("Figure 2B"). **Edit panels**
on the figure opens it again.

### Refer to a figure, table or heading

Choose **Insert → Cross-reference**, or press Ctrl+Shift+R, and pick what you
mean. The number follows when things move. If the text shows **??**, the thing
it pointed to was deleted.

## Tables

**Insert → Table** makes a table. The first row is the header. You can also
paste a table from Excel. Press Tab to go to the next cell.

With the cursor in the table, the **Table** tab lets you:

- add and delete **rows and columns**, and **merge** cells (drag across cells to
  select them)
- **split** any cell, or each selected cell, into columns and rows
- **align** cells, and **shade** a cell, row or column
- put a **line below** a row, to separate groups
- set the **column widths**: drag an edge, or type a share in *Col %*
- set the table's **width** (**Other size** takes a share of the text width or
  centimetres), **text size**, **spacing** and **place** on the page

The editor doesn't show the final widths. Look at the preview for that.

**Save table as** (right-click the table) saves it as Word or PDF.

### Design a table

![The table designer](images/table-design.png)

Choose **Table → Design**. The middle shows the table exactly as it will be in
the PDF. Pick a look on the left, or change the settings on the right:

| Setting | What it does |
| --- | --- |
| **Lines** | Lines around and between rows and columns, and their colour |
| **Text** | Font, size, bold header, and how numbers are aligned |
| **Too wide** | Makes a wide table smaller so that it never runs off the page |
| **Cells** | Space in the cells, and text at the top, middle or bottom |
| **Columns** | Widths: from the text, all the same, or your own (see below) |
| **Caption and page** | Caption above or below, continuing on the next page, or a sideways page |
| **Notes** | Text under the table: abbreviations, sources, "* p < 0.05" |

Your own column width can be *auto*, a width (3cm), a share of the table (20%)
or a part of the room that is left (1fr).

**Save this look** keeps your settings for other tables. The Word copy gets the
same look, but a sideways page stays upright there.

## Equations

![Writing an equation](images/equation.png)

Choose **Insert → Equation**, or press Alt+=. The equation as it will be
printed is shown under what you write. There are three ways to write it, and
you can switch between them:

- **Visual**: build the equation with the buttons for fractions, sums, roots,
  matrices and symbols, and fill in the empty boxes. Tab goes to the next one.
  You can also type: `/` makes a fraction, `^` and `_` a super- and subscript,
  and names such as `alpha`, `sum` and `sqrt` become the symbol.
- **LaTeX**: write or paste LaTeX, with or without `$` or
  `\begin{equation}` around it. A command Scrift doesn't know is kept as a
  word, and you are told which.
- **Typst**: the notation the document keeps.

In Typst:

| Type | To get |
| --- | --- |
| `x_i^2` | x with a subscript and a superscript |
| `(a)/(b)` | a fraction |
| `sum_(i=1)^n x_i` | a sum with limits |
| `hat(beta)` | β with a hat |

Typst's notation is close to LaTeX but without backslashes.
**How to write equations** in the window opens the full list. Letters next to
each other need a space: write `a b`, not `ab`.

Tick **On its own line** for a separate equation. It is numbered, and you can
refer to it. Click an equation to edit it. If one has a mistake it turns red,
and the rest of the document still works.

## Drawings

![The drawing editor](images/drawing.png)

**Insert → Drawing** makes flowcharts, such as a STROBE or CONSORT participant
flow.

1. Pick a ready-made flow on the left, or start from a blank page.
2. Double-click a box to change its text. Click outside when you are done.
3. To add a box, choose a shape at the top and click or drag on the page.
4. To connect two boxes, choose the arrow and drag from one to the other. The
   arrow stays attached when you move them.
5. Click **Save drawing**, and write a caption in the text.

**Edit drawing**, or a double-click, opens it again.

- **Side branch**, as for "Excluded (n = …)": drag from the middle of an arrow.
- **Several boxes**: Shift+click, or drag over an area. *Line up* then lines
  them up or spaces them evenly.
- **Move a little**: arrow keys, or Shift+arrow for bigger steps. **Copy**:
  Ctrl+D.
- **Tool keys**: V select, B box, R rounded box, E ellipse, D diamond, T text,
  A arrow, L line.
- **Text in a box**: select some of it for bold, italic, size or colour. Enter
  starts a new line, and Ctrl+Enter finishes.

Sizes are in points, so 10 pt text is about the size of body text. **As drawn**
keeps a drawing at that size, or smaller if it is too wide for the page. Pick
another width on the figure to make it larger or smaller, text and all. **Scale
everything** in the drawing editor changes the drawing itself.

## R in the report

**Insert → R code** puts an R block in the text. Write a script in it and
press **Run** (Ctrl+Enter); the results appear right below the code:

- **Plots** become figures and **data frames** become tables, like any
  others in the document: write a caption, refer to them, change the table
  design. All of that is kept when you run the block again.
- Printed text is shown as R prints it. Warnings and messages are shown in
  the editor only.
- Numbers appear with as many digits as R prints. Use `round()` for fewer.
- A printed data frame longer than 60 rows shows the first 60, with a note.

Scrift uses the R installed on your computer, with your own packages. If it
doesn't find R, choose its folder in **Insert → R settings**. Results are
saved in the document, so people without R see them too; they just can't
run the code.

**One R for the whole report.** What one block makes, the blocks after it
can use. Run also runs the blocks above that haven't run yet since you
opened the document. **Run all** starts R afresh and runs everything from
the top. **Stop** ends R; the blocks above then run again the next time.

**Out of date.** A block is marked when its code, a block above it or a
data file has changed since its results were made. Scrift also tells you
when you export. It follows data files in the report's folder and attached
ones, not files given with a full path such as `C:/data/file.csv`.

**Code in the report.** The PDF and the Word copy show the results only.
Turn the code on for the whole document in R settings, or for one block in
the list at its top.

**Data.** The **Data** button in a block writes the line that reads a file:

- *Choose a file* leaves the file where it is. R runs in the report's
  folder, so `read.csv("data.csv")` finds a file beside the report.
- *Attach a file* stores a copy inside the document, read with
  `attached_file("data.csv")`. Everyone who gets the document gets the
  data too, so don't attach data about persons that others may not see.
  Earlier versions (File → Version history) keep an attached file on this
  computer, also after you remove it from the document.

The same goes for what you print: a table of single persons in the results
is in the document and in the PDF.

**Packages.** If a package is missing, the error has an **Install** button.
It downloads the package from CRAN. Nothing else here uses the internet,
unless your own code does.

**Safety.** R code can do anything you can do on your computer. Opening a
document never runs any. Code you haven't written or run on this computer
is shown first, and you are asked whether to run it. A startup file
(`.Rprofile`) in the report's folder is not used.

## References and citations

### Connect Zotero

You need the free [Better BibTeX](https://retorque.re/zotero-better-bibtex/)
add-on for Zotero.

1. In Zotero, choose **File → Export Library…**, the format **Better BibTeX**,
   and tick **Keep updated**. Save the file somewhere it can stay.
2. In Scrift, choose **References → Link library** and pick that file.

New and changed references in Zotero now come into Scrift by themselves.

### Add references without Zotero

![The reference library](images/references.png)

Choose **References → Manage references**. You can add a source:

- by **DOI or PubMed ID**, or a book by **ISBN** (looked up online)
- **from a file**: `.bib`, `.ris` (EndNote, Mendeley, journal sites) or
  Word's source list (`Sources.xml`)
- **by hand**

Here you also see which sources are cited and where, edit them, merge
duplicates and remove the ones you don't use. References from Zotero are
changed in Zotero; **Detach to edit** makes a copy you can change here.

**Export…** saves the library as `.bib` (Zotero, LaTeX, Typst), `.ris`
(EndNote, Mendeley, Zotero) or `.xml` for Word. In Word, bring it in with
**References → Manage Sources → Browse**.

### Cite

1. Press **Ctrl+Shift+C**, or choose **References → Insert citation**.
2. Search by author, year or title. Enter adds the first match. Add more to put
   several sources in one citation, or add a page number.

Double-click a citation to edit it.

### Citation style and reference list

Choose a **Style**: Vancouver, AMA, Nature, IEEE, APA, Harvard, Chicago or
Elsevier Harvard. For a journal's own style, download its `.csl` file from the
[Zotero Style Repository](https://www.zotero.org/styles) and choose **Journal
style**.

The reference list goes at the end. **Bibliography** puts it where the cursor
is, and **List design** sets its title and spacing.

### Abbreviations

![The abbreviations in the text and what they stand for](images/abbreviations.png)

Write an abbreviation in full the first time, with the short form in brackets:
"hazard ratio (HR)". Scrift then knows what it stands for.

- **An abbreviation used before it is explained** gets a dotted line.
  Right-click it to have the explanation written there, to type one, or to
  ignore the abbreviation in this document. Well-known ones such as DNA and
  USA are left alone.
- **References → Abbreviations** shows all of them, how often they are used
  and what they stand for. Fill in what is missing, or untick one to leave it
  out.
- **Save and insert list**, in the same window, puts the list of
  abbreviations at the cursor. It is alphabetical and follows the text.

An explanation you type in the window counts as explained, so the line goes
away. Abbreviations in headings, tables and captions are listed, but only the
ones in ordinary text are underlined.

## Spelling and grammar

Set the **language** of the document on the **Review** tab, or by clicking it at
the bottom of the window. It controls spelling, grammar, hyphenation and words
such as "Figure" and "Figur".

For English, **English** on the same tab says which one:

- **British** or **American** marks the other side's spelling, such as *tumor*
  in a British document, and suggests the right one. British accepts both
  *randomised* and *randomized*, as many British publishers do.
- **Either** accepts both, and points it out when the document
  mixes them.

**A part in the other language**, such as a Danish summary in an English
thesis: put the cursor in it and choose **Review → Language of a part**, then
the language for the whole section or only the paragraph. A line in the margin
shows it. The part gets its own spelling, grammar and hyphenation, and its
figures and cross-references say "Figur 2". The language at the bottom of the
window is the one at the cursor.

![Choosing the language of a section](images/part-language.png)

| Line under the text | Means |
| --- | --- |
| Red | Spelling |
| Blue, double | Grammar |
| Dotted | A suggestion about style, or something written in two ways |

**Right-click** an underlined word to see what is wrong and pick a fix.

- **Add to dictionary** accepts a word in every document on this computer. **My
  words** (Review tab) lists the words you added.
- **Ignore in this document** (spelling), **Ignore** and **Ignore rule**
  (grammar) are saved with the document, so the line doesn't come back.

Medical and statistical words that your computer's dictionary lacks, such as
*comorbidity*, *Kaplan-Meier* or *konfidensinterval*, are built in.

### Go through issues

**Go through issues** on the Review tab, or F7, lists everything that was found,
in the order of the text. The open one shows what is wrong. Pick a fix or
**Ignore**, and the next one opens. **Next** (F7) leaves it as it is.

- The buttons at the top show one kind at a time: spelling, grammar, style or
  consistency.
- **All** next to a fix changes every place with the same problem.
- **Show ignored** at the bottom lists what you have ignored, and **Restore**
  marks it again.

![Grammar mistakes explained in English and Danish](images/grammar.png)

### What the grammar checker finds

- **Verb forms**: *he have*, *didn't went*, *must to go*; in Danish *at spiser*,
  *kan laver*, and a missing nutids-r (*patienter, der modtage*)
- **Mixed-up words**: about 140 English pairs, such as *affect/effect*,
  *form/from*, *casual/causal* and *weather/whether*, judged by the words around
  them. **Ignore rule** turns off one pair and keeps the others.
- **Other mix-ups**: *could of*, *a hour*; in Danish *ligge mærke til*,
  *idag*, *af gangen*
- **Danish words split in two**: *patient gruppe*, *behandlings forløb*
- **Danish articles**: *en studie*, *dette undersøgelse*
- **Commas** it is fairly sure about. The Danish comma before a subordinate
  clause (startkomma) is optional, so it never asks for it.
- **Spacing and punctuation**: double spaces, a missing capital letter, a
  bracket that isn't closed
- **Style**: wordy phrases (*in order to*), saying the same thing twice (*end
  result*), and sentences over 50 words

### Consistency across the document

Some things can be written in two ways, as long as you stick to one. Scrift
compares the whole document and points out the places that differ from most:

- **Hyphens**: *follow-up* and *followup*, *dataset* and *data set*
- **Capitals**: *COVID-19* and *Covid-19*, *PubMed* and *Pubmed*
- **P-values**: *p < 0.05*, *P<0.05* and *p = .05*
- **Numbers**: *5 mg* and *5mg*, *12 %* and *12%*, *0.5* and *0,5*, *1.2–3.4*
  and *1.2-3.4*
- **English**: British and American spelling, *-ise* and *-ize*

### What it can't do

The grammar checker follows rules and doesn't understand the whole sentence, so
it misses some mistakes. A mixed-up word is only marked when the words next to it
make the mistake clear. It works offline, and your text is never sent anywhere.

### Word count

![The word count, with a tick box for each section](images/word-count.png)

You can choose which sections count towards a word or character limit.

1. Click the word count at the bottom of the window, or choose **Review → Word
   count**.
2. Under **Count these parts**, untick what shouldn't count. Each section is
   listed with its number of words, and so are the front page, captions and
   tables.
3. Click **Done**.

The words, characters (with and without spaces) and paragraphs change as you
tick. A section you leave out says "not counted" at its heading, and the bottom
of the window says "(selected parts)". The choice is saved in the document.

The reference list, Typst code and text deleted with track changes are never
counted.

## Comments and tracked changes

![Comments and tracked changes](images/review.png)

**Comment**: select some text and press Ctrl+Alt+M, or choose **Review → New
comment**. Others can reply, and you can resolve or delete a comment. Comments
are never printed in the PDF.

**Track changes**: turn it on under **Review**. What you type is underlined, and
what you delete is struck through. Each person has a colour. Point at a change to
see who made it and when.

- **Accept** or **Reject** works on the change at the cursor, or on everything you
  have selected. **All changes** does the whole document.
- **Previous** and **Next** go from change to change.
- Turn off **Show changes** to read the text as if every change was accepted. The
  preview and the PDF always show it that way.

Only text is tracked. Whole figures, tables and equations, and splitting or
joining paragraphs, change directly.

## Editing together

Several people can work in the same document through OneDrive.

1. Put the document in a OneDrive folder you share with your co-authors.
2. Choose **Review → Edit together**. Only one person does this.
3. The others open the same `.scrift` file from the shared folder.

Edits arrive a few seconds after OneDrive has synced them. Edits made offline
are merged later. The top of the window shows who else has the document open,
and a coloured mark shows where they are working.

**If two people change the same paragraph**, the top of the window says **N to
check**. Click it to see both versions, and keep yours, theirs or the merged
text.

> Scrift makes a folder next to the document, called `<name>.scrift-shared`.
> Don't move or delete it while others use the document.

## Export and Word files

Click **Export**, or press F12:

| Choice | Use it for |
| --- | --- |
| **PDF to Downloads** (Ctrl+Shift+E) | The quick way. Exporting again replaces the file. |
| **PDF, choose where…** | Your own name and folder |
| **PDF/A for archiving…** | Universities that require it for theses |
| **Word document…** | Co-authors who use Word |

In a PDF/A, figures that were PDF files stay sharp, but the words in them can't
be searched.

### Open a Word file

Choose **File → Open** and pick a `.docx`. Scrift makes a new `.scrift` file next
to it and leaves the Word file as it was. A short report lists anything that
couldn't come along.

Citations made with Zotero, Mendeley, EndNote or Word itself become Scrift
citations, and their sources go into your reference library.

### Open a LaTeX document or template

Choose **File → Open** and pick a `.tex` file, or a `.zip` such as the source of a
project downloaded from Overleaf. As with Word, Scrift makes a new
`.scrift` file next to it, leaves the LaTeX files as they were, and lists what
needs your attention.

- **A project in several files.** Pick the main file, the one with
  `\documentclass`. Chapters, pictures, `.bib` files and the template's own
  `.cls` and `.sty` files are found from there, as long as they are in the same
  folder or below it. In a zip, Scrift finds the main file itself.
- **What comes across.** Title and authors, text, lists, footnotes, theorems,
  equations, figures with their panels, tables with merged cells, citations and
  cross-references. Commands you made with `\newcommand` are understood.
- **The template's look.** Fonts, text size, columns, margins, headings and
  their numbering, line spacing, page header, colours and citation style are set in
  **Layout**, where you can change them. Scrift knows the common classes, such as
  article, report, book, KOMA-Script, IEEEtran, elsarticle, acmart, llncs and
  revtex. For other templates it reads the `.cls` file, so keep that in the
  project. Scrift's settings are fewer than LaTeX's, so expect a close look and not
  an identical page. Logos and special title pages don't come across.
- **What stays as LaTeX.** Drawings made in code (TikZ) and algorithms are kept
  at their place in a dashed box. The box is not printed. Put a picture there
  and delete it.

LaTeX files can contain programs. Scrift only reads the text of the files, never
runs them, and never opens files outside the project's folder.

To use a template for a new document, open the template's sample `.tex` file and
write over its text.

### Work with someone who uses Word

1. Choose **Export → Word document** and send them the file.
2. Ask them to turn on Track Changes in Word.
3. Open the file they send back in Scrift. Their changes and comments are there,
   and you can accept or reject them.

In the Word copy, headings, captions and the table of contents are Word's own.
Citations are plain text, and equations and drawings are pictures. Because the
file you get back opens as a new document, it is easiest to copy bigger changes
into your original.

## CVs

![The CV form and the finished CV](images/cv-editor.png)

A CV is a form, not a page to write on. Choose **File → New CV** and type over
the sample text.

**Content** is what you fill in. The header has your name, a headline, a photo
and contact details. Below are sections: entries (jobs and education), text,
skills, languages, short lists and publications.

- Rename a section by typing in its title, and move it with the arrows. **Add a
  section** is at the bottom.
- In the details, start a line with `- ` for a bullet. `**bold**` and `*italic*`
  also work.
- Write *present* under To for a job you still have.
- Publications come from the reference library. Show all, or tick the ones you
  want.
- For a round photo, crop it to a square.

**Layout** is how it looks. Choose one column, a sidebar or two columns, and drag
the sections where you want them. You can change colours, fonts, headings, the
photo and how skills are shown. The designs on the **CV** tab (Contrast,
Monogram, Poster, Ribbon, Margin and Bold) are starting points. A CV made with an earlier design
keeps its look.

**Versions**, on the CV tab, let one CV be both a full and a short one. Click **New
version**, and untick **Show** on what you want to leave out of it. The text is
shared, so a correction shows in every version. Export exports the version you
see.

**Fit to 1 page** and **Fit to 2 pages** tighten the spacing and the text size. If
it still doesn't fit, hide a few entries.

CVs are exported as PDF or PDF/A, not Word.

## Problems and answers

**Windows or macOS says it can't check Scrift.**
See [Why the warnings?](../README.md#why-the-warnings).

**No spelling mistakes are found, or the wrong ones.**
Check the document's language at the bottom of the window. Scrift uses your
system's dictionaries, so you may need to add the language once:

- Windows: *Settings → Time & language → Language & region*
- Mac: *System Settings → General → Language & Region*
- Linux: install the dictionary, such as `hunspell-da`

**A cross-reference shows ??.**
The figure, table or heading it pointed to was deleted. Delete the ?? and insert
a new cross-reference.

**Typing is slow in a very long document.**
Hide the preview with Ctrl+\\ while you write.

**My figure doesn't say Update available.**
Scrift must know the original file. Use **Replace** in the image library to pick
it.

**I deleted something I need.**
Undo with Ctrl+Z, or find it under **File → Version history**.

**There is a file called "(my version …)".**
The document was changed on another computer while you had it open. Compare the
two and keep the one you want.

**I have an old document.**
Files ending in `.typedown` (Scrift's earlier name) open as they are.

**Something else is wrong.**
Report it under **File → About & updates**, or as an
[issue on GitHub](https://github.com/WillyBoj/Scrift/issues).

## Keyboard shortcuts

Press **F1** in Scrift to search this guide. On a Mac, use ⌘ for Ctrl.

**Writing**

| Keys | Does |
| --- | --- |
| Ctrl+0 | Body text |
| Ctrl+1 to Ctrl+4 | Heading 1 to 4 |
| Ctrl+B, Ctrl+I, Ctrl+U | Bold, italic, underline |
| Ctrl+Shift+> and Ctrl+Shift+< | Larger or smaller text. On a Danish keyboard, Ctrl+< makes it smaller |
| Ctrl+, and Ctrl+. | Subscript, superscript |
| Ctrl+Shift+8, Ctrl+Shift+7 | Bulleted list, numbered list |
| Tab, Shift+Tab | List level down or up; first line of a paragraph in or out |
| Ctrl+Enter | New page; in an R block: run it |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+F, Ctrl+H | Find, find and replace |
| F3, Shift+F3 | Next or previous match |

**Inserting**

| Keys | Does |
| --- | --- |
| Ctrl+Shift+C | Citation |
| Ctrl+Shift+R | Cross-reference |
| Ctrl+Shift+F | Figure |
| Alt+= | Equation |
| Ctrl+Alt+F | Footnote |
| Ctrl+K | Link |
| Ctrl+Alt+M | Comment |

**The document**

| Keys | Does |
| --- | --- |
| Ctrl+N, Ctrl+O, Ctrl+S | New, open, save now |
| Ctrl+Shift+E | PDF to Downloads |
| F12 | Export menu: PDF, PDF/A or Word |
| Ctrl+\\ | Show or hide the preview |
| Ctrl+wheel, Ctrl+plus, Ctrl+minus | Zoom the editor |
| F7, Shift+F7 | Next or previous spelling and grammar issue |
| F1 | Help and guides |
