import { keyText, macShortcutLabels, mod, modAlt } from "./platform";
import { openDrawingEditor } from "./drawing";
import { Deletion, Insertion, TrackChanges, changesAt } from "./trackchanges";
import { FrontPage, openFrontPageEditor, parseFields, setFrontContext } from "./frontpage";
import { CV_DESIGNS, CvBlock, CvPane, isCv } from "./cv";
import { appearanceMenu, applyAppearance } from "./appearance";
import { EditorState, NodeSelection } from "@tiptap/pm/state";
import { invoke } from "@tauri-apps/api/core";
import { open, save, ask } from "@tauri-apps/plugin-dialog";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { documentDir, join } from "@tauri-apps/api/path";
import { Editor, type JSONContent } from "@tiptap/core";
import StarterKit from "@tiptap/starter-kit";
import Subscript from "@tiptap/extension-subscript";
import Superscript from "@tiptap/extension-superscript";
import { Placeholder } from "@tiptap/extensions";
import {
  Figure,
  PageBreak,
  Title,
  LatexCode,
  TypstBlock,
  WordShortcuts,
  ListStyles,
  Footnote,
  refreshFigureThumbnails,
  setThumbnailLoader,
} from "./extensions";
import { splitCellDialog } from "./splitcell";
import { OTHER, TABLE_WIDTHS, fillWidths, sizeDialog } from "./sizes";
import { rowLine, tableExtensions, tableFigureAttrs } from "./tables";
import { setupPreviewClicks } from "./jump";
import { helpDialog } from "./help";
import { askText, button, dialog, sure, textInput } from "./ui";
import { showVersions, warnAboutBackup } from "./versions";
import { GrammarCheck, applyFix, configureGrammar, grammarEnabled, grammarIssueAt, onGrammarChange, onGrammarNotice, setGrammarEnabled } from "./grammar";
import { nextIssue, setupIssues, toggleIssues } from "./issues";
import { english, ignoreIssue, ignoreRule, ignoreWord, loadProofing, onProofingChange, setEnglish, setupProofing, type English } from "./proofing";
import { SpellCheck, changeDictionary, configureSpelling, dictionaryWords, loadDictionary, misspellingAt, misspellingMessage, onNativeSpelling, suggestions, usingNativeSpelling } from "./spell";
import { LANGUAGES, PartLanguage, languageAtCursor, rangeLanguage, sectionScope, selectionScope, setLanguage, type Lang, type Scope } from "./language";
import { AbbreviationCheck, AbbreviationList, abbreviationIssueAt, abbreviationsDialog, configureAbbreviations, ignoreAbbreviation } from "./abbreviations";
import { sectionColumnsDialog } from "./columns";
import { PartStart, ScriftDocument, partAt, partDialog, selectPart } from "./parts";
import { FindReplace, findNext, findState, replaceAll, replaceCurrent, scrollToCurrent, setSearch } from "./find";
import { DRAG_TYPE, ImageLibrary, IMAGE_TYPES, importFile, isImageFile } from "./library";
import { QUICK_EVENT, type QuickTool } from "./quick";
import {
  referenceExtensions,
  setReferenceEntries,
  setReferenceLanguage,
  updateNumbering,
  type BibEntry,
} from "./references";
import { citationDialog, crossRefDialog, editCitationAt } from "./dialogs";
import { MathBlock, MathInline, equationDialog } from "./math";
import * as comments from "./comments";
import { FILL_COLORS, Highlight, TextStyle, colorPicker, popover, setupFormatting } from "./format";
import { documentText, getFonts, clearLayout, contentsDialog, headerFooterDialog, headingStylesDialog, listsDialog, loadLayout, paragraphDefaults, referencesDialog, setupLayout, styleEditorDialog } from "./layout";
import { ParagraphFormatting, setupParagraph } from "./paragraph";
import { setupSidePanes, setupSplitters, setupZoom } from "./panes";
import { NumbersInText } from "./numbers";
import type { CollabHooks } from "./collab";
import { aboutDialog, setupUpdates } from "./updates";
import { countDialog, countDocument, loadExcluded, saveExcluded, statusLabel, type Kind } from "./count";
import { refName, targets } from "./references";
import { TextBox, textBoxAt, textBoxDialog } from "./textbox";
import { Signature, signatureAt, signatureDialog } from "./signature";
import { linkDialog, setupLinkBar } from "./links";
import { panelComposer } from "./panels";
import { saveFigureDialog, saveTableDialog } from "./saveas";
import { findTableFigure } from "./tables";
import { flushInfo, showInfo } from "./info";
import { checkBeforeExport, rDocumentOpened, rExtensions, rSettingsDialog, runR, setupR } from "./r";

type Problem = { error: boolean; message: string; line: number | null; hints: string[] };
type CompileResult = { ok: boolean; pages: (string | null)[]; hashes: string[]; problems: Problem[]; millis: number; words: number; blocks: [number, number, number][] };
type DocInfo = { file: string; name: string; recovered: boolean; doc: JSONContent | null; language: string; export_suggestion: string };
type Saved = { file: string; name: string; conflict: string | null; notice?: string | null };
type RecentDoc = { path: string; name: string; folder: string; exists: boolean };
type ExportResult = { path: string; millis: number; needs_location: boolean };
type ImportedFigure = { src: string; label: string };
type LibraryInfo = {
  source: string | null;
  present: boolean;
  source_status: "linked" | "missing" | "none";
  count: number;
  error: string | null;
  style: string;
  styles: { name: string; label: string }[];
};

const $ = <T extends HTMLElement>(sel: string) => document.querySelector<T>(sel)!;
const preview = $("#preview");
const statusEl = $("#status");
const wordsEl = $("#words");
const docNameEl = $("#doc-name");
const pagesEl = $("#pages");
const langStatusEl = $("#lang-status");
const languageSelect = $<HTMLSelectElement>("#language-select");
const englishSelect = $<HTMLSelectElement>("#english-select");

const DEBOUNCE_MS = 300;

const STARTER_DOC: JSONContent = {
  type: "doc",
  content: [
    { type: "title", content: [{ type: "text", text: "My first paper" }] },
    { type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Introduction" }] },
    {
      type: "paragraph",
      content: [
        { type: "text", text: "Write here as you would in Word. Pick styles from the " },
        { type: "text", text: "Home", marks: [{ type: "bold" }] },
        { type: "text", text: " ribbon or use " },
        { type: "text", text: keyText("Ctrl+1"), marks: [{ type: "italic" }] },
        { type: "text", text: " to " },
        { type: "text", text: keyText("Ctrl+4"), marks: [{ type: "italic" }] },
        { type: "text", text: " for headings and " },
        { type: "text", text: keyText("Ctrl+0"), marks: [{ type: "italic" }] },
        { type: "text", text: " for body text. The typeset pages update on the right." },
      ],
    },
    { type: "heading", attrs: { level: 1 }, content: [{ type: "text", text: "Methods" }] },
    {
      type: "paragraph",
      content: [{ type: "text", text: "Insert figures and tables from the Insert tab, or drag an image into the text. Lists work as in Word:" }],
    },
    {
      type: "bulletList",
      content: [
        { type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "Type text, press Enter for the next item" }] }] },
        { type: "listItem", content: [{ type: "paragraph", content: [{ type: "text", text: "Tab and Shift+Tab change the level" }] }] },
      ],
    },
  ],
};

let pageUrls: string[] = [];

/** Runs `fn` once in the next screen frame, however often it is asked for. */
const frameJobs = new Map<string, () => void>();
function onNextFrame(key: string, fn: () => void) {
  if (frameJobs.size === 0) {
    requestAnimationFrame(() => {
      const jobs = [...frameJobs.values()];
      frameJobs.clear();
      jobs.forEach((j) => j());
    });
  }
  frameJobs.set(key, fn);
}

let compileTimer: number | undefined;
let exportSuggestion = "";
let spellcheck = true;
let previewVisible = true;
/** This window has a document open (otherwise it shows the start screen). */
let hasDoc = false;
let flushTimer: number | undefined;
/** The open .scrift file's full path. */
let currentFile = "";
/** Seconds of quiet before the .scrift file is rewritten. */
const FLUSH_MS = 2500;
let referenceEntries: BibEntry[] = [];

let readyTimer = 0;
let messageAt = 0;
function setStatus(text: string, isError = false) {
  window.clearTimeout(readyTimer);
  messageAt = Date.now();
  statusEl.textContent = text;
  statusEl.className = isError ? "error" : "";
}

/** "Ready" after typesetting, but not before a message has been there long
 * enough to read: opening a document typesets it at once. */
function setReady() {
  if (!hasDoc) return;
  window.clearTimeout(readyTimer);
  const wait = messageAt ? messageAt + 6000 - Date.now() : 0;
  if (wait > 0) {
    readyTimer = window.setTimeout(setReady, wait);
    return;
  }
  setStatus("Ready");
  messageAt = 0;
}

/** Problems from typesetting go away as soon as they are solved. */
function setProblem(text: string, isError = true) {
  setStatus(text, isError);
  messageAt = 0;
}

// Thumbnails in figure cards, rendered by Typst (so PDFs work too).
setThumbnailLoader(async (src) => {
  const name = src.split("/").pop();
  if (!name) return null;
  try {
    const svg = await invoke<string>("asset_thumbnail", { name });
    return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  } catch {
    return null;
  }
});

function labelFor(src: string) {
  const stem = src.split("/").pop()!.replace(/\.[^.]+$/, "");
  return `fig:${stem.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
}

// ---- Editor ----

async function insertFiles(files: File[], at?: number) {
  for (const file of files) {
    try {
      const fig = await importFile(file);
      const chain = editor.chain().focus();
      if (at !== undefined) chain.setTextSelection(at);
      chain.insertFigure(fig).run();
      setStatus("Figure inserted. Write its caption in the box.");
    } catch (e) {
      setStatus(String(e), true);
    }
  }
  if (library.visible) void library.refresh();
}

const editor = new Editor({
  element: $("#editor"),
  extensions: [
    ScriftDocument,
    StarterKit.configure({
      document: false,
      heading: { levels: [1, 2, 3, 4] },
      codeBlock: false,
      link: { openOnClick: false, autolink: true },
    }),
    Subscript,
    Superscript,
    Placeholder.configure({
      placeholder: ({ node }) =>
        node.type.name === "figure"
          ? "Write a caption…"
          : node.type.name === "tableCaption"
            ? "Write a table caption…"
            : "Start writing…",
      showOnlyCurrent: false,
      includeChildren: true,
    }),
    Title,
    FrontPage,
    CvBlock,
    Insertion,
    Deletion,
    TrackChanges,
    PageBreak,
    TypstBlock,
    LatexCode,
    ...rExtensions,
    Figure,
    TextBox,
    Signature,
    ...tableExtensions,
    ...referenceExtensions,
    FindReplace,
    SpellCheck,
    GrammarCheck,
    WordShortcuts,
    ListStyles,
    Footnote,
    MathInline,
    MathBlock,
    comments.CommentMark,
    TextStyle,
    Highlight,
    ParagraphFormatting,
    PartLanguage,
    PartStart,
    AbbreviationList,
    AbbreviationCheck,
    NumbersInText,
  ],
  editorProps: {
    // Scrift checks spelling itself, in the document's language (spell.ts).
    attributes: { spellcheck: "false", lang: "en" },
    // Images dropped from Explorer, or dragged in from the image library.
    handleDrop(view, event) {
      const e = event as DragEvent;
      const dt = e.dataTransfer;
      if (!dt) return false;
      const pos = view.posAtCoords({ left: e.clientX, top: e.clientY })?.pos;
      const src = dt.getData(DRAG_TYPE);
      if (src) {
        e.preventDefault();
        const chain = editor.chain().focus();
        if (pos !== undefined) chain.setTextSelection(pos);
        chain.insertFigure({ src, label: labelFor(src) }).run();
        return true;
      }
      const files = [...dt.files].filter(isImageFile);
      if (!files.length) return false;
      e.preventDefault();
      void insertFiles(files, pos);
      return true;
    },
    // Enter on a selected citation edits it (double-click: see below).
    handleKeyDown(view, event) {
      // Ctrl+K: Insert → Link, as in Word.
      if ((event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey && event.key.toLowerCase() === "k") {
        event.preventDefault();
        if (hasDoc) linkDialog(editor, setStatus);
        return true;
      }
      const sel = view.state.selection as { node?: { type: { name: string } }; from: number };
      if (event.key === "Enter" && sel.node?.type.name === "citation") {
        editCitationAt(editor, referenceEntries, sel.from);
        return true;
      }
      return false;
    },
    // Pasted images, e.g. a screenshot.
    handlePaste(_view, event) {
      const files = [...(event.clipboardData?.files ?? [])].filter(isImageFile);
      if (!files.length) return false;
      void insertFiles(files);
      return true;
    },
  },
  content: { type: "doc", content: [{ type: "paragraph" }] },
  onUpdate: () => {
    scheduleCompile();
    if (cvMode) {
      cvPane.sync();
      showCvRibbon();
    }
    library.documentChanged();
    updateNumbering(editor);
    scheduleSideUpdates();
    comments.documentChanged();
  },
  // Once per screen frame, however many changes came in (typing fast,
  // or a co-author's edits).
  onTransaction: () => onNextFrame("ribbon", () => {
    updateRibbon();
    updateFindCount();
    markCurrentHeading();
    comments.cursorMoved();
  }),
});

const library = new ImageLibrary($("#library"), editor, setStatus, () => {
  refreshFigureThumbnails();
  void compileNow();
});

// Quick buttons on items in the text (a table's Table design, a picture's
// Image library, the reference list's Manage references) open their tool.
document.addEventListener(QUICK_EVENT, (e) => {
  const q = (e as CustomEvent<QuickTool>).detail;
  if (q.tool === "imageLibrary") void library.reveal(q.src);
  else if (q.tool === "panels") void panelComposer(editor, { status: setStatus, pos: q.pos });
  else if (q.tool === "saveFigure") saveFigureDialog(editor, q.pos, { file: currentFile, status: setStatus });
  else if (q.tool === "saveTable") saveTableDialog(editor, q.pos, { file: currentFile, status: setStatus });
  else void commands[q.tool]();
});

function applyEditorAttributes(lang: string) {
  // The webview's own spell checking only where Scrift's has no dictionary.
  const native = spellcheck && usingNativeSpelling();
  editor.setOptions({
    editorProps: { ...editor.options.editorProps, attributes: { spellcheck: String(native), lang } },
  });
}
onNativeSpelling(() => applyEditorAttributes(languageSelect.value || "en"));

// ---- Preview and compile ----

/** A fresh undo history (after a document is loaded): Undo stops at the document as opened. */
function clearUndo() {
  const { doc, plugins, selection } = editor.state;
  editor.view.updateState(EditorState.create({ doc, plugins, selection }));
}

/** Hashes of the pages the preview shows (see the compile command). */
let pageHashes: string[] = [];

/** Shows each typeset page as an image, so pages never interfere with each other. A null page is unchanged. */
function showPages(pages: (string | null)[], hashes: string[] = []) {
  // Pages are updated in place, each keeping its height, so the preview
  // stays where it was scrolled to while the new pages load. Unchanged
  // pages (null) keep their picture.
  const scroll = preview.scrollTop;
  const released: string[] = [];
  const divs = [...preview.querySelectorAll<HTMLDivElement>(":scope > .page")];
  pages.forEach((svg, i) => {
    let div = divs[i];
    if (svg === null && div) return;
    if (!div) {
      div = document.createElement("div");
      div.className = "page";
      const img = document.createElement("img");
      img.alt = `Page ${i + 1}`;
      img.style.width = "100%";
      img.style.display = "block";
      div.appendChild(img);
      preview.appendChild(div);
    }
    if (svg === null) return;
    const img = div.querySelector("img")!;
    // The page's shape, from the SVG's size, so its height is right at once.
    const head = svg.slice(0, 400);
    const m = /<svg[^>]*?\bwidth="([\d.]+)pt"[^>]*?\bheight="([\d.]+)pt"/.exec(head) ?? /viewBox="0 0 ([\d.]+) ([\d.]+)"/.exec(head);
    if (m) img.style.aspectRatio = `${m[1]} / ${m[2]}`;
    if (pageUrls[i]) released.push(pageUrls[i]);
    pageUrls[i] = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
    img.src = pageUrls[i];
  });
  divs.slice(pages.length).forEach((d) => d.remove());
  released.push(...pageUrls.slice(pages.length));
  pageUrls.length = pages.length;
  pageHashes = hashes.slice(0, pages.length);
  preview.scrollTop = scroll;
  // Old pictures are released once the new ones have had time to show.
  window.setTimeout(() => released.forEach((u) => URL.revokeObjectURL(u)), 2000);
}

/** (page, height on page) of each top-level block in the last typeset. */
let blockPositions = new Map<number, [number, number]>();
let followedPage = 0;

/** The top-level block with the cursor. */
function cursorBlock() {
  return editor.state.selection.$from.index(0);
}

/**
 * Scrolls the preview to the cursor's place in the PDF when it is out of
 * view (or `force`), so the preview follows the writing.
 */
function followCursor(force = false) {
  if (!previewVisible || !blockPositions.size) return;
  let i = cursorBlock();
  let pos = blockPositions.get(i);
  // Blocks with no output (an empty list, say): the nearest one before.
  while (!pos && i > 0) pos = blockPositions.get(--i);
  if (!pos) return;
  const [page, y] = pos;
  const div = preview.querySelectorAll<HTMLDivElement>(":scope > .page")[page - 1];
  if (!div) return;
  const target = div.offsetTop + y * div.offsetHeight;
  const top = preview.scrollTop;
  const visible = target > top + 40 && target < top + preview.clientHeight - 60;
  if (force || !visible) preview.scrollTo({ top: Math.max(0, target - preview.clientHeight / 3), behavior: "smooth" });
  followedPage = page;
}

let followTimer = 0;
editor.on("selectionUpdate", () => {
  window.clearTimeout(followTimer);
  followTimer = window.setTimeout(() => followCursor(), 250);
  showTrackState();
});

setupPreviewClicks(preview, editor, () => hasDoc && !preview.classList.contains("stale") && !document.body.classList.contains("cv-mode"));

/** Track changes on or off for this document (kept with it, as in Word). */
async function setTracking(on: boolean, save = true) {
  editor.storage.trackChanges.author = myName;
  editor.commands.setTrackChanges(on);
  showTrackState();
  if (save) {
    await invoke("set_track_changes", { on }).catch((e) => setStatus(String(e), true));
    setStatus(on ? "Track changes is on: your edits are kept as suggestions." : "Track changes is off.");
  }
}

$("#track-status").addEventListener("click", () => commands.trackChanges());

function showTrackState() {
  const on = !!editor.storage.trackChanges?.on;
  $("#btn-track").classList.toggle("active", on);
  $("#btn-track").setAttribute("aria-pressed", String(on));
  $("#track-status").hidden = !on;
  const here = hasDoc && changesAt(editor.state).length > 0;
  for (const c of ["acceptChange", "rejectChange"]) $<HTMLButtonElement>(`[data-cmd=${c}]`).disabled = !here;
}

/**
 * What reads or writes the open document runs one at a time, in the order
 * asked for. The commands work in the background, so without this an older
 * text could be saved after a newer one.
 */
let lastTurn: Promise<unknown> = Promise.resolve();
function inTurn<T>(job: () => Promise<T>): Promise<T> {
  const run = lastTurn.then(job);
  lastTurn = run.catch(() => {});
  return run;
}

/** The typesetting that waits for its turn. It takes the text as it is when it starts, so one is enough. */
let waiting: Promise<void> | null = null;

/** Typesets the document (and shows the pages if the preview is visible). */
function compileNow(): Promise<void> {
  window.clearTimeout(compileTimer);
  waiting ??= inTurn(() => {
    waiting = null;
    return typeset();
  });
  return waiting;
}

async function typeset() {
  if (!hasDoc) return;
  try {
    // Pages the preview already shows are not drawn or sent again.
    const result = await invoke<CompileResult & { dirty: boolean }>("compile", { doc: editor.getJSON(), pages: previewVisible, known: pageHashes });
    if (result.dirty) scheduleFlush();
    if (result.ok) {
      const before = blockPositions.get(cursorBlock())?.[0];
      blockPositions = new Map(result.blocks.map(([i, page, y]) => [i, [page, y]]));
      if (previewVisible) {
        showPages(result.pages, result.hashes);
        // Typing moved the text to another page: follow it there.
        const after = blockPositions.get(cursorBlock())?.[0];
        if (after && after !== before && after !== followedPage) window.setTimeout(() => followCursor(), 50);
        pagesEl.textContent = `${result.pages.length} page${result.pages.length === 1 ? "" : "s"}`;
      }
      preview.classList.remove("stale");
      const warn = result.problems[0];
      if (warn) setProblem(`Warning: ${warn.message}`, false);
      else setReady();
    } else {
      // Keep the last good pages, dimmed, and show the first error.
      preview.classList.add("stale");
      const p = result.problems[0];
      const hint = p?.hints[0] ? ` (${p.hints[0]})` : "";
      setProblem(`The preview has a problem: ${p?.message ?? "unknown error"}${hint}`);
    }
  } catch (e) {
    setProblem(String(e));
  }
}

/** While the preview is hidden, only save: no typesetting at all. */
async function saveOnly() {
  window.clearTimeout(compileTimer);
  try {
    const result = await inTurn(async () => (hasDoc ? invoke<{ words: number; dirty: boolean }>("save_document", { doc: editor.getJSON() }) : null));
    if (!result) return;
    if (result.dirty) scheduleFlush();
    setReady();
  } catch (e) {
    setProblem(String(e));
  }
}

function scheduleCompile() {
  window.clearTimeout(compileTimer);
  if (hasDoc) setSaveState("unsaved");
  compileTimer = window.setTimeout(previewVisible ? compileNow : saveOnly, DEBOUNCE_MS);
}

function setView(view: string) {
  $("#panes").className = `panes view-${view}`;
  document.querySelectorAll<HTMLElement>("[data-view]").forEach((b) => b.classList.toggle("active", b.dataset.view === view));
  const visible = view !== "editor";
  $("#btn-preview").classList.toggle("active", visible);
  if (visible && !previewVisible) {
    previewVisible = true;
    void compileNow(); // catch up in one go
  }
  previewVisible = visible;
}

// ---- Find and replace ----

const findBar = $("#find-bar");
const findInput = $<HTMLInputElement>("#find-input");
const replaceInput = $<HTMLInputElement>("#replace-input");
const findCount = $("#find-count");
const caseBtn = $<HTMLButtonElement>("#find-case");
const wordBtn = $<HTMLButtonElement>("#find-word");

function openFind(withReplace: boolean) {
  findBar.hidden = false;
  $("#replace-row").hidden = !withReplace;
  // Start from the selected text, as Word does.
  const { from, to } = editor.state.selection;
  const selected = editor.state.doc.textBetween(from, to, " ");
  if (selected && selected.length < 100 && !selected.includes("\n")) findInput.value = selected;
  findInput.focus();
  findInput.select();
  runSearch();
}

function closeFind() {
  findBar.hidden = true;
  setSearch(editor, { query: "" });
  editor.commands.focus();
}

function runSearch() {
  setSearch(editor, {
    query: findInput.value,
    caseSensitive: caseBtn.classList.contains("active"),
    wholeWord: wordBtn.classList.contains("active"),
  });
  // Show the first match from the cursor while typing, without moving the cursor.
  scrollToCurrent(editor);
}

function updateFindCount() {
  if (findBar.hidden) return;
  const s = findState(editor.state);
  findCount.textContent = !s.query ? "" : s.matches.length ? `${s.current + 1} of ${s.matches.length}` : "No matches";
}

findInput.addEventListener("input", runSearch);
findInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    findNext(editor, e.shiftKey);
  }
  if (e.key === "Escape") closeFind();
});
replaceInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    e.preventDefault();
    replaceCurrent(editor, replaceInput.value);
  }
  if (e.key === "Escape") closeFind();
});
for (const btn of [caseBtn, wordBtn]) {
  btn.addEventListener("click", () => {
    btn.classList.toggle("active");
    runSearch();
  });
}
$("#find-next").addEventListener("click", () => findNext(editor));
$("#find-prev").addEventListener("click", () => findNext(editor, true));
$("#find-close").addEventListener("click", closeFind);
$("#replace-one").addEventListener("click", () => replaceCurrent(editor, replaceInput.value));
$("#replace-all").addEventListener("click", () => {
  const n = replaceAll(editor, replaceInput.value);
  setStatus(n ? `Replaced ${n} occurrence${n > 1 ? "s" : ""}` : "Nothing to replace");
});

// ---- Ribbon ----

const tablePicker = $("#table-picker");

const commands: Record<string, () => void> = {
  undo: () => (cvMode ? cvUndo("undo") : editor.chain().focus().undo().run()),
  redo: () => (cvMode ? cvUndo("redo") : editor.chain().focus().redo().run()),
  bold: () => editor.chain().focus().toggleBold().run(),
  italic: () => editor.chain().focus().toggleItalic().run(),
  underline: () => editor.chain().focus().toggleUnderline().run(),
  strike: () => editor.chain().focus().toggleStrike().run(),
  subscript: () => editor.chain().focus().toggleSubscript().run(),
  superscript: () => editor.chain().focus().toggleSuperscript().run(),
  // Formatting only: comments and links stay.
  clear: () => {
    const chain = editor.chain().focus();
    for (const m of ["bold", "italic", "underline", "strike", "subscript", "superscript", "code", "textStyle", "highlight"]) chain.unsetMark(m);
    chain.run();
  },
  bulletList: () => editor.chain().focus().toggleBulletList().run(),
  orderedList: () => editor.chain().focus().toggleOrderedList().run(),
  indent: () => editor.chain().focus().sinkListItem("listItem").run(),
  outdent: () => editor.chain().focus().liftListItem("listItem").run(),
  pageBreak: () => editor.chain().focus().insertPageBreak().run(),
  partStart: () => hasDoc && partDialog(editor, { lang: languageSelect.value }),
  partLanguage: () => {
    if (!hasDoc) return;
    const r = $("[data-cmd=partLanguage]").getBoundingClientRect();
    contextMenu(r.left, r.bottom + 4, partLanguageItems());
  },
  rBlock: () => hasDoc && editor.chain().focus().insertRBlock().run(),
  rRunAll: () => hasDoc && void runR(),
  rSettings: () => void rSettingsDialog(),
  typst: () => editor.chain().focus().insertTypstBlock().run(),
  figure: () => void pickFigure(),
  figurePanels: () => hasDoc && void panelComposer(editor, { status: setStatus }),
  link: () => hasDoc && linkDialog(editor, setStatus),
  textBox: () => hasDoc && editor.chain().focus().insertTextBox().run(),
  signature: () => hasDoc && void signatureDialog(editor, { lang: languageSelect.value, status: setStatus }),
  drawing: () => insertDrawing(),
  frontPage: () => insertFrontPage(),
  library: () => library.toggle(),
  find: () => openFind(false),
  replace: () => openFind(true),
  citation: () => void openCitationDialog(),
  wordCount: () => openCount(),
  footnote: () => footnoteDialog(),
  newComment: () => hasDoc && comments.newComment(),
  trackChanges: () => hasDoc && void setTracking(!editor.storage.trackChanges.on),
  acceptChange: () => hasDoc && editor.chain().focus().acceptChange().run(),
  rejectChange: () => hasDoc && editor.chain().focus().rejectChange().run(),
  prevChange: () => hasDoc && (editor.commands.nextChange(true) || setStatus("There are no tracked changes.")),
  nextChange: () => hasDoc && (editor.commands.nextChange() || setStatus("There are no tracked changes.")),
  showChanges: () => {
    const shown = !editor.view.dom.classList.toggle("tc-final");
    $("#btn-show-changes").classList.toggle("active", shown);
    setStatus(shown ? "Changes are shown." : "Showing the text with every change accepted. Nothing has been changed.");
  },
  changesMenu: () => {
    const r = $("[data-cmd=changesMenu]").getBoundingClientRect();
    contextMenu(r.left, r.bottom + 4, [
      ["Accept all changes", () => editor.chain().focus().acceptAllChanges().run()],
      ["Reject all changes", () => editor.chain().focus().rejectAllChanges().run()],
    ]);
  },
  // Loaded the first time it is opened.
  manageRefs: async () =>
    hasDoc &&
    (await import("./refmanager")).referenceManager(editor, {
      changed: async () => {
        await refreshReferences();
        localMetaChanged();
        scheduleFlush();
        await compileNow();
      },
      status: (t, err) => setStatus(t, err),
    }),
  issues: () => hasDoc && toggleIssues(),
  toggleComments: () => hasDoc && comments.togglePane(),
  equation: () => hasDoc && equationDialog(editor),
  headingStyles: () => headingStylesDialog(),
  styleEditor: () => void styleEditorDialog(),
  tableEqualColumns: () => editor.chain().focus().setEqualColumns(true).run(),
  tableFitColumns: () => editor.chain().focus().setEqualColumns(false).run(),
  headerFooter: () => headerFooterDialog(),
  contentsStyle: () => contentsDialog(),
  listsStyle: () => hasDoc && listsDialog(),
  referencesStyle: () => referencesDialog(),
  nav: () => toggleNav(),
  crossRef: () => crossRefDialog(editor),
  bibliography: () => editor.chain().focus().insertOutline("bibliography").run(),
  abbreviations: () => hasDoc && abbreviationsDialog(editor),
  toc: () => editor.chain().focus().insertOutline("tableOfContents").run(),
  lof: () => editor.chain().focus().insertOutline("listOfFigures").run(),
  lot: () => editor.chain().focus().insertOutline("listOfTables").run(),
  tablePicker: () => {
    tablePicker.hidden = !tablePicker.hidden;
    if (!tablePicker.hidden) $<HTMLInputElement>("#tp-rows").focus();
  },
  // Table tab
  tableDesign: () => void import("./tabledesign").then((m) => m.tableDesignDialog(editor)),
  addRowBefore: () => editor.chain().focus().addRowBefore().run(),
  addRowAfter: () => editor.chain().focus().addRowAfter().run(),
  addColumnBefore: () => editor.chain().focus().addColumnBefore().run(),
  addColumnAfter: () => editor.chain().focus().addColumnAfter().run(),
  deleteRow: () => editor.chain().focus().deleteRow().run(),
  deleteColumn: () => editor.chain().focus().deleteColumn().run(),
  deleteTable: () => editor.chain().focus().deleteTableFigure().run(),
  mergeCells: () => editor.chain().focus().mergeCells().run(),
  splitCell: () => splitCellDialog(editor),
  toggleHeaderRow: () => editor.chain().focus().toggleHeaderRow().run(),
  rowLine: () => editor.chain().focus().setRowLine(rowLine(editor.state) ? "" : "0.5").run(),
  alignLeft: () => editor.chain().focus().setCellAttribute("align", null).run(),
  alignCenter: () => editor.chain().focus().setCellAttribute("align", "center").run(),
  alignRight: () => editor.chain().focus().setCellAttribute("align", "right").run(),
};

$("#tp-insert").addEventListener("click", () => {
  const rows = Math.min(Math.max(Number($<HTMLInputElement>("#tp-rows").value) || 4, 2), 60);
  const cols = Math.min(Math.max(Number($<HTMLInputElement>("#tp-cols").value) || 3, 1), 20);
  tablePicker.hidden = true;
  editor.chain().focus().insertTableFigure({ rows, cols }).run();
});
for (const id of ["#tp-rows", "#tp-cols"]) {
  $(id).addEventListener("keydown", (e) => {
    if ((e as KeyboardEvent).key === "Enter") {
      // Stop the Enter from also reaching the new table's first cell.
      e.preventDefault();
      $("#tp-insert").click();
    }
    if ((e as KeyboardEvent).key === "Escape") tablePicker.hidden = true;
  });
}

/** Formatting whose ribbon button lights up when the cursor is inside it. */
const toggles = ["bold", "italic", "underline", "strike", "subscript", "superscript", "bulletList", "orderedList"];

function currentStyle(): string {
  if (editor.isActive("title")) return "title";
  for (const level of [1, 2, 3, 4]) if (editor.isActive("heading", { level })) return `h${level}`;
  if (editor.isActive("blockquote")) return "quote";
  return "paragraph";
}

function selectTab(name: string) {
  document.querySelectorAll<HTMLElement>(".ribbon-tabs .tab[data-tab]").forEach((t) => t.classList.toggle("active", t.dataset.tab === name));
  document.querySelectorAll<HTMLElement>(".panel").forEach((p) => (p.hidden = p.dataset.panel !== name));
}

function updateRibbon() {
  for (const name of toggles) {
    document.querySelector(`[data-cmd="${name}"]`)?.classList.toggle("active", editor.isActive(name));
  }
  $<HTMLButtonElement>('[data-cmd="undo"]').disabled = !editor.can().undo();
  $<HTMLButtonElement>('[data-cmd="redo"]').disabled = !editor.can().redo();
  const inList = editor.isActive("listItem");
  $<HTMLButtonElement>('[data-cmd="indent"]').disabled = !inList;
  $<HTMLButtonElement>('[data-cmd="outdent"]').disabled = !inList;
  showLanguage();
  const style = currentStyle();
  document.querySelectorAll<HTMLElement>("[data-style]").forEach((b) => b.classList.toggle("active", b.dataset.style === style));

  // The Table tab appears while the cursor is in a table, as in Word.
  const attrs = tableFigureAttrs(editor);
  const tableTab = $<HTMLButtonElement>('.tab[data-tab="table"]');
  if (!attrs && tableTab.classList.contains("active")) selectTab("home");
  tableTab.hidden = !attrs;
  if (attrs) {
    document.querySelectorAll<HTMLSelectElement>("[data-table-attr]").forEach((sel) => {
      const value = attrs[sel.dataset.tableAttr!] ?? sel.options[0]?.value ?? "";
      if (sel.dataset.tableAttr === "width") return fillWidths(sel, TABLE_WIDTHS, value);
      // A setting made in Table → Design that isn't one of the choices here.
      sel.querySelector("[data-own]")?.remove();
      if (![...sel.options].some((o) => o.value === value)) {
        const own = new Option(sel.dataset.tableAttr === "fontSize" ? `${value} pt` : "Custom", value);
        own.dataset.own = "";
        sel.append(own);
      }
      sel.value = value;
    });
    $<HTMLButtonElement>('[data-cmd="mergeCells"]').disabled = !editor.can().mergeCells();
    $('[data-cmd="rowLine"]').classList.toggle("active", !!rowLine(editor.state));
  }
}

function applyStyle(style: string) {
  const chain = editor.chain().focus();
  if (style !== "quote" && editor.isActive("blockquote")) chain.lift("blockquote");
  if (style === "paragraph") chain.setParagraph();
  else if (style === "title") chain.setTitle();
  else if (style === "quote") chain.setParagraph().setBlockquote();
  else chain.setHeading({ level: Number(style.slice(1)) as 1 | 2 | 3 | 4 });
  chain.run();
}

document.querySelectorAll<HTMLButtonElement>("[data-cmd]").forEach((btn) => {
  // Keep the text selection when a ribbon button is clicked.
  btn.addEventListener("mousedown", (e) => e.preventDefault());
  btn.addEventListener("click", () => commands[btn.dataset.cmd!]?.());
});
document.querySelectorAll<HTMLButtonElement>("[data-style]").forEach((btn) => {
  btn.addEventListener("mousedown", (e) => e.preventDefault());
  btn.addEventListener("click", () => applyStyle(btn.dataset.style!));
});
document.querySelectorAll<HTMLSelectElement>("[data-table-attr]").forEach((sel) => {
  const set = (value: string) => editor.chain().focus().setTableFigureAttr(sel.dataset.tableAttr!, value).run();
  sel.addEventListener("change", () => {
    if (sel.value !== OTHER) return set(sel.value);
    const now = tableFigureAttrs(editor)?.width ?? "";
    fillWidths(sel, TABLE_WIDTHS, now);
    // A share is stored without its %.
    sizeDialog("Table size", now, "A table wider than the text is made to fit.", (w) => set(w.replace("%", "")));
  });
});

document.querySelectorAll<HTMLButtonElement>(".ribbon-tabs .tab[data-tab]").forEach((tab) => {
  tab.addEventListener("click", () => selectTab(tab.dataset.tab!));
});

document.querySelectorAll<HTMLButtonElement>("[data-view]").forEach((btn) => {
  btn.addEventListener("click", () => setView(btn.dataset.view!));
});
$("#btn-preview").addEventListener("click", () => setView(previewVisible ? "editor" : "split"));

// Close the table picker when clicking elsewhere.
document.addEventListener("mousedown", (e) => {
  if (!tablePicker.hidden && !(e.target as HTMLElement).closest(".table-insert")) tablePicker.hidden = true;
});

// ---- Table colours and column widths ----

{
  let fillScope: "cell" | "row" | "column" = "cell";
  const fillBtn = $<HTMLButtonElement>("#tbl-fill");
  fillBtn.addEventListener("mousedown", (e) => e.preventDefault());
  fillBtn.addEventListener("click", () => {
    const pop = colorPicker(fillBtn, {
      none: "No fill",
      colors: FILL_COLORS,
      pick: (c) => editor.chain().focus().setCellFill(c, fillScope).run(),
    });
    // Which cells: the selection, or the whole row or column.
    const scope = document.createElement("div");
    scope.className = "fmt-scope";
    for (const [v, t] of [["cell", "Cells"], ["row", "Row"], ["column", "Column"]] as const) {
      const b = Object.assign(document.createElement("button"), { textContent: t, className: v === fillScope ? "on" : "" });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        fillScope = v;
        scope.querySelectorAll("button").forEach((x) => x.classList.toggle("on", x === b));
      };
      scope.append(b);
    }
    pop.prepend(scope);
  });

  const pct = $<HTMLInputElement>("#tbl-col-pct");
  pct.addEventListener("change", () => {
    const v = Number(pct.value);
    if (pct.value.trim() && Number.isFinite(v)) editor.chain().focus().setColumnPercent(v).run();
  });
  pct.addEventListener("keydown", (e) => e.key === "Enter" && pct.dispatchEvent(new Event("change")));
}

// ---- References: library, style, citations ----

const citeStyle = $<HTMLSelectElement>("#style-cite");
const bibStatus = $("#bib-status");

function showLibraryInfo(info: LibraryInfo) {
  citeStyle.replaceChildren(...info.styles.map((s) => new Option(s.label, s.name, false, s.name === info.style)));
  bibStatus.classList.toggle("error", !!info.error || info.source_status === "missing");
  if (info.error) bibStatus.textContent = info.error;
  else if (!info.present) bibStatus.textContent = "No library linked";
  else {
    const file = info.source?.split(/[\\/]/).pop() ?? "in this document";
    const where = info.source_status === "missing" ? " (original not on this PC; using the saved copy)" : "";
    bibStatus.textContent = `${info.count} references · ${file}${where}`;
  }
  bibStatus.title = info.source ?? "";
}

async function refreshReferences() {
  try {
    showLibraryInfo(await invoke<LibraryInfo>("bibliography_info"));
    referenceEntries = await invoke<BibEntry[]>("list_references");
    setReferenceEntries(referenceEntries);
  } catch (e) {
    setStatus(String(e), true);
  }
}

async function openCitationDialog() {
  await refreshReferences(); // pick up a new Zotero export
  citationDialog(editor, referenceEntries);
}

$("#btn-link-bib").addEventListener("click", async () => {
  const path = await open({
    multiple: false,
    title: "Choose the .bib file Zotero keeps updated",
    filters: [{ name: "BibTeX / BibLaTeX", extensions: ["bib"] }],
  });
  if (typeof path !== "string") return;
  try {
    showLibraryInfo(await invoke<LibraryInfo>("link_bibliography", { path }));
    await refreshReferences();
    void compileNow();
    setStatus("Reference library linked");
  } catch (e) {
    setStatus(String(e), true);
  }
});

async function setCitationStyle(style: string) {
  try {
    showLibraryInfo(await invoke<LibraryInfo>("set_citation_style", { style }));
    void compileNow();
  } catch (e) {
    setStatus(String(e), true);
  }
}
citeStyle.addEventListener("change", () => void setCitationStyle(citeStyle.value));
$("#btn-csl").addEventListener("click", async () => {
  const path = await open({ multiple: false, title: "Choose a journal style (.csl)", filters: [{ name: "Citation style", extensions: ["csl"] }] });
  if (typeof path === "string") await setCitationStyle(path);
});

// ---- Font, size and colour of selected text ----

setupFormatting(editor, { fonts: getFonts, defaults: documentText });
setupParagraph(editor, { defaults: paragraphDefaults });
setupSplitters();
setupSidePanes({ nav: () => toggleNav(false, false), library: () => library.toggle(false), comments: () => comments.togglePane(), issues: () => toggleIssues(false) });
setupZoom();

// ---- Comments ----

comments.setupComments(editor, $("#comments"), {
  changed: () => {
    scheduleFlush();
    localMetaChanged();
  },
});
setupIssues(editor, $("#issues"), setStatus);
document.addEventListener("scrift:status", (e) => setStatus((e as CustomEvent<string>).detail));

// ---- Footnotes ----

/** Writes a new footnote at the cursor, or edits the one at `pos`. */
function footnoteDialog(pos?: number) {
  if (!hasDoc) return;
  const existing = pos !== undefined ? editor.state.doc.nodeAt(pos) : null;
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal layout-dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Footnote");
  box.innerHTML = `<div class="modal-head"><strong></strong></div><textarea class="footnote-text" rows="4"></textarea>
    <div class="modal-foot"><p class="modal-note">Ctrl+Enter to finish. The number is set by Scrift.</p><div class="row-tight"></div></div>`;
  box.querySelector("strong")!.textContent = existing ? "Edit footnote" : "Insert footnote";
  const area = box.querySelector("textarea")!;
  area.value = existing?.attrs.text ?? "";
  const buttons = box.querySelector(".row-tight")!;
  const close = () => {
    backdrop.remove();
    editor.commands.focus();
  };
  const done = () => {
    const text = area.value.trim();
    backdrop.remove();
    if (existing && pos !== undefined) {
      const tr = editor.state.tr;
      if (text) tr.setNodeMarkup(pos, undefined, { ...existing.attrs, text });
      else tr.delete(pos, pos + existing.nodeSize);
      editor.view.dispatch(tr);
      editor.commands.focus();
    } else if (text) {
      editor.chain().focus().insertContent({ type: "footnote", attrs: { text } }).run();
    } else {
      editor.commands.focus();
    }
  };
  if (existing) {
    const del = Object.assign(document.createElement("button"), { textContent: "Delete footnote" });
    del.onclick = () => {
      area.value = "";
      done();
    };
    buttons.append(del);
  }
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  cancel.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: existing ? "Save" : "Insert" });
  ok.onclick = done;
  buttons.append(cancel, ok);
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") close();
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) done();
  });
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  backdrop.append(box);
  document.body.append(backdrop);
  area.focus();
}

// Double-click a signature to change it.
editor.view.dom.addEventListener("dblclick", (e) => {
  const at = signatureAt(editor, e.target as HTMLElement);
  if (at === null) return;
  e.preventDefault();
  void signatureDialog(editor, { lang: languageSelect.value, status: setStatus, pos: at });
});

setupLinkBar(editor, setStatus);

// ---- R in the report ----

setupR({
  editor,
  status: setStatus,
  filesChanged: () => {
    scheduleFlush();
    localAssetsChanged();
    if (library.visible) void library.refresh();
  },
  language: () => languageSelect.value,
});

// Double-click a citation to edit it. Listened for on the chip itself:
// the first click selects the chip and redraws it, and on Windows the
// editor's own double-click detection then misses the second click.
editor.view.dom.addEventListener("dblclick", (e) => {
  const chip = (e.target as HTMLElement).closest?.(".citation") as HTMLElement | null;
  if (!chip) return;
  e.preventDefault();
  e.stopPropagation();
  const pos = editor.view.posAtDOM(chip, 0);
  const at = [pos, pos - 1].find((p) => editor.state.doc.nodeAt(p)?.type.name === "citation");
  if (at !== undefined) editCitationAt(editor, referenceEntries, at);
});

// ---- Right-click ----
// Misspelled words get Scrift's spelling menu. Other text keeps the system
// menu (only it has spelling suggestions when the webview checks spelling; in the
// installed app it has no "Inspect"). Citations and tables get Scrift's
// own menu, and the ribbon, panes and preview get none.

function contextMenu(x: number, y: number, items: ([string, () => void, boolean?] | "-" | { note: string })[]) {
  document.querySelectorAll(".ctx-menu").forEach((m) => m.remove());
  const menu = document.createElement("div");
  menu.className = "ctx-menu fmt-pop";
  menu.setAttribute("role", "menu");
  for (const item of items) {
    if (item === "-") {
      menu.append(Object.assign(document.createElement("div"), { className: "ctx-sep" }));
      continue;
    }
    if ("note" in item) {
      menu.append(Object.assign(document.createElement("div"), { className: "ctx-note", textContent: item.note }));
      continue;
    }
    const [label, run, disabled] = item;
    const b = Object.assign(document.createElement("button"), { className: "fmt-size menu-item", textContent: label, disabled: !!disabled });
    b.setAttribute("role", "menuitem");
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => {
      close();
      run();
    };
    menu.append(b);
  }
  document.body.append(menu);
  const r = menu.getBoundingClientRect();
  menu.style.left = `${Math.min(x, window.innerWidth - r.width - 8)}px`;
  menu.style.top = `${Math.min(y, window.innerHeight - r.height - 8)}px`;
  const away = (e: Event) => !menu.contains(e.target as Node) && close();
  const key = (e: KeyboardEvent) => e.key === "Escape" && close();
  function close() {
    menu.remove();
    document.removeEventListener("mousedown", away, true);
    document.removeEventListener("keydown", key, true);
    window.removeEventListener("blur", close);
  }
  setTimeout(() => {
    document.addEventListener("mousedown", away, true);
    document.addEventListener("keydown", key, true);
    window.addEventListener("blur", close);
  });
}

const clip = {
  copy: () => document.execCommand("copy"),
  cut: () => document.execCommand("cut"),
  paste: async () => {
    try {
      const text = await navigator.clipboard.readText();
      editor.chain().focus().insertContent(text).run();
    } catch {
      setStatus("Paste with Ctrl+V");
    }
  },
};

document.addEventListener("contextmenu", (e) => {
  const target = e.target as HTMLElement;
  // Text boxes keep the system menu (cut, copy, paste).
  if (target.closest("input, textarea, [contenteditable='true']:not(.tiptap)")) return;
  if (!target.closest(".tiptap")) {
    e.preventDefault();
    return;
  }
  // An abbreviation used before it is explained.
  const abbr = target.closest(".abbreviation-issue") ? abbreviationIssueAt(editor, editor.view.posAtCoords({ left: e.clientX, top: e.clientY })?.pos ?? -1) : null;
  if (abbr) {
    e.preventDefault();
    contextMenu(e.clientX, e.clientY, [
      { note: abbr.message },
      ...(abbr.fixable ? abbr.suggestions : []).map((s): [string, () => void] => [`Write “${s}”`, () => applyFix(editor, abbr, s)]),
      ["Explain it…", () => abbreviationsDialog(editor, abbr.short)],
      ["Ignore in this document", () => void ignoreAbbreviation(abbr.short)],
      "-",
      ["Cut", clip.cut, editor.state.selection.empty],
      ["Copy", clip.copy, editor.state.selection.empty],
      ["Paste", () => void clip.paste()],
    ]);
    return;
  }
  // A misspelled word: suggestions in its language.
  const miss = target.closest(".spell-error") ? misspellingAt(editor, editor.view.posAtCoords({ left: e.clientX, top: e.clientY })?.pos ?? -1) : null;
  if (miss) {
    e.preventDefault();
    const { from, to, word, lang } = miss;
    void suggestions(word, lang).then((list) => {
      const fix = (s: string) => () =>
        editor
          .chain()
          .focus()
          .command(({ tr }) => {
            tr.insertText(s, from, to);
            return true;
          })
          .run();
      contextMenu(e.clientX, e.clientY, [
        ...(miss.other ? [{ note: misspellingMessage(miss) }] : []),
        ...(list.length ? list.map((s): [string, () => void] => [s, fix(s)]) : [["No suggestions", () => {}, true] as [string, () => void, boolean]]),
        "-",
        ["Add to dictionary", () => void changeDictionary(word).then(() => setStatus(`“${word}” is in your dictionary.`)).catch((err) => setStatus(String(err), true))],
        ["Ignore in this document", () => ignoreWord(word)],
        "-",
        ["Cut", clip.cut, editor.state.selection.empty],
        ["Copy", clip.copy, editor.state.selection.empty],
        ["Paste", () => void clip.paste()],
      ]);
    });
    return;
  }
  // A grammar or style problem: what is wrong, and the suggested fixes.
  const issue = target.closest(".grammar-issue, .style-issue")
    ? grammarIssueAt(editor, editor.view.posAtCoords({ left: e.clientX, top: e.clientY })?.pos ?? -1)
    : null;
  if (issue) {
    e.preventDefault();
    const fixes = issue.fixable ? issue.suggestions.slice(0, 5) : [];
    contextMenu(e.clientX, e.clientY, [
      { note: issue.message },
      ...fixes.map((s): [string, () => void] => [s === "" ? `Remove “${issue.text.trim()}”` : s, () => applyFix(editor, issue, s)]),
      "-",
      ["Ignore", () => ignoreIssue(issue)],
      ["Ignore rule", () => ignoreRule(issue.rule)],
      "-",
      ["Cut", clip.cut, editor.state.selection.empty],
      ["Copy", clip.copy, editor.state.selection.empty],
      ["Paste", () => void clip.paste()],
    ]);
    return;
  }
  const chip = target.closest(".citation") as HTMLElement | null;
  if (chip) {
    e.preventDefault();
    const pos = editor.view.posAtDOM(chip, 0);
    const at = [pos, pos - 1].find((p) => editor.state.doc.nodeAt(p)?.type.name === "citation");
    if (at === undefined) return;
    contextMenu(e.clientX, e.clientY, [
      ["Edit citation", () => editCitationAt(editor, referenceEntries, at)],
      ["Delete citation", () => editor.chain().focus().deleteRange({ from: at, to: at + 1 }).run()],
    ]);
    return;
  }
  // A figure (picture, drawing or panels): its tools and Save figure as.
  const card = target.closest(".figure-card") as HTMLElement | null;
  if (card && !target.closest("figcaption")) {
    e.preventDefault();
    const pos = editor.view.posAtDOM(card, 0);
    const at = [pos, pos - 1].find((p) => editor.state.doc.nodeAt(p)?.type.name === "figure");
    if (at === undefined) return;
    const fig = editor.state.doc.nodeAt(at)!;
    editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, at)));
    const items: ([string, () => void, boolean?] | "-")[] = [["Save figure as…", () => saveFigureDialog(editor, at, { file: currentFile, status: setStatus })], "-"];
    if (fig.attrs.panels) items.push(["Edit panels", () => void panelComposer(editor, { status: setStatus, pos: at })]);
    else if (fig.attrs.drawing) items.push(["Edit drawing", () => openDrawingEditor(fig.attrs.drawing, (json) => {
      const now = editor.state.doc.nodeAt(at);
      if (now?.type.name === "figure") editor.view.dispatch(editor.state.tr.setNodeMarkup(at, undefined, { ...now.attrs, drawing: json }));
    })]);
    else if (fig.attrs.src) items.push(["Show in image library", () => void library.reveal(fig.attrs.src)]);
    items.push(["Cross-reference to it…", () => crossRefDialog(editor)], "-", ["Cut", clip.cut], ["Copy", clip.copy], ["Delete figure", () => editor.chain().focus().deleteRange({ from: at, to: at + fig.nodeSize }).run()]);
    contextMenu(e.clientX, e.clientY, items);
    return;
  }
  // Where the supplement or the appendices start.
  const part = partAt(editor, target);
  if (part !== null) {
    e.preventDefault();
    selectPart(editor, part);
    contextMenu(e.clientX, e.clientY, [
      ["Change…", () => partDialog(editor, { pos: part })],
      ["Remove", () => editor.chain().focus().deleteRange({ from: part, to: part + 1 }).run()],
    ]);
    return;
  }
  // A signature: change or delete it.
  const sig = target.closest(".signature-card") as HTMLElement | null;
  if (sig) {
    e.preventDefault();
    const at = signatureAt(editor, target);
    if (at === null) return;
    contextMenu(e.clientX, e.clientY, [
      ["Change signature…", () => void signatureDialog(editor, { lang: languageSelect.value, status: setStatus, pos: at })],
      ["Delete signature", () => editor.chain().focus().deleteRange({ from: at, to: at + 1 }).run()],
    ]);
    return;
  }
  // A link: edit, open or remove it.
  if (target.closest("a[href]") && !target.closest("td, th")) {
    e.preventDefault();
    const hit = editor.view.posAtCoords({ left: e.clientX, top: e.clientY });
    if (hit && editor.state.selection.empty) editor.chain().setTextSelection(hit.pos).run();
    contextMenu(e.clientX, e.clientY, [
      ["Edit link…", () => linkDialog(editor, setStatus)],
      ["Remove link", () => editor.chain().focus().extendMarkRange("link").unsetLink().run()],
      "-",
      ["Cut", clip.cut, editor.state.selection.empty],
      ["Copy", clip.copy, editor.state.selection.empty],
      ["Paste", () => void clip.paste()],
    ]);
    return;
  }
  // Inside a text box (not on a misspelling or a table): its style.
  const boxAt = target.closest(".text-box-wrap") ? textBoxAt(editor) : null;
  if (boxAt !== null && !target.closest("td, th, ins[data-change], del[data-change]")) {
    e.preventDefault();
    const hit = editor.view.posAtCoords({ left: e.clientX, top: e.clientY });
    if (hit && editor.state.selection.empty) editor.chain().setTextSelection(hit.pos).run();
    const pos = textBoxAt(editor) ?? boxAt;
    const has = !editor.state.selection.empty;
    contextMenu(e.clientX, e.clientY, [
      ["Cut", clip.cut, !has],
      ["Copy", clip.copy, !has],
      ["Paste", () => void clip.paste()],
      "-",
      ["Link…", () => linkDialog(editor, setStatus)],
      ["Box style…", () => textBoxDialog(editor, pos)],
      ["Delete text box", () => {
        const n = editor.state.doc.nodeAt(pos);
        if (n) editor.chain().focus().deleteRange({ from: pos, to: pos + n.nodeSize }).run();
      }],
    ]);
    return;
  }
  // Inside a tracked change: accept or reject it.
  const change = target.closest("ins[data-change], del[data-change]") as HTMLElement | null;
  if (change && !target.closest("td, th")) {
    e.preventDefault();
    const hit = editor.view.posAtCoords({ left: e.clientX, top: e.clientY });
    if (hit && editor.state.selection.empty) editor.chain().setTextSelection(hit.pos).run();
    const what = change.dataset.change === "insertion" ? "insertion" : "deletion";
    contextMenu(e.clientX, e.clientY, [
      [`Accept ${what}`, commands.acceptChange],
      [`Reject ${what}`, commands.rejectChange],
      "-",
      ["Next change", commands.nextChange],
    ]);
    return;
  }
  if (target.closest("td, th")) {
    e.preventDefault();
    // The cell under the pointer gets the cursor, unless cells are selected.
    const hit = editor.view.posAtCoords({ left: e.clientX, top: e.clientY });
    if (hit && editor.state.selection.empty) editor.chain().setTextSelection(hit.pos).run();
    const has = !editor.state.selection.empty;
    contextMenu(e.clientX, e.clientY, [
      ["Cut", clip.cut, !has],
      ["Copy", clip.copy, !has],
      ["Paste", () => void clip.paste()],
      "-",
      ["Insert row above", commands.addRowBefore],
      ["Insert row below", commands.addRowAfter],
      ["Insert column left", commands.addColumnBefore],
      ["Insert column right", commands.addColumnAfter],
      "-",
      ["Delete row", commands.deleteRow],
      ["Delete column", commands.deleteColumn],
      ["Merge cells", commands.mergeCells, !editor.can().mergeCells()],
      ["Split cell…", commands.splitCell],
      [rowLine(editor.state) ? "Remove line below row" : "Line below row", commands.rowLine],
      "-",
      ["Table design", commands.tableDesign],
      ["Save table as…", () => {
        const t = findTableFigure(editor.state);
        if (t) saveTableDialog(editor, t.pos, { file: currentFile, status: setStatus });
      }],
      ["Delete table", commands.deleteTable],
    ]);
  }
});

editor.view.dom.addEventListener("click", (e) => {
  const math = (e.target as HTMLElement).closest?.(".math-inline, .math-block") as HTMLElement | null;
  if (math) {
    const pos = editor.view.posAtDOM(math, 0);
    const at = [pos, pos - 1].find((p) => /^math/.test(editor.state.doc.nodeAt(p)?.type.name ?? ""));
    if (at !== undefined) equationDialog(editor, at);
    return;
  }
  const sup = (e.target as HTMLElement).closest?.("sup.footnote");
  if (!sup) return;
  const pos = editor.view.posAtDOM(sup, 0);
  const node = editor.state.doc.nodeAt(pos);
  footnoteDialog(node?.type.name === "footnote" ? pos : pos - 1);
});

// ---- List styles and the Layout tab ----

const BULLETS: [string, string][] = [
  ["", "•  Bullet"],
  ["dash", "–  Dash"],
  ["circle", "◦  Circle"],
  ["square", "▪  Square"],
  ["arrow", "‣  Arrow"],
];
const NUMBER_STYLES: [string, string][] = [
  ["", "1.  2.  3."],
  ["1)", "1)  2)  3)"],
  ["a)", "a)  b)  c)"],
  ["a.", "a.  b.  c."],
  ["i.", "i.  ii.  iii."],
  ["A.", "A.  B.  C."],
  ["I.", "I.  II.  III."],
];

/** Picking a bullet or number style makes the paragraph a list if needed. */
function setListStyle(kind: "bulletList" | "orderedList", attr: string, value: string) {
  const chain = editor.chain().focus();
  if (!editor.isActive(kind)) (kind === "bulletList" ? chain.toggleBulletList() : chain.toggleOrderedList());
  chain.updateAttributes(kind, { [attr]: value || null }).run();
}

/** Home → the arrow next to the bullet or numbering button: the styles, then List settings at the bottom (as in Word). */
function listMenu(anchor: HTMLButtonElement, kind: "bulletList" | "orderedList", attr: string, head: string, items: [string, string][]) {
  anchor.addEventListener("mousedown", (e) => e.preventDefault());
  anchor.addEventListener("click", () => {
    if (!hasDoc) return;
    const current = (editor.isActive(kind) && editor.getAttributes(kind)[attr]) || "";
    const { pop, close } = popover(anchor, "fmt-menu list-menu");
    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: head }));
    for (const [v, label] of items) {
      const b = Object.assign(document.createElement("button"), {
        className: "fmt-size menu-item" + (editor.isActive(kind) && v === current ? " on" : ""),
        textContent: label,
      });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        close();
        setListStyle(kind, attr, v);
      };
      pop.append(b);
    }
    pop.append(Object.assign(document.createElement("div"), { className: "menu-sep" }));
    const settings = Object.assign(document.createElement("button"), {
      className: "fmt-size menu-item",
      textContent: "List settings…",
      title: "Space between list items, around lists, indent and the gap after the bullet",
    });
    settings.onclick = () => {
      close();
      listsDialog();
    };
    pop.append(settings);
  });
}
listMenu($<HTMLButtonElement>("#btn-list-marker"), "bulletList", "marker", "Bullet shape", BULLETS);
listMenu($<HTMLButtonElement>("#btn-list-numbering"), "orderedList", "numbering", "Numbering style", NUMBER_STYLES);

setupLayout({
  sectionColumns: () => sectionColumnsDialog(editor),
  changed: async () => {
    scheduleFlush();
    localMetaChanged();
    await compileNow();
  },
  status: (text, action) => {
    statusEl.className = "";
    if (!action) {
      statusEl.textContent = text;
      return;
    }
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: action.label });
    b.onclick = () => {
      action.run();
      statusEl.textContent = "";
    };
    statusEl.replaceChildren(`${text} `, b);
  },
});

// ---- Word count, navigation pane, theme ----

let excluded = new Set<Kind>();
let sideTimer: number | undefined;

function updateCounts() {
  if (!hasDoc) return;
  const r = countDocument(editor.state.doc, excluded, refName);
  wordsEl.textContent = statusLabel(r);
}

function openCount() {
  if (!hasDoc) return;
  countDialog(
    editor,
    () => excluded,
    async (s) => {
      excluded = s;
      await saveExcluded(s).catch((e) => setStatus(String(e), true));
      scheduleFlush();
    },
    refName,
    () => {
      updateCounts();
      updateNav();
    },
  );
}
wordsEl.addEventListener("click", openCount);

const DOCUMENT_LANGUAGES: [string, English, string][] = [
  ["en", "gb", "English (British)"],
  ["en", "us", "English (American)"],
  ["en", "", "English (either)"],
  ["da", "", "Dansk"],
];

type MenuItems = Parameters<typeof contextMenu>[2];

const documentLanguage = () => (languageSelect.value === "da" ? "da" : "en") as Lang;

/** The languages for the section with the cursor, and for the paragraph or the selection. */
function partLanguageItems(): MenuItems {
  const doc = documentLanguage();
  const choices = (scope: Scope): MenuItems => {
    const now = rangeLanguage(editor, scope, doc);
    return LANGUAGES.map(([lang, name]): [string, () => void] => [
      `${now === lang ? "✓" : "\u2003"} ${name}`,
      () => {
        setLanguage(editor, scope, lang, doc);
        editor.commands.focus();
        setStatus(`${scope.name}: ${name}. Spelling, hyphenation and words such as “${lang === "da" ? "Figur" : "Figure"}” follow.`);
      },
    ]);
  };
  const section = sectionScope(editor);
  const selection = selectionScope(editor);
  return [
    ...(section ? [{ note: `This section: “${section.name}”` }, ...choices({ ...section, name: `“${section.name}”` })] : []),
    { note: selection.name },
    ...choices(selection),
  ];
}

langStatusEl.addEventListener("click", () => {
  if (!hasDoc) return;
  const r = langStatusEl.getBoundingClientRect();
  contextMenu(r.left, r.top, [
    { note: "The document" },
    ...DOCUMENT_LANGUAGES.map(([lang, side, name]): [string, () => void] => {
      const now = lang === languageSelect.value && (lang === "da" || side === english());
      return [
        `${now ? "✓" : "\u2003"} ${name}`,
        () => {
          if (lang === "en") setEnglish(side);
          if (lang === languageSelect.value) return;
          languageSelect.value = lang;
          languageSelect.dispatchEvent(new Event("change"));
        },
      ];
    }),
    ...(cvMode ? [] : partLanguageItems()),
  ]);
});

/** The status bar shows the language at the cursor. */
function showLanguage() {
  const doc = documentLanguage();
  const here = hasDoc && !cvMode ? languageAtCursor(editor, doc) : doc;
  const name = here === "da" ? "Dansk" : { gb: "English (UK)", us: "English (US)", "": "English" }[english()];
  langStatusEl.textContent = here === doc ? name : `${name} (this part)`;
}

/** Counts and the navigation pane follow edits, at a relaxed pace. */
function scheduleSideUpdates() {
  window.clearTimeout(sideTimer);
  sideTimer = window.setTimeout(() => {
    updateCounts();
    updateNav();
  }, 250);
}

const navPane = $("#nav");
const navList = $("#nav-list");

/** Sections folded in the navigation pane, by heading label. */
const folded = new Set<string>();

function updateNav() {
  if (navPane.hidden || !hasDoc) return;
  const headings = targets(editor.state.doc).filter((t) => t.kind === "heading");
  if (!headings.length) {
    navList.innerHTML = `<p class="nav-empty">Your headings appear here. Click one to go to it.</p>`;
    return;
  }
  const levels = headings.map((t) => editor.state.doc.nodeAt(t.pos)?.attrs.level ?? 1);
  const rows: HTMLElement[] = [];
  let skipLevel: number | null = null; // inside a section left out of the count
  let foldLevel: number | null = null; // inside a folded section
  headings.forEach((t, i) => {
    const level = levels[i];
    const node = editor.state.doc.nodeAt(t.pos);
    if (skipLevel !== null && level <= skipLevel) skipLevel = null;
    const marked = Boolean(node?.attrs.noCount) && skipLevel === null;
    if (marked) skipLevel = level;
    if (foldLevel !== null && level <= foldLevel) foldLevel = null;
    if (foldLevel !== null) return;
    const hasChildren = i + 1 < headings.length && levels[i + 1] > level;
    const key = t.label ?? `pos:${t.pos}`;
    const isFolded = hasChildren && folded.has(key);
    if (isFolded) foldLevel = level;

    const row = document.createElement("div");
    row.className = `nav-item level-${level}` + (skipLevel !== null ? " not-counted" : "");
    row.style.paddingLeft = `${4 + (level - 1) * 12}px`;
    row.dataset.pos = String(t.pos);
    row.title = t.text + (skipLevel !== null ? " (not counted)" : "");

    const fold = document.createElement("button");
    fold.className = "nav-fold";
    fold.tabIndex = -1;
    if (hasChildren) {
      fold.textContent = isFolded ? "▸" : "▾";
      fold.title = isFolded ? "Show subheadings" : "Hide subheadings";
      fold.onclick = (e) => {
        e.stopPropagation();
        if (folded.has(key)) folded.delete(key);
        else folded.add(key);
        updateNav();
      };
    } else {
      fold.disabled = true;
    }
    const num = Object.assign(document.createElement("span"), { className: "nav-num", textContent: t.number });
    const text = Object.assign(document.createElement("span"), { className: "nav-text", textContent: t.text || "(empty heading)" });
    row.append(fold, num, text);
    if (marked) row.append(Object.assign(document.createElement("span"), { className: "nav-tag", textContent: "not counted" }));
    row.onclick = () => {
      editor.chain().focus().setTextSelection(t.pos + 1).run();
      const dom = editor.view.nodeDOM(t.pos) as HTMLElement | null;
      dom?.scrollIntoView({ block: "start", behavior: "smooth" });
    };
    rows.push(row);
  });
  navList.replaceChildren(...rows);
  markCurrentHeading();
}

/** Highlights the heading of the section the cursor is in. */
function markCurrentHeading() {
  if (navPane.hidden) return;
  const cursor = editor.state.selection.from;
  let current = -1;
  navList.querySelectorAll<HTMLElement>(".nav-item").forEach((b) => {
    const pos = Number(b.dataset.pos);
    if (pos <= cursor) current = pos;
  });
  navList.querySelectorAll<HTMLElement>(".nav-item").forEach((b) => b.classList.toggle("current", Number(b.dataset.pos) === current));
}

/** Shows or hides the navigation pane (`keep`: also the next time Scrift starts). */
function toggleNav(show = navPane.hidden, keep = true) {
  navPane.hidden = !show;
  $("#btn-nav").classList.toggle("active", show);
  try {
    if (keep) localStorage.setItem("scrift-nav", show ? "1" : "0");
  } catch {}
  if (show) updateNav();
}
try {
  if (localStorage.getItem("scrift-nav") === "0") toggleNav(false);
} catch {}

// Appearance: light, dark or follow Windows, and the app's colour (appearance.ts).
const systemDark = window.matchMedia("(prefers-color-scheme: dark)");
let closeAppearance: (() => void) | null = null;
$("#btn-theme").addEventListener("click", () => {
  if (closeAppearance && document.querySelector(".appearance-pop")) {
    closeAppearance();
    closeAppearance = null;
    return;
  }
  closeAppearance = appearanceMenu($("#btn-theme"));
});
systemDark.addEventListener("change", () => applyAppearance());
$("#nav-close").addEventListener("click", () => toggleNav(false));
document.addEventListener("scrift:layout", () => {
  if (!hasDoc) return;
  updateNumbering(editor);
  updateNav();
});

// Other windows switch too when the theme is changed in one of them.
window.addEventListener("storage", (e) => {
  if (e.key === "scrift-theme" || e.key === "scrift-accent") applyAppearance();
  if (e.key === "scrift-nav") toggleNav(e.newValue !== "0");
});
applyAppearance();
macShortcutLabels();

// ---- Review: language and spell check ----

languageSelect.addEventListener("change", async () => {
  const language = languageSelect.value;
  try {
    await invoke("set_language", { language });
    configureSpelling({ language });
    configureGrammar({ language });
    configureAbbreviations({ language });
    applyEditorAttributes(language);
    setReferenceLanguage(language);
    showLanguage();
    updateNumbering(editor);
    void compileNow();
    setStatus(language === "da" ? "Dokumentsprog: dansk" : "Document language: English");
  } catch (e) {
    setStatus(String(e), true);
  }
});

$("#btn-spell").addEventListener("click", () => {
  spellcheck = !spellcheck;
  $("#btn-spell").classList.toggle("active", spellcheck);
  // Only on or off: the language stays the document's.
  configureSpelling({ enabled: spellcheck });
  applyEditorAttributes(languageSelect.value);
});

// British or American English (proofing.ts), kept with the document.
englishSelect.addEventListener("change", () => {
  setEnglish(englishSelect.value as English);
  setStatus(englishSelect.value ? `This document is in ${englishSelect.selectedOptions[0].text} English` : "British and American spelling are both right; Scrift tells you when they are mixed");
});
onProofingChange(() => {
  englishSelect.value = english();
  if (hasDoc) showLanguage();
});
setupProofing({
  saved: () => {
    scheduleFlush();
    localMetaChanged();
  },
  failed: (e) => setStatus(e, true),
});

// Grammar and style (grammar.ts): on or off, and which checker, in the settings.
const grammarButton = $("#btn-grammar");
const showGrammar = () => grammarButton.classList.toggle("active", grammarEnabled());
onGrammarChange(showGrammar);
onGrammarNotice((text, error) => setStatus(text, error));
showGrammar();
grammarButton.addEventListener("click", () => {
  setGrammarEnabled(!grammarEnabled());
  setStatus(grammarEnabled() ? "Grammar and style checking on" : "Grammar and style checking off");
});

// ---- Figures ----

async function insertFigureFromPath(path: string) {
  try {
    const fig = await invoke<ImportedFigure>("import_figure", { path });
    localAssetsChanged();
    editor.chain().focus().insertFigure(fig).run();
    setStatus("Figure inserted. Write its caption in the box.");
    if (library.visible) void library.refresh();
  } catch (e) {
    setStatus(String(e), true);
  }
}

setFrontContext({
  get lang() {
    return languageSelect.value || "en";
  },
  pickPicture: async (title) => {
    const path = await open({ multiple: false, directory: false, title, filters: [{ name: "Pictures", extensions: IMAGE_TYPES }] });
    if (typeof path !== "string") return null;
    try {
      const fig = await invoke<ImportedFigure>("import_figure", { path });
      localAssetsChanged();
      return fig.src;
    } catch (e) {
      setStatus(String(e), true);
      return null;
    }
  },
});

/** Insert → Front page: opens the front page, or makes one at the start. */
function insertFrontPage() {
  if (!hasDoc) return;
  let found: { pos: number; node: import("@tiptap/pm/model").Node } | null = null;
  editor.state.doc.forEach((node, pos) => {
    if (!found && node.type.name === "frontPage") found = { pos, node };
  });
  if (found) {
    const { pos, node } = found as { pos: number; node: import("@tiptap/pm/model").Node };
    editor.chain().setNodeSelection(pos).scrollIntoView().run();
    openFrontPageEditor(
      { template: node.attrs.template, fields: parseFields(node.attrs.fields) },
      (template, fields) => editor.chain().command(({ tr }) => (tr.setNodeMarkup(pos, undefined, { template, fields }), true)).run(),
      () => editor.chain().command(({ tr }) => (tr.delete(pos, pos + node.nodeSize), true)).run(),
    );
    return;
  }
  // The document's title, if it has one, moves onto the front page.
  let titleAt: { pos: number; size: number; text: string } | null = null;
  editor.state.doc.forEach((node, pos) => {
    if (!titleAt && node.type.name === "title" && node.textContent.trim()) titleAt = { pos, size: node.nodeSize, text: node.textContent.trim() };
  });
  const t = titleAt as { pos: number; size: number; text: string } | null;
  openFrontPageEditor(
    null,
    (template, fields) => {
      editor
        .chain()
        .focus()
        .command(({ tr }) => {
          if (t) tr.delete(t.pos, t.pos + t.size);
          tr.insert(0, editor.schema.nodes.frontPage.create({ template, fields }));
          return true;
        })
        .run();
      setStatus(t ? "Front page added. The document's title moved onto it; Undo puts it back." : "Front page added at the start of the document.");
    },
    undefined,
    t ? { title: t.text } : undefined,
  );
}

/** Insert → Drawing: a flowchart or diagram drawn in Scrift. */
function insertDrawing() {
  if (!hasDoc) return;
  const at = editor.state.selection.from;
  openDrawingEditor(null, (json) => {
    const taken = new Set<string>();
    editor.state.doc.descendants((n) => {
      if (n.attrs?.label) taken.add(n.attrs.label);
    });
    let k = 1;
    while (taken.has(`fig:drawing-${k}`)) k++;
    editor.chain().focus().setTextSelection(Math.min(at, editor.state.doc.content.size)).insertFigure({ src: "", label: `fig:drawing-${k}`, drawing: json }).run();
    setStatus("Drawing inserted. Write its caption in the box.");
  });
}

async function pickFigure() {
  const path = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Figures", extensions: IMAGE_TYPES }],
  });
  if (typeof path === "string") await insertFigureFromPath(path);
}

// ---- Export ----

function actionButton(label: string, command: string, path: string) {
  return Object.assign(document.createElement("button"), {
    textContent: label,
    onclick: () => invoke(command, { path }).catch((e) => setStatus(String(e), true)),
  });
}

/** What Export makes: a PDF, a PDF/A for archiving, or a Word copy. */
type ExportKind = "pdf" | "pdfa" | "docx";

/** Asks where to save the export. Returns null if the user cancels. */
async function askExportPath(kind: ExportKind): Promise<string | null> {
  const base = exportSuggestion.replace(/\.(pdf|docx)$/i, "");
  const filter = {
    pdf: { name: "PDF document", extensions: ["pdf"] },
    pdfa: { name: "PDF/A document, for archiving", extensions: ["pdf"] },
    docx: { name: "Word document (editable copy)", extensions: ["docx"] },
  }[kind];
  const path = await save({
    title: { pdf: "Export as PDF", pdfa: "Export as PDF/A", docx: "Export as Word document" }[kind],
    defaultPath: base ? `${base}.${kind === "docx" ? "docx" : "pdf"}` : undefined,
    filters: [filter],
  });
  return path ?? null;
}

/** The Export menu under its button (also F12). */
function exportMenu() {
  if (!hasDoc) return;
  const r = $("#btn-export").getBoundingClientRect();
  const items: [string, () => void][] = [
    ["PDF to Downloads", () => void exportPdf(false)],
    ["PDF, choose where…", () => void exportPdf(true, "pdf")],
    ["PDF/A for archiving…", () => void exportPdf(true, "pdfa")],
  ];
  // A CV is a PDF only.
  if (!cvMode) items.push(["Word document…", () => void exportPdf(true, "docx")]);
  contextMenu(r.right - 210, r.bottom + 4, items);
}

let noticeTimer = 0;

/** A message under the Export button: what happened, and what to do next. */
function showNotice(text: string, actions: HTMLElement[] = [], isError = false) {
  document.querySelector(".notice")?.remove();
  window.clearTimeout(noticeTimer);
  const box = document.createElement("div");
  box.className = `notice${isError ? " is-error" : ""}`;
  box.setAttribute("role", isError ? "alert" : "status");
  const close = () => box.remove();
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close", onclick: close });
  x.setAttribute("aria-label", "Close");
  const message = Object.assign(document.createElement("p"), { textContent: text });
  box.append(message, x);
  if (actions.length) {
    const row = Object.assign(document.createElement("div"), { className: "notice-actions" });
    row.append(...actions);
    box.append(row);
  }
  box.style.top = `${$(".ribbon-tabs").getBoundingClientRect().bottom + 8}px`;
  document.body.append(box);
  // Goes away by itself, unless it is an error or the pointer is on it.
  const later = () => {
    if (!isError) noticeTimer = window.setTimeout(close, 12000);
  };
  box.addEventListener("mouseenter", () => window.clearTimeout(noticeTimer));
  box.addEventListener("mouseleave", later);
  later();
}

/**
 * Exports the document: as a PDF in Downloads, named after the document
 * (replacing the previous export), or under a name and folder it asks for.
 */
async function exportPdf(chooseLocation = false, kind: ExportKind = "pdf") {
  if (!hasDoc) return;
  if (!(await checkBeforeExport())) return;
  await compileNow(); // make sure the PDF matches what is on screen
  try {
    let path: string | null = null;
    if (chooseLocation) {
      path = await askExportPath(kind);
      if (!path) return;
    }
    const word = kind === "docx" || (path?.toLowerCase().endsWith(".docx") ?? false);
    if (kind === "pdfa") setStatus("Making the PDF/A…");
    const result = word
      ? await inTurn(() => invoke<ExportResult>("export_word", { doc: editor.getJSON(), path }))
      : await inTurn(() => invoke<ExportResult>("export_pdf", { path, archival: kind === "pdfa" }));
    if (chooseLocation && !word) exportSuggestion = result.path;
    const name = result.path.split(/[\\/]/).pop();
    const done = chooseLocation ? `Saved ${name}${kind === "pdfa" ? " (PDF/A)" : ""}` : `Saved ${name} in Downloads`;
    setStatus(done);
    const openIt = actionButton(word ? "Open in Word" : "Open PDF", "open_file", result.path);
    openIt.className = "primary";
    showNotice(done, [openIt, actionButton("Show in folder", "show_in_folder", result.path)]);
  } catch (e) {
    setStatus(String(e), true);
    showNotice(`Nothing was exported. ${e}`, [], true);
  }
}

// ---- CVs: the form instead of the page, and the CV ribbon tab ----

let cvMode = false;

/** Undo or redo in a CV: the form is drawn again, and the box being typed in keeps the cursor. */
function cvUndo(what: "undo" | "redo") {
  const boxes = () => [...document.querySelectorAll<HTMLElement>("#cv-pane input, #cv-pane textarea, #cv-pane select")];
  const at = boxes().indexOf(document.activeElement as HTMLElement);
  editor.commands[what]();
  if (at >= 0) boxes()[at]?.focus();
}

const cvPane = new CvPane($("#cv-pane"), {
  editor,
  setStatus: (msg, error) => setStatus(msg, error),
  pickPicture: async (title) => {
    const path = await open({ multiple: false, directory: false, title, filters: [{ name: "Pictures", extensions: IMAGE_TYPES }] });
    if (typeof path !== "string") return null;
    try {
      const fig = await invoke<ImportedFigure>("import_figure", { path });
      localAssetsChanged();
      return fig.src;
    } catch (e) {
      setStatus(String(e), true);
      return null;
    }
  },
  assetsChanged: () => localAssetsChanged(),
  recompile: () => void compileNow(),
});

/** Turns CV mode on or off to match the document. */
function updateCvMode() {
  const on = hasDoc && isCv(editor);
  const was = cvMode;
  cvMode = on;
  document.body.classList.toggle("cv-mode", on);
  $("#cv-pane").hidden = !on;
  $<HTMLButtonElement>('.tab[data-tab="cv"]').hidden = !on;
  if (on) {
    cvPane.sync(true);
    showCvRibbon();
    selectTab("cv");
  } else if (was) {
    selectTab("home");
  }
}

/** The CV tab: designs, versions. */
function showCvRibbon() {
  const designs = $("#cv-designs");
  if (!designs.childElementCount) {
    for (const d of CV_DESIGNS) {
      const b = Object.assign(document.createElement("button"), { className: "cv-design", innerHTML: `${d.picture}<span>${d.name}</span>`, title: `${d.about}. Starts the version shown from this design; the text stays.` });
      b.dataset.design = d.id;
      b.addEventListener("click", () => void cvPane.applyDesign(d.id));
      designs.append(b);
    }
  }
  designs.querySelectorAll<HTMLButtonElement>("button").forEach((b) => b.classList.toggle("active", b.dataset.design === cvPane.design));
  const sel = $<HTMLSelectElement>("#cv-version");
  const names = cvPane.versionNames();
  if ([...sel.options].map((o) => o.text).join("\n") !== names.join("\n")) {
    sel.replaceChildren(...names.map((n, i) => Object.assign(document.createElement("option"), { value: String(i), text: n })));
  }
  sel.value = String(cvPane.activeIndex);
  $<HTMLButtonElement>("#cv-version-delete").disabled = names.length < 2;
}

$<HTMLSelectElement>("#cv-version").addEventListener("change", (e) => cvPane.setActive(Number((e.target as HTMLSelectElement).value)));
$("#cv-version-add").addEventListener("click", async () => {
  const name = await askText("New version (a copy of this one)", "Short version", "Name", "Create");
  if (name) cvPane.addVersion(name);
});
$("#cv-version-rename").addEventListener("click", async () => {
  const current = cvPane.versionNames()[cvPane.activeIndex] ?? "";
  const name = await askText("Rename this version", current, "Name", "Rename");
  if (name) cvPane.renameVersion(name);
});
$("#cv-version-delete").addEventListener("click", async () => {
  const current = cvPane.versionNames()[cvPane.activeIndex] ?? "";
  if (await sure(`Delete the version “${current}”? The text of the CV stays. (Undo brings it back.)`, "Delete")) cvPane.deleteVersion();
});
$("#cv-fit-1").addEventListener("click", () => void cvPane.fit(1));
$("#cv-fit-2").addEventListener("click", () => void cvPane.fit(2));

// ---- Documents: one .scrift file per window ----

const saveStateEl = $("#save-state");
const backstage = $("#backstage");

type SaveState = "saved" | "saving" | "unsaved" | "error" | "none";
const SAVE_ICONS: Record<SaveState, string> = {
  saved: '<svg viewBox="0 0 24 24"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
  saving: '<svg viewBox="0 0 24 24" class="spin"><path d="M12 4a8 8 0 1 0 8 8"/></svg>',
  unsaved: '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="3.5" fill="currentColor" stroke="none"/></svg>',
  error: '<svg viewBox="0 0 24 24"><path d="M12 4 2.5 20h19z"/><path d="M12 10v4M12 17v.5"/></svg>',
  none: "",
};

/** The cloud folder the file is in, judged from its path. */
function cloudName(path: string) {
  if (/[\\/]OneDrive( - [^\\/]+)?[\\/]/i.test(path)) return "OneDrive";
  if (/[\\/]Dropbox[\\/]/i.test(path)) return "Dropbox";
  if (/[\\/](Google Drive|My Drive)[\\/]/i.test(path)) return "Google Drive";
  return null;
}

/**
 * The save indicator next to the document name: saving, saved (with the
 * time, and the cloud folder it syncs through), unsaved changes or failed.
 * Clicking it saves now.
 */
function setSaveState(state: SaveState) {
  const cloud = cloudName(currentFile);
  const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  const text: Record<SaveState, string> = {
    saved: cloud ? `Saved to ${cloud} ${time}` : `Saved ${time}`,
    saving: "Saving…",
    unsaved: "Unsaved changes",
    error: "Not saved",
    none: "",
  };
  const tips: Record<SaveState, string> = {
    saved: cloud
      ? `Saved in your ${cloud} folder at ${time}. ${cloud} uploads it in the background; its icon in File Explorer shows when it has synced.`
      : `Saved at ${time}. Scrift saves by itself a few seconds after you stop typing.`,
    saving: "Writing the file…",
    unsaved: "Scrift saves by itself in a moment. Click to save now (Ctrl+S).",
    error: "The file could not be saved; see the status bar. Click to try again.",
    none: "",
  };
  saveStateEl.className = `save-state is-${state}`;
  saveStateEl.innerHTML = SAVE_ICONS[state];
  saveStateEl.append(text[state]);
  saveStateEl.title = tips[state];
  saveStateEl.hidden = state === "none";
}
saveStateEl.addEventListener("click", () => void flush());

function scheduleFlush() {
  window.clearTimeout(flushTimer);
  setSaveState("unsaved");
  flushTimer = window.setTimeout(() => void flush(), FLUSH_MS);
}

/** Sends the latest text to the working copy (no typesetting). */
async function syncText() {
  if (!hasDoc) return;
  await flushInfo().catch(() => {});
  window.clearTimeout(compileTimer);
  await inTurn(() => invoke("save_document", { doc: editor.getJSON() })).catch(() => {});
}

/** Writes the .scrift file now. */
async function flush() {
  window.clearTimeout(flushTimer);
  if (!hasDoc) return;
  try {
    setSaveState("saving");
    const saved = await inTurn(() => invoke<Saved>("save_now"));
    currentFile = saved.file;
    showName(saved.name);
    setSaveState("saved");
    if (saved.conflict) setStatus(saved.conflict, true);
    else if (saved.notice) setStatus(saved.notice, true);
  } catch (e) {
    setSaveState("error");
    setStatus(String(e), true);
  }
}

function showName(name: string) {
  docNameEl.textContent = name;
  document.title = `${name} — Scrift`;
}

function loadDoc(info: DocInfo) {
  hasDoc = true;
  currentFile = info.file;
  exportSuggestion = info.export_suggestion;
  showName(info.name);
  setSaveState("saved");
  languageSelect.value = info.language;
  configureSpelling({ language: info.language });
  configureGrammar({ language: info.language });
  configureAbbreviations({ language: info.language });
  applyEditorAttributes(info.language);
  setReferenceLanguage(info.language);
  showLanguage();
  void loadProofing();
  void comments.loadComments();
  void loadLayout().catch((e) => setStatus(`Could not read the layout: ${e}`, true));
  void loadExcluded().then((s) => {
    excluded = s;
    updateCounts();
  });
  // `emitUpdate: false`: opening a document is not an edit.
  currentFile = info.file;
  // A new document starts with a short guide, titled with its name.
  const starter = structuredClone(STARTER_DOC);
  starter.content![0].content = [{ type: "text", text: info.name }];
  // Loading is not an edit: Undo must never take the document away (and it
  // is not tracked either).
  editor.commands.setTrackChanges(false);
  editor.chain().setMeta("addToHistory", false).setContent(info.doc ?? starter, { emitUpdate: false }).run();
  updateCvMode();
  rDocumentOpened();
  void invoke<boolean>("get_track_changes").then((on) => setTracking(on, false)).catch(() => {});
  clearUndo();
  editor.setEditable(true);
  editor.commands.focus("start");
  updateNumbering(editor);
  updateNav();
  updateCounts();
  hideBackstage();
  void refreshReferences();
  if (previewVisible) void compileNow();
  else void saveOnly();
  library.opened();
  void warnAboutBackup(setStatus);
  if (info.recovered) {
    setStatus("Scrift closed without saving last time; your unsaved changes were recovered.");
    scheduleFlush();
  }
  // Shared documents: join in and merge the co-authors' changes.
  void openCollab().catch((e) => setStatus(`Could not open the shared changes: ${e}`, true));
}

/** Shows the start screen (no document) or the File menu (with one). */
/** The backstage's start page (new, open, recent) or File → Info. */
function backstagePage(which: "start" | "info" | "versions") {
  $("#bs-start").hidden = which !== "start";
  $("#bs-info-page").hidden = which !== "info";
  $("#bs-info").classList.toggle("active", which === "info");
  $("#bs-versions-page").hidden = which !== "versions";
  $("#bs-versions").classList.toggle("active", which === "versions");
}

async function showBackstage() {
  backstagePage("start");
  backstage.hidden = false;
  $("#bs-back").hidden = !hasDoc;
  document.querySelectorAll<HTMLButtonElement>(".needs-doc").forEach((b) => (b.disabled = !hasDoc));
  $("#bs-title").textContent = hasDoc ? docNameEl.textContent! : "Scrift";
  const list = $("#bs-recent");
  const recent = await invoke<RecentDoc[]>("recent_documents").catch(() => []);
  if (!recent.length) {
    list.innerHTML = `<div class="empty">Documents you open appear here.</div>`;
    return;
  }
  list.replaceChildren(
    ...recent.map((r) => {
      const row = document.createElement("div");
      row.className = "row" + (r.exists ? "" : " missing");
      const name = document.createElement("b");
      name.textContent = r.name;
      const where = document.createElement("span");
      where.className = "where";
      where.textContent = r.exists ? r.folder : `${r.folder} (not found: moved, renamed or not synced yet)`;
      row.append(name, where);
      if (r.exists) row.onclick = () => void openPath(r.path);
      else {
        const forget = Object.assign(document.createElement("button"), { className: "small", textContent: "Remove" });
        forget.onclick = async () => {
          await invoke("forget_recent", { path: r.path });
          void showBackstage();
        };
        row.append(forget);
      }
      return row;
    }),
  );
}

function hideBackstage() {
  if (hasDoc) backstage.hidden = true;
}

/** Opens a file: here if this window is empty, else in a new window. */
async function openPath(path: string) {
  if (hasDoc) {
    await invoke("open_window", { path }).catch((e) => setStatus(String(e), true));
    hideBackstage();
    return;
  }
  try {
    loadDoc(await invoke<DocInfo>("open_document", { path }));
  } catch (e) {
    const msg = String(e);
    if (msg === "already-open") return; // its window was brought forward
    setStatus(msg, true);
  }
}

async function openDialog() {
  const path = await open({
    multiple: false,
    title: "Open a Scrift, Word or LaTeX document",
    filters: [
      { name: "Scrift, Word or LaTeX document", extensions: ["scrift", "typedown", "docx", "tex", "zip"] },
      { name: "Scrift document", extensions: ["scrift", "typedown"] },
      { name: "Word document", extensions: ["docx"] },
      { name: "LaTeX document or zipped project", extensions: ["tex", "zip"] },
    ],
  });
  if (typeof path !== "string") return;
  const kind = path.toLowerCase().match(/\.(docx|tex|zip)$/)?.[1];
  if (kind) await importOther(path, kind === "docx" ? "word" : "latex");
  else await openPath(path);
}

/** What the import dialogs say about each kind of document. */
const IMPORTS = {
  word: {
    command: "import_docx",
    busy: "Converting the Word document…",
    done: "Word document converted",
    beside: "next to the Word file",
    lead: "Headings, lists, tables, pictures, captions, footnotes and cross-references came across.",
    kept: "The Word file itself was not changed.",
  },
  latex: {
    command: "import_latex",
    busy: "Converting the LaTeX document…",
    done: "LaTeX document converted",
    beside: "next to the LaTeX file",
    lead: "The text, equations, figures, tables, citations and cross-references came across, and the template’s look as far as Scrift’s Layout settings go.",
    kept: "The LaTeX files were not changed.",
  },
};

/**
 * Converts a Word or LaTeX document into a new .scrift file beside it, shows
 * what came across, and opens it. The file itself is not changed.
 */
async function importOther(path: string, kind: keyof typeof IMPORTS) {
  const words = IMPORTS[kind];
  setStatus(words.busy);
  try {
    const result = await invoke<{ path: string; notes: string[] }>(words.command, { source: path });
    setStatus("");
    await openPath(result.path);
    showImportNotes(result.path, result.notes, kind);
  } catch (e) {
    setStatus(String(e), true);
  }
}

function showImportNotes(path: string, notes: string[], kind: keyof typeof IMPORTS) {
  const words = IMPORTS[kind];
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal layout-dialog";
  box.setAttribute("role", "dialog");
  const name = path.split(/[\\/]/).pop();
  box.innerHTML = `<div class="modal-head"><strong>${words.done}</strong></div><p class="import-lead"></p><ul class="import-notes"></ul>
    <div class="modal-foot"><p class="modal-note">${words.kept}</p><button class="primary">OK</button></div>`;
  box.querySelector(".import-lead")!.textContent = `Saved as ${name}, ${words.beside}. ${words.lead}`;
  const ul = box.querySelector("ul")!;
  for (const n of notes) ul.append(Object.assign(document.createElement("li"), { textContent: n }));
  const close = () => backdrop.remove();
  (box.querySelector("button.primary") as HTMLButtonElement).onclick = close;
  box.addEventListener("keydown", (e) => (e.key === "Escape" || e.key === "Enter") && close());
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  backdrop.append(box);
  document.body.append(backdrop);
  // After the text has been focused (which happens in the next frame), or
  // Enter and Esc would go to the text behind this.
  requestAnimationFrame(() => (box.querySelector("button.primary") as HTMLButtonElement).focus());
}

/** What a new document can start from; without one it is (nearly) empty. */
type Starter = "cv" | "paper" | "thesis" | "report" | "example";
const STARTER_NAMES: Record<Starter, string> = { cv: "CV", paper: "Paper", thesis: "Thesis", report: "Report", example: "Example paper" };

async function newDialog(starter?: Starter) {
  const docs = await documentDir().catch(() => "");
  const name = `${starter ? STARTER_NAMES[starter] : "Untitled"}.scrift`;
  const path = await save({
    title: `New ${starter === "cv" ? "CV" : "document"}: choose a name and where to keep it`,
    defaultPath: docs ? await join(docs, name) : name,
    filters: [{ name: "Scrift document", extensions: ["scrift"] }],
  });
  if (!path) return;
  if (hasDoc) {
    await invoke("open_window", { path, create: true, starter }).catch((e) => setStatus(String(e), true));
    hideBackstage();
    return;
  }
  try {
    loadDoc(await invoke<DocInfo>("new_document", { path, starter }));
  } catch (e) {
    setStatus(String(e), true);
  }
}

async function saveAsDialog() {
  await syncText();
  const path = await save({
    title: "Save as",
    defaultPath: currentFile,
    filters: [{ name: "Scrift document", extensions: ["scrift"] }],
  });
  if (!path) return;
  try {
    const saved = await inTurn(() => invoke<Saved>("save_as", { path }));
    currentFile = saved.file;
    showName(saved.name);
    setSaveState("saved");
    hideBackstage();
  } catch (e) {
    setStatus(String(e), true);
  }
}

async function closeDocument() {
  await closeCollab();
  await syncText();
  window.clearTimeout(flushTimer);
  await inTurn(() => invoke("close_document")).catch((e) => setStatus(String(e), true));
  hasDoc = false;
  // Loading is not an edit: Undo must never take the document away.
  editor.chain().setMeta("addToHistory", false).setContent({ type: "doc", content: [{ type: "paragraph" }] }, { emitUpdate: false }).run();
  clearUndo();
  editor.setEditable(false);
  preview.replaceChildren();
  pageUrls.forEach((u) => URL.revokeObjectURL(u));
  pageUrls = [];
  pageHashes = [];
  showName("Scrift");
  docNameEl.textContent = "";
  setSaveState("none");
  wordsEl.textContent = "";
  pagesEl.textContent = "";
  langStatusEl.textContent = "";
  clearLayout();
  updateCvMode();
  comments.clearComments();
  toggleIssues(false);
  rDocumentOpened();
  navList.replaceChildren();
  void showBackstage();
}

$("#btn-file").addEventListener("click", () => void showBackstage());
$("#bs-back").addEventListener("click", hideBackstage);
for (const id of ["#bs-new", "#bs-new-big"]) $(id).addEventListener("click", () => void newDialog());
for (const id of ["#bs-new-cv", "#bs-new-cv-big"]) $(id).addEventListener("click", () => void newDialog("cv"));
document.querySelectorAll<HTMLElement>("[data-starter]").forEach((b) => b.addEventListener("click", () => void newDialog(b.dataset.starter as Starter)));
for (const id of ["#bs-open", "#bs-open-big"]) $(id).addEventListener("click", () => void openDialog());
$("#bs-save").addEventListener("click", async () => {
  await syncText();
  await flush();
  hideBackstage();
});
$("#bs-saveas").addEventListener("click", () => void saveAsDialog());
$("#bs-close").addEventListener("click", () => void closeDocument());

// ---- Updates (installed app) ----

setupUpdates({
  saveAll: async () => {
    if (!hasDoc) return;
    await closeCollab();
    await syncText();
    await inTurn(() => invoke("save_now")).catch(() => {});
  },
  status: (t, err) => setStatus(t, err),
});
$("#bs-about").addEventListener("click", () => void aboutDialog());
$("#bs-info").addEventListener("click", () => {
  if (!hasDoc) return;
  backstagePage("info");
  void showInfo($("#bs-info-page"), {
    editor,
    pages: () => pagesEl.textContent ?? "",
    words: () => countDocument(editor.state.doc, new Set(), refName).total.words,
    language: () => languageSelect.value,
    setLanguage: (lang) => {
      languageSelect.value = lang;
      languageSelect.dispatchEvent(new Event("change"));
    },
    myName: () => myName,
    status: setStatus,
    showInFolder: (path) => void invoke("show_in_folder", { path }).catch((e) => setStatus(String(e), true)),
  });
});

$("#bs-versions").addEventListener("click", () => {
  if (!hasDoc) return;
  backstagePage("versions");
  void showVersions($("#bs-versions-page"), {
    current: () => editor.getJSON(),
    sync: syncText,
    restore: async (id) => {
      await syncText();
      loadDoc(await invoke<DocInfo>("restore_version", { id }));
      setStatus("The version is restored. The text from before is kept in Version history.");
    },
    basePath: () => currentFile.replace(/\.(scrift|typedown)$/i, ""),
    isCv: () => document.body.classList.contains("cv-mode"),
    status: setStatus,
  });
});

// ---- Help and the user's own words ----

for (const id of ["#bs-help", "#btn-help"]) $(id).addEventListener("click", () => helpDialog(setStatus));
$("#bs-formats").addEventListener("click", () => helpDialog(setStatus, "file-formats"));

void loadDictionary();
window.addEventListener("focus", () => void loadDictionary());
$("#btn-dictionary").addEventListener("click", () => {
  const d = dialog("My words", { note: "Words the spell checker accepts, in English and Danish and in every document on this computer." });
  const word = textInput("", "Add a word");
  const list = document.createElement("div");
  list.className = "word-list";
  const change = (w: string, remove: boolean) => void changeDictionary(w, remove).then(show).catch((e) => setStatus(String(e), true));
  const show = () => {
    list.replaceChildren(
      ...dictionaryWords().map((w) => {
        const row = document.createElement("div");
        const x = button("×", () => change(w, true), false, `Remove ${w}`);
        x.className = "small";
        x.setAttribute("aria-label", `Remove ${w}`);
        row.append(w, x);
        return row;
      }),
    );
    if (!list.children.length) list.textContent = "No words yet. Right-click an underlined word and choose Add to dictionary.";
  };
  const add = () => {
    if (word.value.trim()) change(word.value.trim(), false);
    word.value = "";
    word.focus();
  };
  word.addEventListener("keydown", (e) => e.key === "Enter" && add());
  const row = document.createElement("div");
  row.className = "row-tight";
  row.append(word, button("Add", add));
  d.body.append(row, list);
  d.buttons.append(button("Close", d.close, true));
  show();
  word.focus();
});

// Save before the window closes; the working copy is then removed.
void getCurrentWindow().onCloseRequested(async () => {
  if (!hasDoc) return;
  await closeCollab();
  await syncText();
  await inTurn(() => invoke("close_document")).catch(() => {});
});

// ---- Editing together ----
// The code for it (with Yjs) is loaded only for shared documents.

let collabMod: typeof import("./collab") | null = null;
function localMetaChanged() {
  collabMod?.localMetaChanged();
}
function localAssetsChanged() {
  collabMod?.localAssetsChanged();
}
let collabHooks: CollabHooks;
async function loadCollab() {
  if (!collabMod) {
    collabMod = await import("./collab");
    collabMod.setupCollab(editor, collabHooks);
  }
  return collabMod;
}
function setupCollab(_editor: typeof editor, hooks: CollabHooks) {
  collabHooks = hooks;
}
type ShareStatus = { shared: boolean; marked_changed: boolean; stopped_by: string | null };
async function openCollab() {
  const status = await invoke<ShareStatus>("collab_status").catch(() => null);
  if (status?.shared) await (await loadCollab()).openCollab();
  // Not shared: stop following the previous document, if any.
  else await collabMod?.openCollab();
  if (status?.marked_changed) scheduleFlushSoon();
  updateShareButton();
}

/** The .scrift file carries whether it is shared: write it soon after that changes. */
function scheduleFlushSoon() {
  window.setTimeout(() => void flush(), 1500);
}

/** Review → Edit together shows whether the document is shared. */
function updateShareButton() {
  const b = $<HTMLButtonElement>("#btn-share");
  const on = hasDoc && isShared();
  b.classList.toggle("active", on);
  const text = [...b.childNodes].reverse().find((n) => n.nodeType === Node.TEXT_NODE);
  if (text) text.textContent = on ? "Shared ✓" : "Edit together";
  b.title = on
    ? "This document is shared: everyone who opens it edits it together with you. Click to stop sharing."
    : "Edit this document together with co-authors through a shared OneDrive folder";
}

// A document that is open notices when it becomes shared (someone pressed
// Edit together, or OneDrive delivered the shared folder) and joins.
window.setInterval(async () => {
  if (!hasDoc || isShared()) return;
  const status = await invoke<ShareStatus>("collab_status").catch(() => null);
  if (!status?.shared) return;
  await (await loadCollab()).openCollab();
  updateShareButton();
  if (status.marked_changed) scheduleFlushSoon();
  setStatus("This document is now shared: you are editing it together with your co-authors.");
}, 5000);
async function closeCollab() {
  await collabMod?.closeCollab();
}
const isShared = () => collabMod?.isShared() ?? false;
const shareDocument = async () => (await loadCollab()).shareDocument();

let myName = "Me";
void invoke<string>("user_name").then((n) => {
  try {
    myName = localStorage.getItem("scrift-author") || n;
  } catch {
    myName = n;
  }
});
setupCollab(editor, {
  comments: () => comments.loadComments(),
  layout: async () => {
    await loadLayout();
    await compileNow();
  },
  proofing: () => loadProofing(),
  references: async () => {
    await refreshReferences();
    await compileNow();
  },
  assets: () => {
    if (library.visible) void library.refresh();
    void compileNow();
  },
  text: () => {
    updateNav();
    updateCounts();
  },
  status: (t, err) => setStatus(t, err),
  name: () => myName,
  changed: (save = true) => {
    updateShareButton();
    if (save) scheduleFlushSoon();
  },
});
$("#btn-share").addEventListener("click", async () => {
  if (!hasDoc) return;
  if (isShared()) {
    const stop = await ask(
      "Everyone who opens this document edits it together with you.\n\nStop sharing it for everyone? All edits made so far stay in the document. Afterwards it is a normal file again: only one person should edit it at a time.",
      { title: "Shared document", kind: "info", okLabel: "Stop sharing", cancelLabel: "Keep sharing" },
    );
    if (stop) await collabMod?.stopSharing().catch((e) => setStatus(String(e), true));
    return;
  }
  const ok = await ask(
    "Keep this document in a OneDrive folder you share with your co-authors. Once it is shared, everyone who opens the file edits it together with you; nobody else has to press anything. Edits are merged a few seconds after OneDrive has synced them.\n\nScrift keeps a folder next to the document (“…scrift-shared”) for this.\n\nShare this document now?",
    { title: "Edit together", kind: "info", okLabel: "Share", cancelLabel: "Cancel" },
  );
  if (ok) await shareDocument().catch((e) => setStatus(String(e), true));
});

$("#btn-export").addEventListener("click", exportMenu);

window.addEventListener("keydown", (e) => {
  const key = e.key.toLowerCase();
  // Shortcuts that put something in the text work only while it can be
  // written in: not on the File page, in a CV or behind an open dialog.
  const writing = hasDoc && !cvMode && backstage.hidden && !document.querySelector(".modal-backdrop");
  if (cvMode && mod(e) && !e.altKey && (key === "z" || (key === "y" && !e.shiftKey)) && backstage.hidden && !document.querySelector(".modal-backdrop")) {
    // The CV form has its own Undo: a box's own one would not know about
    // added, moved and removed parts.
    e.preventDefault();
    commands[key === "y" || e.shiftKey ? "redo" : "undo"]();
  } else if (mod(e) && e.shiftKey && key === "e") {
    e.preventDefault();
    void exportPdf(false);
  } else if (e.altKey && !mod(e) && (e.key === "=" || e.code === "Equal")) {
    // Word's shortcut for a new equation.
    e.preventDefault();
    if (writing) equationDialog(editor);
  } else if (modAlt(e, "m")) {
    // Word's shortcut for a new comment.
    e.preventDefault();
    if (writing) comments.newComment();
  } else if (modAlt(e, "f")) {
    // Word's footnote shortcut.
    e.preventDefault();
    if (writing) footnoteDialog();
  } else if (e.key === "F7" && !mod(e) && !e.altKey) {
    // Word's shortcut for going through spelling and grammar.
    e.preventDefault();
    if (writing) nextIssue(e.shiftKey);
  } else if (e.key === "F1") {
    e.preventDefault();
    helpDialog(setStatus);
  } else if (e.key === "F12") {
    e.preventDefault();
    exportMenu();
  } else if (mod(e) && e.shiftKey && key === "f") {
    e.preventDefault();
    if (writing) void pickFigure();
  } else if (mod(e) && e.shiftKey && key === "c") {
    e.preventDefault();
    if (writing) void openCitationDialog();
  } else if (mod(e) && e.shiftKey && key === "r") {
    e.preventDefault();
    if (writing) crossRefDialog(editor);
  } else if (mod(e) && (e.key === "\\" || e.code === "Backslash")) {
    e.preventDefault();
    setView(previewVisible ? "editor" : "split");
  } else if (e.key === "F3" && !mod(e) && !e.altKey) {
    // F3 / Shift+F3: next / previous match, as in Word.
    e.preventDefault();
    if (!writing) return;
    if (findBar.hidden || !findInput.value) openFind(false);
    else findNext(editor, e.shiftKey);
  } else if (mod(e) && !e.shiftKey && key === "f") {
    e.preventDefault();
    if (writing) openFind(false);
  } else if (mod(e) && !e.shiftKey && key === "h") {
    e.preventDefault();
    if (writing) openFind(true);
  } else if (mod(e) && !e.shiftKey && key === "o") {
    e.preventDefault();
    void openDialog();
  } else if (mod(e) && !e.shiftKey && key === "n") {
    e.preventDefault();
    void newDialog();
  } else if (mod(e) && !e.shiftKey && key === "s") {
    e.preventDefault();
    void syncText().then(flush);
  } else if (e.key === "Escape" && !backstage.hidden) {
    hideBackstage();
  }
});

// Start: open the file this window was started for, or show the start screen.
editor.setEditable(false);
invoke<string | null>("startup_file").then(async (file) => {
  const fresh = /^new(?:-([a-z]+))?:(.*)$/s.exec(file ?? "");
  if (fresh) {
    try {
      loadDoc(await invoke<DocInfo>("new_document", { path: fresh[2], starter: fresh[1] }));
    } catch (e) {
      setStatus(String(e), true);
      void showBackstage();
    }
  } else if (file) {
    await openPath(file);
    if (!hasDoc) void showBackstage();
  } else {
    void showBackstage();
  }
});
