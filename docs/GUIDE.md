# Using Scrift

A tour of everything Scrift does, tab by tab. For installing, see the
[README](../README.md).

- **Documents are single files.** A document is one `.scrift` file (a zip,
  as a `.docx` is) holding the text, images, reference library and settings.
  Keep it in your OneDrive folder and open it on any PC.
- Scrift was called Typedown before; documents from then end in
  `.typedown`. They open, save and convert exactly as `.scrift` files do
  (double-click works too), and keep their ending.
- **File** (blue tab): New document (Ctrl+N), Open (Ctrl+O), Save (Ctrl+S), Save
  as, Close, and your recent documents. **About & updates** shows the
  version, looks for a new one at once and installs it (Install and
  restart), and links to the website and to report a problem. **New CV**
  further down makes a CV from a form (see [CVs](#cvs)). When Scrift starts without a
  document, the same screen is the start screen.
- **Start from a template** (start screen): *Paper*, *Thesis* and *Report*
  come with the usual sections in place, a matching design and a note in
  italics on what goes where; write over the notes. *Example paper* is a
  finished paper to look around in: you get a copy of your own.
- **Help** (F1, or File → Help) lists the keyboard shortcuts, with a search,
  and opens this guide.
- **Undo** and **Redo** are the two arrows at the top left, on every tab and
  in CVs.
- **Each document has its own window**, as in Word. Opening a document that
  is already open brings its window forward. Double-clicking a `.scrift`
  file in Explorer opens it.
- **Saving is automatic**: the title shows *Unsaved changes*, then *Saved*
  a few seconds after you stop typing. Ctrl+S saves at once, and closing the
  window saves too.
- While a document is open, Scrift works on a copy in
  `%LOCALAPPDATA%\Scrift\open`, so OneDrive only ever syncs finished files.
  If Scrift crashes, that copy is used the next time you open the file,
  and nothing is lost.
- If the file was changed on another PC while you had it open (OneDrive
  synced a newer version), Scrift never overwrites it: your version is
  saved next to it as "*name* (my version *date*).scrift".
- **Version history** (File → Version history): Scrift keeps earlier
  versions of each document by itself, when you open it, about every ten
  minutes while you work, and when you close it. *Save a version now* keeps
  one under a name, such as "Sent to supervisor".
  - Pick a version to see what has changed since then. **Restore this
    version** brings it back; the text as it was just before is kept as a
    version too, so you can always go back. **Save as a file** saves the
    version as a Scrift document, a PDF or a Word document of its own.
  - All versions from the last day are kept, then the last of each day for
    a month, then one a week. Versions with a name stay until you delete them.
  - The versions are kept on this computer, not in the `.scrift` file:
    sending the file never sends old drafts, and another PC has a history
    of its own. They follow the file when you move or rename it.
  - A document you edit together with others can't be restored over
    everyone's text; save the version as a file instead.
- **Backup copies** (on the same page, off until you turn them on): ordinary
  files in a folder you choose. Choose the format (**Scrift**, **PDF**,
  **Word**, or several), how often (each time you close the document, every
  hour, or once a day) and how many to keep of each document. *Make a copy
  now* makes one at once. The settings are for all your documents. Each
  document gets a folder of its own there, and Scrift only ever deletes
  copies it made itself. If a copy can't be made, saving still works and
  Scrift tells you.
- Documents from earlier Scrift versions (folders ending in `.scrift`):
  **File → Open old document folder** makes a single file next to the
  folder and leaves the folder as it was.
- Write on the left; the typeset pages update on the right about 0.3 s after
  you stop typing.
- **Home** tab: styles (Title, Heading 1–4, Body text, Quote), bold, italic,
  underline, strikethrough, sub- and superscript, lists, find and replace.
  **Font** sets the font, size, colour and highlight of the selected text:
  type in the font box to search (each font is shown in its own face;
  recent fonts first), type any size or pick one (Ctrl+Shift+> and
  Ctrl+Shift+< step up and down). **Clear formatting** removes it again.
  **Paragraph** aligns the paragraph (left, centre, right, justified) and
  sets its line spacing, space before and after, and its first line
  (indented or not); *Reset paragraph to its style* takes them off again.
  Paragraphs are not indented unless you ask: **Tab** indents the first
  line of a paragraph and **Shift+Tab** takes it out, as in Word (in lists
  and tables Tab works as before).
  **Styles → Edit styles** opens the style editor (or right-click a style in
  the gallery to change just that one); **Heading numbers** sets the heading
  numbers, how many levels are numbered, and chapters on new pages.
- **Insert** tab, in Word's order: *Pages* (front page, page break),
  *Tables*, *Illustrations* (figure, figure panels, drawing, image
  library), *Links* (link, cross-reference), *Text* (text box, signature,
  and a *Typst code* block for anything the editor has no button for) and
  *Symbols* (equation). You can also drag an image file into the text or paste one.
- **Tables in the editor** work like a small spreadsheet: each entry stays
  on one line where it can, and a table with many columns scrolls sideways
  (the bar under it). Tab moves to the next cell; tables can be pasted
  from Excel. How wide the columns are in the PDF is worked out from their
  text (see below), so the editor doesn't need to match it.
- **Table** tab (appears when the cursor is in a table): add and delete rows
  and columns, merge and split cells (drag across cells to select them),
  header row, alignment, style (Three lines, Striped, Grid), text size,
  width (fit, 50 %, 75 %, full) and position (in the text, or at the top or
  bottom of a page). **Shading** fills the selected cells or the whole row
  or column. **Line below** (the button after Shading, or right-click) puts
  a line under the cursor's row, for example to separate groups of rows;
  click it again to take it away. Drag a column edge, or type the column's
  share of the table in **Col %**; the two buttons beside it make all
  columns equal or fit them to their contents.
- **Table → Design** (or the *Table design* button on the table's top
  edge) is the one place for everything about how a table looks. The middle shows the table typeset exactly as it will be in the
  PDF (**Fit** shows all of it, **100 %** and **150 %** the real size).
  Left: ready-made looks (Academic, Academic with a bold header, Light
  grid, Open grid, Row lines, Banded blue, Dark header, Report, Minimal…)
  and the looks you saved with **Save this look**. Right, every setting:
  - **Lines**: above the table, under the header, under the table,
    between rows, between columns and the sides, each from none to heavy;
    and their colour.
  - **Text**: font, size, header size, a bold or italic header and its
    alignment, a bold first column, numbers right-aligned or centred (cells
    such as 16606, 0.84 (0.40–1.78), < 0.001 and – count as numbers; labels
    such as "0 h (ref)" don't), and whether long words may be split with a
    hyphen (off: words in tables are never broken).
  - **Too wide**: a table that can't fit even with its text wrapped gets
    less space in its cells, then smaller text (down to 60 %), so it never
    runs off the page. Untick it to keep the size.
  - **Cells**: space in cells (compact to tall, or your own in points) and
    whether text sits at the top, middle or bottom.
  - **Columns**: the table width, and column widths: each as wide as its
    text (the columns share the room by how much text they hold, like a
    web page), all the same, as dragged in the editor, or set each column
    yourself as auto, a width in cm (3cm), a share of the table (20%) or a
    part of the room left (1fr).
  - **Caption and page**: caption above or below, where the table goes, a
    long table that may continue on the next page (with its header
    repeated, or not), or a wide table on its own page turned sideways.
  - **Notes under the table**: abbreviations, sources, "* p < 0.05".
  The Word copy gets the same lines, column widths, fonts, alignment and
  notes (a sideways page stays upright there).
- **Front page** (Insert tab): a title page from a template.
  - Templates: Thesis, Thesis on B5 paper, Classic (centred, like LaTeX), Report,
    Modern, and Journal article (a title block at the top of the first page
    instead of a page of its own). The pictures on the left show your own
    title in each.
  - Fill in type, title, subtitle, authors, institution, supervisors, date
    and other details (ECTS, characters). Lines stay lines; empty fields are
    left out. The preview on the right is the typeset page.
  - Supervisors and co-supervisors have a field each (one name per line)
    and are labelled to match, e.g. "Supervisors: …" and "Co-supervisor: …".
    *Show supervisors on the front page* leaves them off without deleting
    them.
  - Logo: *Choose picture* (PDF, SVG or PNG), then choose where it goes:
    the template's place, or top left, top right or top centre. University
    logos are trademarks, so none are included; take yours from the
    university's design guide.
  - Picture: a picture in the middle of the page, small, medium or large
    (at most 8 cm high).
  - Many printed PhD theses are B5: the B5 template offers *Use B5 paper*,
    which changes Layout → Paper for the whole document.
  - *Save as my template* keeps the template with the details that stay the
    same (type, institution, supervisors, logo, colour), so the next
    document starts from them.
  - If the document has a Title, it moves onto the front page when you add
    one (Undo puts it back). A front page replaces Layout → *Title page*.
  - The front page is not numbered; the page after it is page 1. In the
    Word copy it is ordinary text, so it can be changed there.
  - *Edit front page* on the card, or a double-click, opens it again.
- **Drawing** (Insert tab): flowcharts and simple diagrams, such as a
  STROBE or CONSORT participant flow. Start from a blank page or one of the
  ready-made flows on the left, then change the text to your own numbers.
  - Tools: select, box, rounded box, ellipse, diamond, text, arrow and line
    (keys V, B, R, E, D, T, A, L). Click on the page for a shape of the
    usual size, or drag to draw one.
  - Double-click a shape (or press Enter) to write in it; Enter starts a new
    line, Ctrl+Enter or a click elsewhere finishes. Parts of the text can be
    formatted on their own: select them and use the bar by the box (bold,
    italic, size, colour, highlight; ✕ takes the formatting off), or Ctrl+B
    and Ctrl+I.
  - Arrows: drag from one shape to another. They stay attached and find
    their own path when shapes move; *Leaves from* and *Arrives at* choose
    the sides. Drag from the middle of an arrow to start a side branch, as
    for "Excluded (n = …)" boxes. Arrows can have a label (Yes, No).
  - Shift+click or drag over an area selects several shapes; *Line up* then
    lines up edges or spaces them evenly. Arrow keys nudge (Shift: 10 pt);
    Ctrl+D duplicates; Ctrl+Z undoes.
  - The settings on the right set text size, bold, alignment, fill, border
    and dashes. Sizes are in points, so 10 pt text is the size of body text.
  - The drawing becomes a figure with a caption and a number. In the PDF it
    is typeset as vector graphics in the document's font, scaled down if it
    is wider than the figure width (never up). *Edit drawing*, or a
    double-click, opens it again. In the Word copy it is a picture.
- **Image library** (Insert or View tab): every image in the document with a
  thumbnail and where it is used (Figure 1, Not used). Import images without
  inserting them, insert or drag them into the text, rename, replace, delete
  unused ones. A figure's *Image library* button opens the library with
  that picture picked out. *Show original* opens the folder of the original file (an R
  or Stata figure, say); when the original isn't on this computer, *Save a
  copy* saves the document's own copy where you choose. The pictures
  themselves are stored inside the `.scrift` file. **Crop** cuts a picture
  down: drag the edges or corners of the frame (or type the percentages).
  The file is not changed, so the crop can be changed or taken away later,
  PDF figures stay sharp, and it stays when R or Stata writes a new
  version. Every figure using the picture shows the crop, in the PDF and
  the Word copy. Images brought in with *Import* or *Figure*
  remember their original file: when R or Stata writes a new version, the
  panel shows **Update available**, and one click (or *Update all*) brings it
  in. Images dragged in from Explorer don't know their original; use
  *Replace* to link one.
- **References** tab:
  - **Link library**: choose the `.bib` file that Zotero keeps updated. In
    Zotero (with the Better BibTeX add-on): *File → Export Library…*, format
    *Better BibTeX*, tick *Keep updated*, save it somewhere (OneDrive is
    fine). Scrift copies it into the document as `references.bib` and
    picks up changes from Zotero by itself.
  - **Insert citation** (Ctrl+Shift+C): search by author, year or title;
    Enter adds the first match, several references make one citation; add a
    page number; double-click a citation to edit it.
  - **Style**: Vancouver [1], AMA, Nature, IEEE, APA, Harvard, Chicago,
    Elsevier Harvard. **Journal style** uses a journal's own `.csl` file
    from the Zotero Style Repository. Switching restyles everything.
  - The reference list goes at the end automatically; **Bibliography** puts
    it somewhere else.
  - **Cross-reference** (Ctrl+Shift+R): refer to a figure, a captioned
    table or a heading. It shows "Figure 2" and renumbers when things move.
    A reference to something deleted shows ??.
  - **Table of contents**, **List of figures**, **List of tables**;
    **Contents design** sets how they look.
- The numbers of headings, figures and tables are shown in the text while
  you write, as in the PDF. Scrift keeps them right by itself.
- Click the grey bar of a figure to select it, then cut, copy, delete or
  drag it.
- **Preview** button (Ctrl+\\): hide the typeset pages. While hidden,
  Scrift only saves, so typing in long documents stays fast; showing the
  preview again or exporting typesets everything first.
- **Review** tab: document language (English or Dansk; also in the status bar) for spell checking,
  hyphenation and words like "Figure"/"Figur"; spell check on or off.
  Spell checking uses the system's own spell checker. On Windows, add
  Danish under *Windows Settings → Time & language → Language & region*
  once; on a Mac, under *System Settings → General → Language & Region*;
  on Linux, install the hunspell dictionary (`hunspell-da`).
  Scrift tells the spell checker the document's language, so an English
  document is checked in English on a Danish PC too, also after spell
  check is turned off and on. Right-click an underlined word for
  suggestions, **Add to dictionary** or **Ignore all** (until Scrift
  closes). Words in the dictionary are accepted in English and Danish, in
  every document on this computer; **My words** (Review tab) lists them, to
  add more or take some out. If the system has no dictionary for the
  language, Scrift falls back to the webview's own checking.
- **Grammar** (Review tab): grammar mistakes get a blue double underline
  and style suggestions a dotted one. Right-click one to see what is wrong
  and pick a fix, or **Ignore** it or **Ignore rule** for the rest of the
  session. Scrift's own checker works in English and Danish and finds, among
  other things:
  - verb forms: *he have*, *they was*, *have went*, *didn't went*, *must
    to go*; in Danish *at spiser*, *kan laver*, *jeg spise*;
  - a/an (*a hour*, *an university*), *these finding*, *this results*,
    *more better*, and mix-ups such as *could of*, *their is*, *then/than*,
    *it's own*; in Danish *med de.* (dem), *ligge mærke til*, *hvis at*,
    and words written together that are written apart (*idag*, *ihvertfald*);
  - commas it is fairly sure about: after an opening phrase (*However,*)
    or clause (*If it rains, we stay*), before *but* between two clauses;
    in Danish the comma after an opening subordinate clause (*Når han
    kommer, går vi*), before *men*, and no comma after an opening adverb
    (*Derfor er det*). The comma before a subordinate clause in Danish
    (startkomma) is optional, so it is never asked for;
  - spacing and punctuation: a space before a comma, two spaces, doubled
    punctuation, a missing capital after a full stop, a bracket that is not
    closed, *etc*/*f.eks* without the full stop;
  - style: wordy phrases (*in order to*, *due to the fact that*, *gøre brug
    af*), words that say the same thing twice (*end result*, *revert back*)
    and sentences over 50 words.

  It doesn't understand the whole sentence, so it misses mistakes that
  need that, and it stays quiet when unsure. **Grammar settings** can
  instead use *LanguageTool on this computer*, which has many more English
  rules: install LanguageTool's free server (it needs Java) and enter its
  address (usually `http://localhost:8081`). Only addresses on this
  computer are accepted; nothing is sent online.
- **Word count**: click the word count in the status bar (or Review → Word
  count). It shows words, characters with and without spaces, and
  paragraphs. Untick the parts that should not count (the title/front
  page, a section such as the appendix, captions, tables). A section left
  out is marked "not counted" at its heading; the choice is saved in the
  document, and the status bar then says "(selected parts)".
- **Appearance**: the button at the top right. *Mode* is System (follows
  Windows or macOS), Light or Dark. *Colour* sets the colour of the ribbon, buttons,
  tabs and highlights: Scrift's warm grey-brown, blue, teal, green, purple,
  red, grey, or any colour you pick. It is kept on this PC. The page itself
  stays white, like paper, and the PDF never changes.
- **View** tab: editor and preview side by side, or either one alone, and
  the **Navigation** pane listing the headings (click one to go there).
  In a small window, opening a pane closes another one when there would be
  too little room for the text.
- **Export** (F12) opens a menu. **PDF to Downloads** (Ctrl+Shift+E) saves
  the PDF in your Downloads folder, named after the document; exporting
  again replaces it. The other choices, a PDF, a **PDF/A for archiving** or
  a Word document, ask for a name and folder every time. A message then
  offers to open the file or show its folder. PDF/A (PDF/A-2b) is the format
  many universities require for theses: fonts are embedded and the file
  stays readable for decades. PDF figures can't go into a PDF/A file as
  they are, so Scrift converts them to vector drawings for it: they stay
  sharp and look the same, but their words are no longer searchable.
- **Word files**: **File → Open** also takes a `.docx`. It is converted
  into a new `.scrift` file next to it (the Word file is not changed):
  headings, lists, tables with merged cells, pictures with captions,
  footnotes and Word cross-references come across; a short report lists
  anything left behind (equations are converted).
  Citations made with Zotero, Mendeley or EndNote, or with Word's own
  References → Insert Citation, become Scrift citations (with their page
  numbers), the works they cite go into the reference library, and the
  reference list becomes Scrift's own. The citation style comes along
  when Scrift has it (Zotero and Word's own).
  **Export → Word document** saves an editable Word copy for
  co-authors: Word heading styles, a real table of contents, captions and
  cross-references Word can update, pictures, and citations in your style.
- **Footnotes**: Insert → Footnote (Ctrl+Alt+F). Click the number to edit.
- **Equations**: Insert → Equation (Alt+=). Typed in Typst's math notation
  (`sum_(i=1)^n x_i`, `(a)/(b)`, `hat(beta)`) with a live preview and
  buttons for common symbols. In an empty paragraph it goes on its own
  line, numbered (1), (2), … and can be cross-referenced; otherwise it sits
  in the text. Click an equation to edit it. One with an error shows in red
  and never stops the rest of the document. Word equations are converted
  when importing; the Word copy shows equations as pictures.
- **Reference manager** (References → Manage references, or the *Manage
  references* button on the reference list in the text): every source in
  the document's library, which are cited and how often (with "Show in
  text"). Add references by DOI or PubMed ID (looked up online), books by
  ISBN (looked up in Open Library, or else Google Books: authors, title,
  edition, publisher, place, year and ISBN), from a .bib or .ris file
  (EndNote, Mendeley, PubMed, journal sites) or Word's source list
  (`Sources.xml`), or by hand; edit any field; find and merge duplicates; remove unused ones.
  **Export…** saves every reference in the library as BibTeX (`.bib`, for
  Zotero, LaTeX and Typst), RIS (`.ris`, for EndNote, Mendeley and
  Zotero) or Word's source list (`.xml`: in Word, References → Manage
  Sources → Browse, open the file and copy the sources across).
  References from the linked Zotero library stay read-only here, as Zotero
  is their master; "Detach to edit" makes an editable copy. Your own
  references are saved in the document (`references.json`).
- **Comments**: select text and press Ctrl+Alt+M (Review → New comment).
  Comments show in a pane beside the page with replies, Resolve and
  Delete; they are saved in the document, never printed in the PDF, and
  become real Word comments in the Word copy (and come across from Word).
- **Track changes** (Review tab): while it is on, what you type is
  underlined and what you delete is struck through instead of removed, in a
  colour per person, with who and when on hover. Deleting your own
  suggested text removes it for good. The setting is kept with the
  document, and the status bar says *Tracking changes* while it is on.
  - **Accept** / **Reject**: the change at the cursor, or every change in
    the selection (also on the right-click menu of a change).
    **Previous** / **Next** step through them; **All changes** accepts or
    rejects every change at once.
  - **Show changes** off shows the text as it reads with every change
    accepted, without changing anything.
  - The preview and the PDF always show the text with the changes accepted;
    deleted text is not counted in the word count.
  - The Word copy has real Word tracked changes, and tracked changes in a
    Word file you open come in as suggestions.
  - Whole figures, tables and equations, and splitting or joining
    paragraphs, are not tracked: they change directly.
- **Layout** tab: pick a design (Paper, Journal, Thesis, Report) to restyle
  the whole document at once; **Undo** beside the message in the status bar takes it back.
  Then change paper size, margins, 1–3 columns and the title page by hand.
  **Page numbers** shows small pages to pick where the number goes, how it
  looks ("Page 3 of 12") and whether the first page has one.
  Everything is saved in the document.
- **Styles** (Home → Styles → Edit styles): font (bundled: New Computer Modern,
  Libertinus, Source Serif 4, Source Sans 3; or any font installed on the
  PC; *Use for all headings* sets the headings at once), size, colour, bold/italic/small caps,
  alignment, spacing, first-line indent and line spacing of body text,
  title, Heading 1–4, quotes, captions, footnotes, the reference list and
  table text. Changed styles are marked with a dot and stay when you pick
  another design; **Reset to design** takes a style back. The editor page
  shows the styles too.
- **Header & footer**: text at the left, centre and right of both, with
  fields {page}, {pages}, {title}, {section} (the current Heading 1) and
  {date}; nothing on the first page; left and right swapped on even pages.
- **Reference list**: the title is a numbered Heading 1 (in the contents
  and the navigation pane) unless you turn that off.
- The preview keeps its place while you write and follows the cursor to
  the page it is on. **Click anywhere on a typeset page** to go to that
  place in the text (not in a CV, which is a form).
- **Edit together** (Review → Edit together): several people edit the same
  document through OneDrive. Scrift makes a folder next to the document
  (`<name>.scrift-shared`); keep both in a OneDrive folder you share with
  your co-authors, and they open the same `.scrift` file. Each person's
  edits are saved in a file of their own in that folder, so OneDrive never
  makes conflict copies; everyone's edits are merged a few seconds after
  OneDrive has synced them, also edits made offline. Text, comments,
  layout, your own references and figures are shared. The title bar shows
  who else has the document open, and a coloured mark shows where they are
  working. A paragraph two people changed at the same time is marked
  (**N to check** in the title bar): click it to see both versions and
  keep yours, theirs or the merged text. Do not delete the shared folder
  while others use the document.
- **Pane sizes**: drag the bar between the editor and the preview (or the
  edge of the navigation pane); double-click it for the standard size.
- **Zoom** the editor page with Ctrl+mouse wheel, Ctrl+plus and Ctrl+minus,
  or the slider in the status bar (click the percentage for 100 %). It is
  remembered; the PDF is not affected.
- **Right-click** a citation to edit or delete it, or a table cell for
  table actions. On a misspelled word you get suggestions, on a grammar
  or style underline what is wrong and the fixes; on other text the usual
  menu.
- In two- or three-column layouts, set a figure or table to **Across all
  columns** to span the page.
- **Home → Paragraph**: the arrow next to the bullet and numbering buttons
  picks the bullet shape (• – ◦ ▪ ‣) or numbering style
  (1. 1) a) a. i. A. I.) for the list the cursor is in. Lists follow the
  line spacing of their text (the line spacing button, or the Body text
  style).
- **List settings…** at the bottom of either menu: for every list, extra
  space between items and before and after the list, the indent from the
  margin, and the gap after the bullet or number.
- The indicator next to the document name shows **Saving…**, **Saved**
  (with the time, and "to OneDrive" when the file is in a OneDrive folder),
  **Unsaved changes** or **Not saved**. Click it to save now.
- After exporting, **Open PDF** opens it and **Show in folder** opens File
  Explorer at it. A plain Typst copy is written to `build\main.typ`.

## Figures, boxes, links and signatures

- **Figure panels** (Insert → Figure panels, or *Edit panels* on a figure):
  put several images or drawings in one figure as A, B, C… Pick the
  number of columns, the spacing and how the letters look (inside or
  outside the image, upper or lower case, bold). Drag the cards to reorder
  them, make one span the whole row with *Wide*, and give each its own
  sub-caption. The preview updates as you go. A cross-reference can point
  to the whole figure or to one panel ("Figure 2B").
- **Save figure as** (right-click a figure, or the button on its top
  edge): PDF, SVG, PNG or TIFF, at 300, 600 or 1200 dpi, the size the
  figure has in the document. Handy when a journal wants figures as
  separate files. **Save table as** (right-click a table, or the button on
  its top edge) saves a table as Word or PDF.
- **Text box** (Insert → Text box): a framed box for a side note, a summary
  or a definition. *Box style* sets the frame, the background, the padding
  and where it sits: full width, half width with the text flowing beside
  it (left or right), or placed freely on the page (it then lies on top of
  the text). Give it a caption and it is numbered as "Box 1" and can be
  cross-referenced. Text boxes go to Word as framed boxes, and text boxes in
  Word documents you open come in as Scrift text boxes.
- **Signature** (Insert → Signature): draw your signature with the mouse or
  a pen, or pick a picture of it, and add your name, title, place and date
  under a line. Scrift can remember it for next time (*Remember my
  signature*). It is a picture of your signature, not a certified digital
  signature.
- **Links** (Insert → Link, or Ctrl+K): to a web page, an e-mail address, or
  a place in the document (a heading, figure, table or box). Click a link
  to open, edit or remove it; Ctrl+click opens it at once. Links work in the
  PDF and in Word.
- **Line numbers** (Layout → Page setup → Line numbers): for manuscripts
  under review. Number every line or every fifth, restarting on each page
  or running through the document. The front page, the reference list and
  tables are left out unless you say otherwise. Word copies keep them.
- **File → Info**: the document's title, authors, subject, keywords and
  description. They are written into the PDF and Word files (what Explorer
  and PDF readers show) and fill in an empty front page and the {title}
  and {authors} fields of the header and footer. Below are the facts: pages,
  words, when it was created and last saved, its size and where it is, and
  who has edited it. **Inspect before sharing** removes comments, accepts
  or rejects tracked changes, and replaces names with "Author", so you can
  send a clean copy.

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

## CVs

![The CV form and the typeset CV](images/cv-editor.png)

- **File → New CV** makes a CV with sample content in the Ink design; type
  over it. A CV is a `.scrift` file like any other, saved the same way.
- In a CV the page on the left becomes a form, and the ribbon has a **CV**
  tab. The preview shows the typeset CV as you type.
- **Content** (shared by every version):
  - **Header**: name, a headline under it, a photo (Choose…, then Crop…
    to pick the part to show; crop to a square for a round photo) and
    contact lines (email, phone, address, website, LinkedIn, GitHub,
    ORCID), each shown with a small icon or a label.
  - **Sections**: Entries (role, organisation, place, from and to, and
    details), Text, Skills, Languages, Short list (a year and a line) and
    Publications. Rename a section by typing in its title; move it with the
    arrows; fold it with the triangle. **Add a section** is at the bottom.
  - In details and text, a line starting with `- ` is a bullet, and
    `**bold**` and `*italic*` work. Write *present* in To for a job you
    still have.
  - **Skills** can have years of experience. Leave the years empty to show
    none.
  - **Publications** come from the reference library (References → Manage
    references in an ordinary document, or the same library through
    Zotero). Show them all or tick the ones you want; they are listed newest
    first, optionally under a heading per year. Your name in author lists
    (such as *Morgan, A*) is shown in bold.
- **Versions** (CV tab): one CV can hold several versions, such as *Full*
  and *One page*. **New version** copies the one shown. Each version has
  its own layout and its own choice of what is shown: untick **Show** on a
  section, entry, skill or line to leave it out of this version only. The
  text is written once, so a correction shows in every version. Export
  exports the version shown.
- **Designs** (CV tab): Ink, Margin, Bold and Column are starting points.
  Picking one changes the look of the version shown and keeps where the
  sections go.
- **Layout** (next to Content): the arrangement (one column, a sidebar on
  the left or right, or two columns), the sidebar's width, look (coloured
  band, rounded box or none) and colour, the accent colour, paper, and
  **where the sections go**: drag a section between the columns or use the
  arrows. The contact details sit in the header, or become a section of
  their own (As a section). **Look** sets the header place, name style,
  photo shape and place, contact style, heading style, where dates go,
  how skills are shown (one per line, bullets, tags or bars by years),
  fonts, text size and spacing.
- **Fit to 1 page** and **Fit to 2 pages** tighten the spacing, then the
  text size in half-point steps, until the version fits. If it still does
  not fit at 8 pt, hide a few entries in that version.
- A CV is exported as PDF (or PDF/A); there is no Word copy.

## Keyboard shortcuts

| Keys | Does |
| --- | --- |
| Ctrl+0 | Body text |
| Ctrl+1 … Ctrl+4 | Heading 1 … 4 |
| Ctrl+B / I / U | Bold / italic / underline |
| Ctrl+Shift+> / < | Text size up / down |
| Tab / Shift+Tab (in a paragraph) | Indent the first line / take it out |
| Ctrl+wheel, Ctrl+plus / minus | Zoom the editor |
| Ctrl+, / Ctrl+. | Subscript / superscript |
| Ctrl+Shift+8 / 7 | Bulleted / numbered list |
| Tab / Shift+Tab | List level down / up |
| Ctrl+Enter | Page break; in an R block: run it |
| Ctrl+Z / Ctrl+Y | Undo / redo |
| Ctrl+Shift+F | Insert figure |
| Ctrl+F / Ctrl+H | Find / find and replace |
| Enter or F3 / Shift+Enter or Shift+F3 | Next / previous match (the editor scrolls to it) |
| Ctrl+Shift+C | Insert citation |
| Ctrl+Shift+R | Insert cross-reference |
| Ctrl+K | Insert or edit a link |
| Ctrl+\\ | Show or hide the preview |
| F1 | Help: the shortcuts and the user guide |
| Ctrl+Shift+E | Export the PDF to Downloads |
| F12 | Export menu (PDF, PDF/A or Word) |
| Ctrl+N | New document |
| Ctrl+O | Open document |
| Ctrl+S | Save now |

Ctrl+Alt shortcuts are avoided on purpose: on a Danish keyboard Ctrl+Alt is
AltGr, which types @, $, { and so on.

Very early documents (a folder with a `main.typ` file) open as a single
Typst code block; the original file is kept.
