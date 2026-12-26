// R in the report (Insert → R code). An R block holds a script and, right
// below it, what the script made: plots as ordinary figures, data frames as
// ordinary tables, printed text as it is. They are numbered, captioned and
// referred to like any other figure or table, and saved in the document.
//
// The code runs in the R installed on this computer (src-tauri/src/r.rs).
// All blocks share one R, so running a block first runs the blocks above it
// that this R hasn't run yet; the results are then the same as when the
// whole report is run from the top.
//
// Nothing runs by itself, and code that the user hasn't written or approved
// on this computer is shown and asked about before its first run.

import { Extension, Node, mergeAttributes, type Editor, type JSONContent } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { NodeSelection, Plugin, PluginKey, TextSelection, type EditorState, type Transaction } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ySyncPluginKey } from "y-prosemirror";
import { getLayout, saveLayout } from "./layout";
import { keyText } from "./platform";
import { quickButton } from "./quick";
import { NO_TRACK } from "./trackchanges";
import { button, check, dialog, section, inMenu, setChoices, textAttribute } from "./ui";
import { placeBelow } from "./below";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    rBlock: { insertRBlock: (code?: string) => ReturnType };
  }
}

type Notes = { kind: string; text: string };
type RError = { message: string; call: string; line: number; package: string };
type Item =
  | { type: "text"; text: string }
  | { type: "plot"; src: string }
  | { type: "table"; columns: string[]; right: boolean[]; rows: string[][]; total: number; columnsTotal: number };
type RunResult = { session: number; items: Item[]; notes: Notes[]; error: RError | null; files: Record<string, string>; millis: number };
type RInfo = { program: string | null; version: string | null; chosen: boolean };

/** Sizes of a block's plots in inches. 6.5 is about the width of the text. */
const SIZES: Record<string, [string, number, number]> = {
  "": ["Normal", 6.5, 4.2],
  wide: ["Wide", 6.5, 3],
  tall: ["Tall", 6.5, 6.5],
  square: ["Square", 5, 5],
};

// ---- What the app gives this module ----

type Hooks = {
  editor: Editor;
  status: (text: string, error?: boolean) => void;
  /** New pictures are in the library, or datasets were attached or removed. */
  filesChanged: () => void;
  /** The document's language ("en" or "da"). */
  language: () => string;
};
let hooks: Hooks;

// ---- State of the blocks while the app is open (not saved) ----

type Live = { state: "waiting" | "running" | "failed" | "idle"; since: number; error: RError | null; notes: Notes[]; busy: string };
const live = new Map<string, Live>();
const liveOf = (id: string): Live => live.get(id) ?? { state: "idle", since: 0, error: null, notes: [], busy: "" };
function setLive(id: string, patch: Partial<Live>) {
  live.set(id, { ...liveOf(id), ...patch });
  redraw();
}
const REDRAW = "scrift:r-blocks";
const redraw = () => document.dispatchEvent(new Event(REDRAW));

/** The R that is running (0: none), and what each block was when it ran there. */
let session = 0;
const doneHere = new Map<string, string>();
/** Data files as they are on this computer now, by name. */
let filesNow: Record<string, string> = {};
let running = false;
/** Grows when another document is opened, so late answers are dropped. */
let generation = 0;

// ---- The blocks in the document ----

export type Block = { pos: number; node: PMNode; id: string; code: string };

export function rBlocks(doc: PMNode): Block[] {
  const out: Block[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name !== "rBlock") return !node.isTextblock;
    out.push({ pos, node, id: String(node.attrs.uid ?? ""), code: node.firstChild?.textContent ?? "" });
    return false;
  });
  return out;
}

const newId = () => Math.random().toString(36).slice(2, 10).padEnd(8, "0");

/** Gives every block an id of its own (a copied block has its original's). */
function ensureIds() {
  const { state, view } = hooks.editor;
  const seen = new Set<string>();
  const tr = state.tr;
  for (const b of rBlocks(state.doc)) {
    if (b.id && !seen.has(b.id)) {
      seen.add(b.id);
      continue;
    }
    const uid = newId();
    seen.add(uid);
    tr.setNodeMarkup(b.pos, undefined, { ...b.node.attrs, uid });
  }
  if (tr.docChanged) view.dispatch(tr.setMeta(NO_TRACK, true).setMeta("addToHistory", false));
}

// ---- Out of date ----

/** A short fingerprint of a text (cyrb53). Only for noticing changes. */
function fingerprint(text: string) {
  let a = 0xdeadbeef;
  let b = 0x41c6ce57;
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i);
    a = Math.imul(a ^ c, 2654435761);
    b = Math.imul(b ^ c, 1597334677);
  }
  a = Math.imul(a ^ (a >>> 16), 2246822507) ^ Math.imul(b ^ (b >>> 13), 3266489909);
  b = Math.imul(b ^ (b >>> 16), 2246822507) ^ Math.imul(a ^ (a >>> 13), 3266489909);
  return (4294967296 * (2097151 & b) + (a >>> 0)).toString(36);
}

function parseFiles(attrs: PMNode["attrs"]): Record<string, string> {
  try {
    const v = JSON.parse(String(attrs.files || "{}"));
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

const fileList = (files: Record<string, string>) =>
  Object.keys(files)
    .sort()
    .map((k) => `${k}=${files[k]}`)
    .join("\n");

/**
 * What a block's results depend on: the blocks before it, its code, its
 * data files and its plot size. Each block's value builds on the one before.
 */
function link(before: string, block: Block, files: Record<string, string>) {
  if (!block.code.trim()) return before;
  return fingerprint([before, block.code, fileList(files), block.node.attrs.size ?? ""].join("\u0000"));
}

/** A block's data files as they are now; one that isn't on this computer counts as unchanged. */
function currentFiles(block: Block) {
  const files = parseFiles(block.node.attrs);
  for (const k of Object.keys(files)) if (filesNow[k]) files[k] = filesNow[k];
  return files;
}

export type Freshness = "empty" | "new" | "stale" | "fresh";

/** Whether each block's results match its code and data, by block id. */
export function freshness(doc: PMNode): Map<string, Freshness> {
  const out = new Map<string, Freshness>();
  let chain = "";
  for (const b of rBlocks(doc)) {
    chain = link(chain, b, currentFiles(b));
    out.set(b.id, !b.code.trim() ? "empty" : !b.node.attrs.ran ? "new" : b.node.attrs.ran === chain ? "fresh" : "stale");
  }
  return out;
}

let fresh = new Map<string, Freshness>();
function updateFreshness() {
  const next = freshness(hooks.editor.state.doc);
  const changed = next.size !== fresh.size || [...next].some(([k, v]) => fresh.get(k) !== v);
  fresh = next;
  if (changed) redraw();
}

/** Looks at the data files again (on opening, on coming back to Scrift, and before a run). */
async function refreshFiles() {
  const at = generation;
  const names = new Set<string>();
  for (const b of rBlocks(hooks.editor.state.doc)) Object.keys(parseFiles(b.node.attrs)).forEach((k) => names.add(k));
  if (!names.size) return;
  const now = await invoke<Record<string, string>>("r_files", { names: [...names] }).catch(() => null);
  if (!now || at !== generation) return;
  filesNow = now;
  updateFreshness();
}

// ---- Whose code it is ----

/** Code typed here, or approved on this computer before. */
const own = new Set<string>();
function addOwn(code: string) {
  own.delete(code);
  own.add(code);
  if (own.size > 3000) own.delete(own.values().next().value!);
}

const codesOf = (doc: PMNode) => {
  const out: { pos: number; code: string }[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name === "rCode") out.push({ pos, code: node.textContent });
    return !node.isTextblock;
  });
  return out;
};

/**
 * Follows whose code is whose. An edit made here to code that is the
 * user's own leaves it their own; code that arrives with a document, from a
 * co-author or by pasting a block is not, until it is approved.
 */
function followEdits(tr: Transaction) {
  if (!tr.docChanged) return;
  if (tr.getMeta("preventUpdate") || tr.getMeta(ySyncPluginKey)) return;
  const now = codesOf(tr.doc).filter((c) => !own.has(c.code));
  if (!now.length) return;
  const back = tr.mapping.invert();
  for (const c of now) {
    const old = tr.before.nodeAt(Math.min(back.map(c.pos, 1), tr.before.content.size));
    if (old?.type.name === "rCode" && (!old.textContent.trim() || own.has(old.textContent))) addOwn(c.code);
  }
}

/** Asks before code from someone else runs for the first time. */
async function mayRun(codes: string[]): Promise<boolean> {
  const wanted = [...new Set(codes.filter((c) => c.trim()))];
  const known = await invoke<boolean[]>("r_approved", { codes: wanted });
  const unknown = wanted.filter((c, i) => !known[i] && !own.has(c));
  if (unknown.length && !(await askToRun(unknown))) return false;
  await invoke("r_approve", { codes: wanted });
  wanted.forEach(addOwn);
  return true;
}

function askToRun(codes: string[]) {
  return new Promise<boolean>((resolve) => {
    let answer = false;
    const d = dialog("Run this R code?", {
      className: "r-ask",
      note: "Scrift asks once. It asks again if someone else changes the code or the report is moved to another folder.",
      onClose: () => resolve(answer),
    });
    d.body.append(
      Object.assign(document.createElement("p"), {
        className: "r-ask-lead",
        textContent:
          "This code came with the document or from a co-author, or you haven't run it on this computer before. R code can do anything you can do on this computer: read, change and delete files, and use the internet. Run it only if you trust where it came from.",
      }),
    );
    for (const c of codes) d.body.append(Object.assign(document.createElement("pre"), { className: "r-ask-code", textContent: c }));
    const cancel = button("Don't run", d.close);
    d.buttons.append(
      cancel,
      button("Run the code", () => {
        answer = true;
        d.close();
      }, true),
    );
    cancel.focus();
  });
}

// ---- Running ----

/** Runs one block (with those above it that this R hasn't run), or with no id all blocks from the top in a fresh R. */
export async function runR(id?: string) {
  if (running || !hooks) return;
  running = true;
  const at = generation;
  try {
    ensureIds();
    await refreshFiles();
    const all = rBlocks(hooks.editor.state.doc);
    const last = id === undefined ? all.length - 1 : all.findIndex((b) => b.id === id);
    const queue = all.slice(0, last + 1);
    if (!queue.some((b) => b.code.trim())) {
      hooks.status(all.length ? "There is no R code to run." : "There are no R blocks in this document. Insert one with Insert → R code.");
      return;
    }
    if (!(await mayRun(queue.map((b) => b.code)))) {
      hooks.status("The R code was not run.");
      return;
    }
    if (at !== generation) return;
    if (id === undefined) await invoke("r_stop");
    const alive = await invoke<number>("r_session");
    if (!alive || alive !== session) doneHere.clear();
    session = alive;

    let before = "";
    let count = 0;
    const waiting = queue.filter((b) => b.code.trim());
    waiting.forEach((b) => setLive(b.id, { state: "waiting" }));
    for (const b of waiting) {
      const now = link(before, b, currentFiles(b));
      if (b.id !== id && doneHere.get(b.id) === now) {
        before = now;
        setLive(b.id, { state: "idle" });
        continue;
      }
      setLive(b.id, { state: "running", since: Date.now(), error: null, notes: [] });
      hooks.status(waiting.length > 1 ? `Running R block ${all.indexOf(b) + 1} of ${all.length}…` : "Running R…");
      const [, width, height] = SIZES[b.node.attrs.size as string] ?? SIZES[""];
      const r = await invoke<RunResult>("r_run", { code: b.code, width, height });
      if (at !== generation) return;
      if (session && r.session !== session) doneHere.clear();
      session = r.session;
      Object.assign(filesNow, r.files);
      if (r.error) {
        doneHere.delete(b.id);
        setLive(b.id, { state: "failed", error: r.error, notes: r.notes });
        hooks.status(`R stopped with an error in block ${all.indexOf(b) + 1}. The results under it are from the last run that worked.`, true);
        return;
      }
      before = link(before, b, r.files);
      doneHere.set(b.id, before);
      setLive(b.id, { state: "idle", notes: r.notes });
      showResults(b.id, r, before);
      count++;
    }
    hooks.status(count === 1 ? "The R block has run." : `${count} R blocks have run.`);
  } catch (e) {
    if (at !== generation) return;
    const text = String(e);
    if (text === "stopped") hooks.status("R was stopped. The blocks above run again the next time.");
    else if (text === "no-r") {
      hooks.status("R was not found on this computer.", true);
      void rSettingsDialog();
    } else hooks.status(text, true);
    if (text !== "no-r") {
      for (const [k, v] of live) if (v.state === "running" && text !== "stopped") setLive(k, { state: "failed", error: { message: text, call: "", line: 0, package: "" } });
    }
  } finally {
    running = false;
    for (const [k, v] of live) if (v.state === "waiting" || v.state === "running") live.set(k, { ...v, state: "idle" });
    updateFreshness();
    redraw();
  }
}

export async function stopR() {
  await invoke("r_stop").catch((e) => hooks.status(String(e), true));
}

const da = () => hooks.language() === "da";
const thousands = (n: number) => n.toLocaleString(da() ? "da-DK" : "en-US");

/** The note under a table that is too long to show whole. */
function cutNote(t: Extract<Item, { type: "table" }>) {
  const parts: string[] = [];
  if (t.total > t.rows.length) {
    parts.push(da() ? `De første ${t.rows.length} af ${thousands(t.total)} rækker.` : `The first ${t.rows.length} of ${thousands(t.total)} rows.`);
  }
  const shown = t.columns.length - (t.columns[0] === "" ? 1 : 0);
  if (t.columnsTotal > shown) {
    parts.push(da() ? `De første ${shown} af ${thousands(t.columnsTotal)} kolonner.` : `The first ${shown} of ${thousands(t.columnsTotal)} columns.`);
  }
  return parts.join(" ");
}
const isCutNote = (s: string) => /^(The first|De første) \d+ (of|af) /.test(s);

function tableNode(t: Extract<Item, { type: "table" }>): JSONContent {
  const cell = (type: string, text: string, right: boolean) => ({
    type,
    attrs: right ? { align: "right" } : {},
    content: [{ type: "paragraph", ...(text ? { content: [{ type: "text", text }] } : {}) }],
  });
  const row = (type: string, cells: string[]) => ({ type: "tableRow", content: cells.map((c, i) => cell(type, c, t.right[i])) });
  return { type: "table", content: [row("tableHeader", t.columns), ...t.rows.map((r) => row("tableCell", r))] };
}

/**
 * Puts a run's results under its block, in place of the earlier ones. The
 * n-th plot and table keep the caption, label and look the n-th one had.
 */
function showResults(id: string, r: RunResult, ran: string) {
  const { state, view, schema } = hooks.editor;
  const block = rBlocks(state.doc).find((b) => b.id === id);
  if (!block) return; // deleted meanwhile
  const figures: PMNode[] = [];
  const tables: PMNode[] = [];
  block.node.forEach((n) => {
    if (n.type.name === "figure") figures.push(n);
    if (n.type.name === "tableFigure") tables.push(n);
  });
  // Labels are unique in the document: a copied block's results get new ones.
  const taken = new Set<string>();
  state.doc.descendants((n, pos) => {
    if (pos === block.pos) return false;
    if (n.attrs.label) taken.add(n.attrs.label);
    return !n.isTextblock;
  });
  const label = (old: string | undefined, kind: string, n: number) => {
    if (old && !taken.has(old)) return old;
    let l = `${kind}:r-${id}-${n}`;
    while (taken.has(l)) l += "x";
    return l;
  };
  let f = 0;
  let t = 0;
  const nodes: PMNode[] = [];
  for (const item of r.items) {
    if (item.type === "text") nodes.push(schema.nodes.rOutput.create({ text: item.text }));
    else if (item.type === "plot") {
      const old = figures[f++];
      nodes.push(schema.nodes.figure.create({ ...old?.attrs, src: item.src, drawing: "", panels: "", label: label(old?.attrs.label, "fig", f) }, old?.content));
    } else {
      const old = tables[t++];
      const attrs: Record<string, unknown> = { ...old?.attrs, label: label(old?.attrs.label, "tab", t) };
      // A long table may go on over the next page.
      if (!old && item.rows.length > 25) attrs.breakable = "yes";
      if (!old || !attrs.notes || isCutNote(String(attrs.notes))) attrs.notes = cutNote(item);
      // Column widths set by hand stay while the columns are the same.
      const oldTable = old?.firstChild;
      if (oldTable?.firstChild?.childCount !== item.columns.length) attrs.colWidths = "";
      const caption = old?.lastChild?.type.name === "tableCaption" ? old.lastChild : schema.nodes.tableCaption.create();
      const table = schema.nodeFromJSON(tableNode(item));
      nodes.push(schema.nodes.tableFigure.create(attrs, [table, caption]));
    }
  }
  const lost = [...figures.slice(f), ...tables.slice(t).map((n) => n.lastChild!)].filter((n) => n.textContent.trim()).length;
  const from = block.pos + 1 + block.node.firstChild!.nodeSize;
  const to = block.pos + block.node.nodeSize - 1;
  const tr = state.tr
    .replaceWith(from, to, nodes)
    .setNodeMarkup(block.pos, undefined, { ...block.node.attrs, ran, files: JSON.stringify(r.files) })
    // Results are not writing: they are never tracked changes.
    .setMeta(NO_TRACK, true);
  view.dispatch(tr);
  hooks.filesChanged();
  document.dispatchEvent(new Event("scrift:thumbnails"));
  if (lost) {
    setLive(id, {
      notes: [...r.notes, { kind: "warning", text: `The block now makes fewer plots or tables, so ${lost === 1 ? "a caption" : `${lost} captions`} went away. Undo brings ${lost === 1 ? "it" : "them"} back.` }],
    });
  }
}

async function installPackage(id: string, name: string) {
  if (running) return;
  running = true;
  const at = generation;
  setLive(id, { busy: `Installing ${name} from CRAN… This can take a few minutes.` });
  hooks.status(`Installing the R package ${name}…`);
  let ok = false;
  try {
    await invoke("r_install", { package: name });
    ok = true;
  } catch (e) {
    if (at !== generation) return;
    const text = String(e);
    if (text === "stopped") hooks.status("The installation was stopped.");
    else {
      setLive(id, { error: { message: text, call: "", line: 0, package: "" } });
      hooks.status(`${name} could not be installed.`, true);
    }
  } finally {
    running = false;
    if (at === generation) setLive(id, { busy: "" });
  }
  if (ok && at === generation) await runR(id);
}

// ---- Before an export ----

/** Warns when results don't match the code or data. True: go on with the export. */
export async function checkBeforeExport(): Promise<boolean> {
  await refreshFiles();
  const all = [...freshness(hooks.editor.state.doc).values()];
  const stale = all.filter((f) => f === "stale").length;
  const fresh0 = all.filter((f) => f === "new").length;
  if (!stale && !fresh0) return true;
  const blocks = (n: number) => (n === 1 ? "1 R block" : `${n} R blocks`);
  const text = [
    stale && `${blocks(stale)} ${stale === 1 ? "has" : "have"} results that are out of date: the code, a block above or a data file has changed since the last run.`,
    fresh0 && `${blocks(fresh0)} ${fresh0 === 1 ? "has" : "have"} not been run, so ${fresh0 === 1 ? "its" : "their"} results are missing.`,
  ].filter(Boolean);
  const choice = await new Promise<"run" | "export" | "cancel">((resolve) => {
    let answer: "run" | "export" | "cancel" = "cancel";
    const d = dialog("The R results are not up to date", { onClose: () => resolve(answer) });
    for (const t of text) d.body.append(Object.assign(document.createElement("p"), { className: "r-ask-lead", textContent: String(t) }));
    const pick = (a: typeof answer) => () => {
      answer = a;
      d.close();
    };
    const run = button("Run all, then export", pick("run"), true);
    d.buttons.append(button("Cancel", d.close), button("Export as it is", pick("export")), run);
    run.focus();
  });
  if (choice === "cancel") return false;
  if (choice === "export") return true;
  if (running) return false;
  await runR();
  const left = [...freshness(hooks.editor.state.doc).values()].some((f) => f === "stale" || f === "new");
  return !left; // an error is shown at its block, and nothing is exported
}

// ---- Datasets ----

const DATA_TYPES = ["csv", "tsv", "txt", "xlsx", "xls", "rds", "rda", "rdata", "dta", "sas7bdat", "sav", "parquet"];
const size = (n: number) => (n < 1024 ? `${n} bytes` : n < 1024 * 1024 ? `${Math.round(n / 1024)} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`);

/** Adds a line of code to a block, at its end. */
function addCode(id: string, line: string) {
  const { state, view } = hooks.editor;
  const b = rBlocks(state.doc).find((x) => x.id === id);
  if (!b) return;
  const end = b.pos + 1 + b.node.firstChild!.nodeSize - 1;
  const text = `${b.code && !b.code.endsWith("\n") ? "\n" : ""}${line}\n`;
  const tr = state.tr.insertText(text, end);
  tr.setSelection(TextSelection.create(tr.doc, end + text.length));
  view.dispatch(tr.scrollIntoView());
  view.focus();
}

/** Datasets: read a file from beside the report, or keep a copy inside it. */
async function dataDialog(id: string) {
  const d = dialog("Data for this report", { className: "r-data", onClose: () => hooks.editor.commands.focus() });
  const lead = (text: string) => Object.assign(document.createElement("p"), { className: "r-ask-lead", textContent: text });
  const list = document.createElement("div");
  list.className = "r-data-list";
  const error = Object.assign(document.createElement("p"), { className: "r-data-error", hidden: true });
  const say = (text: string) => {
    error.textContent = text;
    error.hidden = !text;
  };
  const pick = async (attach: boolean) => {
    say("");
    const path = await open({ multiple: false, directory: false, title: attach ? "Attach a dataset to the report" : "Read a data file", filters: [{ name: "Data", extensions: DATA_TYPES }, { name: "All files", extensions: ["*"] }] });
    if (typeof path !== "string") return;
    try {
      const code = await invoke<string>("r_data_add", { path, attach });
      if (attach) {
        hooks.filesChanged();
        void refreshFiles();
      }
      d.close();
      addCode(id, code);
      hooks.status(attach ? "The dataset is now inside the document, and the code that reads it is in the block." : "The code that reads the file is in the block.");
    } catch (e) {
      say(String(e));
    }
  };
  const draw = async () => {
    const files = await invoke<{ name: string; bytes: number }[]>("r_data_list").catch(() => []);
    list.replaceChildren(
      ...files.map((f) => {
        const row = document.createElement("div");
        row.className = "r-data-row";
        row.append(
          Object.assign(document.createElement("b"), { textContent: f.name }),
          Object.assign(document.createElement("span"), { textContent: size(f.bytes) }),
          button("Use", async () => {
            const code = await invoke<string>("r_data_code", { name: f.name }).catch((e) => (say(String(e)), ""));
            if (!code) return;
            d.close();
            addCode(id, code);
          }, false, "Put the code that reads this dataset in the block"),
          button("Remove", async () => {
            await invoke("r_data_remove", { name: f.name }).catch((e) => say(String(e)));
            hooks.filesChanged();
            void draw();
          }, false, "Take this dataset out of the document. The original file is not touched."),
        );
        return row;
      }),
    );
    if (!files.length) list.append(lead("Nothing is attached."));
  };
  d.body.append(
    section("Data file on this computer"),
    lead("The file stays where it is. Best for large data and data that changes. In the report's folder it is found by its short name, also after the folder is moved."),
    button("Choose a file…", () => void pick(false), true),
    section("Attached to the report"),
    lead("A copy is stored inside the document and goes with it. Everyone who gets the document also gets the data, so don't attach data about persons that others may not see."),
    list,
    button("Attach a file…", () => void pick(true)),
    error,
  );
  d.buttons.append(button("Close", d.close));
  await draw();
}

// ---- R settings ----

export async function rSettingsDialog() {
  const d = dialog("R settings", { note: "Scrift uses the R installed on this computer, with the packages you have there.", onClose: () => hooks.editor.commands.focus() });
  const state = Object.assign(document.createElement("p"), { className: "r-ask-lead", textContent: "Looking for R…" });
  const row = document.createElement("div");
  row.className = "row-tight";
  const layout = getLayout();
  const code = check("Show the R code in the PDF and the Word copy", !!layout?.rShowCode, (on) => void setShowCode(on), "For the whole document. Each R block can say otherwise.");
  d.body.append(section("R on this computer"), state, row);
  if (layout) d.body.append(section("This document"), code.label);
  d.buttons.append(button("Done", d.close, true));
  const show = (info: RInfo) => {
    state.textContent = info.program
      ? `R ${info.version ?? "(version unknown)"} at ${info.program}`
      : "R was not found. Install it from the R website (it is free), or choose the folder it is installed in.";
    row.replaceChildren(
      button("Choose R's folder…", async () => {
        const path = await open({ directory: true, multiple: false, title: "Choose the folder R is installed in" });
        if (typeof path === "string") use(path);
      }),
    );
    if (info.chosen) row.append(button("Find R by itself", () => use(null)));
    if (!info.program) row.prepend(button("Get R", () => void invoke("open_link", { url: "https://cran.r-project.org" }), true));
  };
  const use = (path: string | null) =>
    void invoke<RInfo>("r_choose", { path })
      .then(async (info) => {
        await invoke("r_stop"); // the next run uses the new R
        show(info);
      })
      .catch((e) => (state.textContent = String(e)));
  try {
    show(await invoke<RInfo>("r_info"));
  } catch (e) {
    state.textContent = String(e);
  }
}

/** Whether R blocks show their code, for the whole document. */
export async function setShowCode(on: boolean) {
  const layout = getLayout();
  if (!layout) return;
  await saveLayout({ ...layout, rShowCode: on });
  redraw();
}

// ---- Colours in the code ----

const KEYWORDS = new Set(["if", "else", "for", "while", "repeat", "function", "return", "next", "break", "in"]);
const CONSTANTS = new Set(["TRUE", "FALSE", "NULL", "NA", "NA_character_", "NA_integer_", "NA_real_", "Inf", "NaN"]);
const TOKENS =
  /(?<comment>#[^\n]*)|(?<string>"(?:\\[\s\S]|[^"\\])*"?|'(?:\\[\s\S]|[^'\\])*'?)|(?<quoted>`[^`\n]*`?)|(?<number>(?<![\p{L}\p{N}_.])(?:0x[\da-f]+|\d+\.?\d*(?:e[+-]?\d+)?|\.\d+(?:e[+-]?\d+)?)[Li]?)|(?<word>[\p{L}.][\p{L}\p{N}_.]*)|(?<op><<?-|->>?|\|>|%[^%\n]*%)/giu;

/** The coloured pieces of R code, as [from, to, class]. */
export function rTokens(code: string): [number, number, string][] {
  const out: [number, number, string][] = [];
  for (const m of code.matchAll(TOKENS)) {
    const g = m.groups!;
    const from = m.index!;
    const to = from + m[0].length;
    if (g.comment) out.push([from, to, "r-comment"]);
    else if (g.string) out.push([from, to, "r-string"]);
    else if (g.number) out.push([from, to, "r-number"]);
    else if (g.op) out.push([from, to, "r-op"]);
    else if (g.word) {
      if (KEYWORDS.has(g.word)) out.push([from, to, "r-keyword"]);
      else if (CONSTANTS.has(g.word)) out.push([from, to, "r-number"]);
      else if (/^\s*\(/.test(code.slice(to, to + 20))) out.push([from, to, "r-call"]);
    }
  }
  return out;
}

const tokenCache = new WeakMap<PMNode, [number, number, string][]>();
function colours(doc: PMNode) {
  const decos: Decoration[] = [];
  doc.descendants((node, pos) => {
    if (node.type.name !== "rCode") return !node.isTextblock;
    let tokens = tokenCache.get(node);
    if (!tokens) tokenCache.set(node, (tokens = rTokens(node.textContent)));
    for (const [from, to, cls] of tokens) decos.push(Decoration.inline(pos + 1 + from, pos + 1 + to, { class: cls }));
    return false;
  });
  return DecorationSet.create(doc, decos);
}

// ---- The nodes ----

/** The script of an R block. */
export const RCode = Node.create({
  name: "rCode",
  content: "text*",
  marks: "",
  code: true,
  defining: true,
  parseHTML: () => [{ tag: "pre[data-r-code]", preserveWhitespace: "full" }],
  renderHTML: () => ["pre", { "data-r-code": "" }, ["code", 0]],
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("div");
      dom.className = "r-code";
      const gutter = document.createElement("div");
      gutter.className = "r-gutter";
      gutter.contentEditable = "false";
      gutter.setAttribute("aria-hidden", "true");
      const pre = document.createElement("pre");
      pre.spellcheck = false;
      const code = document.createElement("code");
      pre.append(code);
      dom.append(gutter, pre);
      let lines = 0;
      const show = (n: PMNode) => {
        dom.classList.toggle("is-blank", !n.textContent);
        const count = n.textContent.split("\n").length;
        if (count === lines) return;
        lines = count;
        gutter.textContent = Array.from({ length: count }, (_, i) => i + 1).join("\n");
      };
      show(node);
      return {
        dom,
        contentDOM: code,
        update: (n) => {
          if (n.type.name !== "rCode") return false;
          show(n);
          return true;
        },
        ignoreMutation: (m) => !code.contains(m.target),
      };
    };
  },
});

/** Text printed by R, as it is. */
export const ROutput = Node.create({
  name: "rOutput",
  atom: true,
  selectable: true,
  addAttributes() {
    return { text: { default: "", rendered: false } };
  },
  parseHTML: () => [{ tag: "pre[data-r-output]", preserveWhitespace: "full", getAttrs: (el) => ({ text: (el as HTMLElement).textContent ?? "" }) }],
  renderHTML: ({ node }) => ["pre", { "data-r-output": "", class: "r-output" }, String(node.attrs.text)],
});

const ICONS = {
  run: '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 4.5v15l12-7.5z" fill="currentColor"/></svg>',
  stop: '<svg viewBox="0 0 24 24" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="1.5" fill="currentColor"/></svg>',
};

export const RBlock = Node.create({
  name: "rBlock",
  // Before Page break's Ctrl+Enter, which here means Run.
  priority: 200,
  group: "block",
  content: "rCode (figure | tableFigure | rOutput)*",
  isolating: true,
  defining: true,
  draggable: true,
  addAttributes() {
    return {
      uid: textAttribute("uid"),
      /** The code in the report: "" as the document, "show" or "hide". */
      code: { default: "" },
      /** The size of its plots, one of SIZES. */
      size: { default: "" },
      /** What the results were made from (see `link`); "" before the first run. */
      ran: textAttribute("ran"),
      /** The data files the code reads, with a fingerprint of each (JSON). */
      files: textAttribute("files"),
    };
  },
  parseHTML: () => [{ tag: "div[data-r-block]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-r-block": "" }), 0],
  addCommands() {
    return {
      insertRBlock:
        (code = "") =>
        ({ chain }) => {
          const uid = newId();
          return chain()
            .command(placeBelow)
            .insertContent([
              { type: "rBlock", attrs: { uid }, content: [{ type: "rCode", ...(code ? { content: [{ type: "text", text: code }] } : {}) }] },
              { type: "paragraph" },
            ])
            .command(({ tr }) => {
              // The cursor goes into the code, ready to type.
              tr.doc.descendants((n, pos) => {
                if (n.type.name === "rBlock" && n.attrs.uid === uid) tr.setSelection(TextSelection.create(tr.doc, pos + 2 + code.length));
                return !n.isTextblock;
              });
              return true;
            })
            .run();
        },
    };
  },
  addKeyboardShortcuts() {
    const here = () => {
      const { $from } = this.editor.state.selection;
      for (let d = $from.depth; d > 0; d--) if ($from.node(d).type.name === "rBlock") return { pos: $from.before(d), node: $from.node(d) };
      return null;
    };
    const inCode = () => this.editor.state.selection.$from.parent.type.name === "rCode";
    /** Changes every line of code the selection touches. */
    const lines = (change: (line: string) => string) => {
      const { state, view } = this.editor;
      const { $from, $to } = state.selection;
      if (!inCode() || !$from.sameParent($to)) return inCode();
      const text = $from.parent.textContent;
      const start = $from.start();
      const from = text.lastIndexOf("\n", $from.parentOffset - 1) + 1;
      const end = text.indexOf("\n", $to.parentOffset);
      const to = end < 0 ? text.length : end;
      const old = text.slice(from, to);
      const next = old.split("\n").map(change).join("\n");
      if (next === old) return true;
      const tr = state.tr.insertText(next, start + from, start + to);
      const first = change(old.split("\n")[0]).length - old.split("\n")[0].length;
      const a = Math.max(start + from, $from.pos + first);
      const b = Math.max(a, $to.pos + next.length - old.length);
      view.dispatch(tr.setSelection(TextSelection.create(tr.doc, a, b)));
      return true;
    };
    return {
      "Mod-Enter": () => {
        const b = here();
        if (!b) return false;
        void runAt(b.pos);
        return true;
      },
      // A new line starts as far in as the one before, further after "{" or "(".
      Enter: () => {
        if (!inCode()) return false;
        const { $from } = this.editor.state.selection;
        const line = $from.parent.textContent.slice(0, $from.parentOffset).split("\n").pop()!;
        const indent = /^[ \t]*/.exec(line)![0] + (/[{(]\s*$/.test(line) ? "  " : "");
        this.editor.view.dispatch(this.editor.state.tr.insertText(`\n${indent}`).scrollIntoView());
        return true;
      },
      Tab: () => {
        if (!inCode()) return false;
        if (this.editor.state.selection.empty) {
          this.editor.view.dispatch(this.editor.state.tr.insertText("  "));
          return true;
        }
        return lines((l) => (l ? `  ${l}` : l));
      },
      "Shift-Tab": () => lines((l) => l.replace(/^ {1,2}|^\t/, "")),
      "Mod-a": () => {
        if (!inCode()) return false;
        const { $from, from, to } = this.editor.state.selection;
        // A second Ctrl+A takes the whole document, as elsewhere.
        if (from === $from.start() && to === $from.end()) return false;
        this.editor.commands.setTextSelection({ from: $from.start(), to: $from.end() });
        return true;
      },
      // Backspace in an empty block takes the block away.
      Backspace: () => {
        const b = here();
        if (!b || !inCode() || b.node.textContent || b.node.childCount > 1) return false;
        return this.editor.chain().deleteRange({ from: b.pos, to: b.pos + b.node.nodeSize }).run();
      },
    };
  },
  addNodeView() {
    return ({ node, getPos, editor }) => {
      let current = node;
      const pos = () => (typeof getPos === "function" ? getPos() : undefined);
      const setAttr = (name: string, value: string) => {
        const at = pos();
        if (at !== undefined) editor.view.dispatch(editor.state.tr.setNodeMarkup(at, undefined, { ...current.attrs, [name]: value }));
      };
      const dom = document.createElement("div");
      dom.className = "r-block";
      const head = document.createElement("div");
      head.className = "r-head";
      head.contentEditable = "false";
      const name = Object.assign(document.createElement("span"), { className: "r-name", textContent: "R" });
      const run = quickButton("Run", "", () => {
        const at = pos();
        if (running) void stopR();
        else if (at !== undefined) void runAt(at);
      }, "r-run");
      const state = Object.assign(document.createElement("span"), { className: "r-state" });
      state.setAttribute("role", "status");
      const data = quickButton("Data", "Read a data file, or attach a dataset to the report", () => {
        ensureIds();
        void dataDialog(String(current.attrs.uid));
      });
      const code = document.createElement("select");
      code.title = "Whether the PDF and the Word copy show this block's code";
      const plots = document.createElement("select");
      plots.title = "The size of this block's plots";
      for (const [v, [label]] of Object.entries(SIZES)) plots.append(new Option(`${label} plots`, v));
      code.addEventListener("change", () => setAttr("code", code.value));
      plots.addEventListener("change", () => setAttr("size", plots.value));
      head.append(name, run, state, data, code, plots);

      const content = document.createElement("div");
      content.className = "r-content";
      const foot = document.createElement("div");
      foot.className = "r-foot";
      foot.contentEditable = "false";
      dom.append(head, content, foot);

      head.addEventListener("mousedown", (e) => {
        if (e.target instanceof HTMLButtonElement || inMenu(e.target) || (e.target as Element).closest("button")) return;
        const at = pos();
        if (at === undefined) return;
        e.preventDefault();
        editor.view.focus();
        editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, at)));
      });

      let shown = "";
      const show = () => {
        const id = String(current.attrs.uid);
        const l = liveOf(id);
        const f = fresh.get(id) ?? (current.attrs.ran ? "fresh" : "new");
        const active = l.state === "running" || !!l.busy;
        const byDefault = getLayout()?.rShowCode;
        let hasPlot = !!current.attrs.size;
        current.forEach((n) => (hasPlot ||= n.type.name === "figure"));
        // Redrawn only when something it shows has changed.
        const key = JSON.stringify([l, f, running, byDefault, current.attrs.code, current.attrs.size, current.attrs.ran, hasPlot]);
        if (key === shown) return;
        shown = key;
        dom.classList.toggle("is-running", active);
        dom.classList.toggle("is-stale", !active && f === "stale");
        run.innerHTML = active ? `${ICONS.stop}Stop` : `${ICONS.run}Run`;
        run.title = active ? "Stop R" : keyText("Run this block, and first the blocks above it that haven't run yet (Ctrl+Enter)");
        run.disabled = running && !active;
        state.className = `r-state${l.state === "failed" ? " is-error" : f === "stale" ? " is-stale" : ""}`;
        state.textContent = active
          ? l.busy
            ? "Installing…"
            : "Running…"
          : l.state === "waiting"
            ? "Waiting"
            : l.state === "failed"
              ? "Error"
              : f === "stale"
                ? "Out of date"
                : f === "new"
                  ? "Not run yet"
                  : "";
        state.title = f === "stale" ? "The code, a block above it or a data file has changed since these results were made. Run it again." : "";
        setChoices(code, [["", byDefault ? "Default (code shown)" : "Default (code hidden)"], ["show", "Show code"], ["hide", "Hide code"]], current.attrs.code);
        if (plots.value !== current.attrs.size) plots.value = current.attrs.size;
        plots.hidden = !hasPlot;

        const parts: HTMLElement[] = [];
        if (l.busy) parts.push(Object.assign(document.createElement("div"), { className: "r-note", textContent: l.busy }));
        if (l.error && !l.busy) {
          const box = document.createElement("div");
          box.className = "r-error";
          const where = l.error.line ? `Error in line ${l.error.line}: ` : "";
          box.append(Object.assign(document.createElement("div"), { textContent: `${where}${l.error.message}` }));
          if (l.error.package) {
            const p = l.error.package;
            box.append(quickButton(`Install ${p}`, `Download the package ${p} from CRAN and install it, then run the block again. This uses the internet.`, () => void installPackage(id, p)));
          }
          parts.push(box);
        }
        for (const n of l.notes) {
          parts.push(Object.assign(document.createElement("div"), { className: `r-note is-${n.kind === "warning" ? "warning" : "message"}`, textContent: n.kind === "warning" ? `Warning: ${n.text}` : n.text }));
        }
        if (l.notes.length) parts.push(Object.assign(document.createElement("div"), { className: "r-foot-hint", textContent: "Warnings and messages are shown here only, not in the report." }));
        foot.replaceChildren(...parts);
        foot.hidden = !parts.length;
      };
      show();
      document.addEventListener(REDRAW, show);
      document.addEventListener("scrift:layout", show);
      const inside = (t: EventTarget | null) => t instanceof globalThis.Node && (head.contains(t) || foot.contains(t));
      return {
        dom,
        contentDOM: content,
        update: (n) => {
          if (n.type.name !== "rBlock") return false;
          current = n;
          show();
          return true;
        },
        stopEvent: (e) => inside(e.target) && !/^drag|^drop/.test(e.type),
        ignoreMutation: (m) => m.type !== "selection" && !content.contains(m.target),
        destroy: () => {
          document.removeEventListener(REDRAW, show);
          document.removeEventListener("scrift:layout", show);
        },
      };
    };
  },
});

/** Runs the block at a position. */
async function runAt(pos: number) {
  ensureIds();
  const n = hooks.editor.state.doc.nodeAt(pos);
  if (n?.type.name === "rBlock") await runR(String(n.attrs.uid));
}

const RSupport = Extension.create({
  name: "rSupport",
  addProseMirrorPlugins() {
    const key = new PluginKey<DecorationSet>("rColours");
    return [
      new Plugin<DecorationSet>({
        key,
        state: {
          init: (_, s: EditorState) => colours(s.doc),
          apply: (tr, old) => (tr.docChanged ? colours(tr.doc) : old),
        },
        props: { decorations: (s) => key.getState(s) },
      }),
    ];
  },
});

export const rExtensions = [RBlock, RCode, ROutput, RSupport];

// ---- Setting up ----

/**
 * With the cursor in the code, a figure, table or another R block would be
 * put in the middle of the script and cut it in two. The cursor first moves
 * to a new line below the block.
 */
function leaveCode() {
  const { state, view } = hooks.editor;
  const { $from } = state.selection;
  if ($from.parent.type.name !== "rCode") return;
  const after = $from.after($from.depth - 1);
  const tr = state.tr.insert(after, state.schema.nodes.paragraph.create());
  view.dispatch(tr.setSelection(TextSelection.create(tr.doc, after + 1)));
}
const INSERTS = "[data-panel=insert] button.rb:not([data-cmd=library]), #tp-insert, [data-cmd=toc], [data-cmd=lof], [data-cmd=lot], [data-cmd=bibliography]";

export function setupR(h: Hooks) {
  hooks = h;
  let timer = 0;
  h.editor.on("transaction", ({ transaction }) => {
    if (!transaction.docChanged) return;
    followEdits(transaction);
    window.clearTimeout(timer);
    timer = window.setTimeout(updateFreshness, 150);
  });
  document.addEventListener("click", (e) => e.target instanceof Element && e.target.closest(INSERTS) && leaveCode(), true);
  // The data may have been changed in another program meanwhile.
  window.addEventListener("focus", () => !running && void refreshFiles());
}

/** Another document is open (or none): forget the previous one's blocks. */
export function rDocumentOpened() {
  generation++;
  session = 0;
  doneHere.clear();
  live.clear();
  own.clear();
  filesNow = {};
  updateFreshness();
  redraw();
  const at = generation;
  const codes = [...new Set(codesOf(hooks.editor.state.doc).map((c) => c.code))].filter((c) => c.trim());
  if (!codes.length) return;
  void refreshFiles();
  void invoke<boolean[]>("r_approved", { codes })
    .then((known) => at === generation && codes.forEach((c, i) => known[i] && addOwn(c)))
    .catch(() => {});
}
