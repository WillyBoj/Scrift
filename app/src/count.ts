// Word and character counts, Word-style, with a choice of which parts of
// the document count. Whole sections are left out by marking their heading
// "not counted" (saved in the document); the front page, captions and
// tables are switched on or off in the dialog (saved in its settings).

import type { Editor } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { invoke } from "@tauri-apps/api/core";
import { targets } from "./references";

export type Counts = { words: number; noSpaces: number; withSpaces: number; paragraphs: number };
type Part = { id: string; label: string; counts: Counts; on: boolean; headingPos?: number };
export type CountResult = { total: Counts; parts: Part[]; partial: boolean };

/** Kinds of content that can be left out as a whole (document settings). */
export const KINDS = ["front", "captions", "tables"] as const;
export type Kind = (typeof KINDS)[number];

const zero = (): Counts => ({ words: 0, noSpaces: 0, withSpaces: 0, paragraphs: 0 });

function add(c: Counts, text: string) {
  const t = text.replace(/\s+/g, " ").trim();
  if (!t) return;
  c.words += t.split(" ").length;
  c.noSpaces += t.replace(/ /g, "").length;
  c.withSpaces += t.length;
  c.paragraphs += 1;
}

function sum(into: Counts, c: Counts) {
  into.words += c.words;
  into.noSpaces += c.noSpaces;
  into.withSpaces += c.withSpaces;
  into.paragraphs += c.paragraphs;
}

/** A textblock's text, with citations and cross-references as printed. */
function blockText(node: PMNode, refName: (label: string) => string) {
  // Text marked as deleted (track changes) is not counted, as in Word.
  let out = "";
  node.forEach((child) => {
    if (child.marks.some((m) => m.type.name === "deletion")) return;
    if (child.isText) out += child.text ?? "";
    else if (child.type.name === "citation") out += "[1]";
    else if (child.type.name === "crossRef") out += refName(child.attrs.target);
    else if (child.type.name === "hardBreak") out += " ";
    else if (child.isTextblock || child.childCount) out += " " + blockText(child, refName);
  });
  return out;
}

/**
 * Counts the document. Sections follow top-level (Heading 1) headings; a
 * heading marked not counted leaves out everything until the next heading
 * of the same or a higher level.
 */
export function countDocument(doc: PMNode, excluded: Set<Kind>, refName: (label: string) => string): CountResult {
  const front: Part = { id: "front", label: "Title and front page", counts: zero(), on: !excluded.has("front") };
  const captions: Part = { id: "captions", label: "Figure and table captions", counts: zero(), on: !excluded.has("captions") };
  const tables: Part = { id: "tables", label: "Tables", counts: zero(), on: !excluded.has("tables") };
  const sections: Part[] = [];
  let current = front;
  let skipLevel: number | null = null;
  const numbers = new Map(targets(doc).map((t) => [t.pos, t.number]));
  const total = zero();
  let partial = !front.on || !captions.on || !tables.on;

  doc.forEach((block, offset) => {
    if (block.type.name === "heading") {
      const level = block.attrs.level as number;
      if (skipLevel !== null && level <= skipLevel) skipLevel = null;
      if (level === 1) {
        current = {
          id: `h:${offset}`,
          label: `${numbers.get(offset) ?? ""} ${block.textContent}`.trim(),
          counts: zero(),
          on: !block.attrs.noCount,
          headingPos: offset,
        };
        sections.push(current);
      }
      if (block.attrs.noCount && skipLevel === null) skipLevel = level;
    }
    const skipped = skipLevel !== null;
    if (skipped) partial = true;

    // Walk the block's text, sorting captions and tables out of the body.
    const visit = (node: PMNode, where: "body" | "captions" | "tables") => {
      if (node.type.spec.code) return; // Typst and R code, not prose
      if (node.isTextblock) {
        const target = where === "captions" ? captions : where === "tables" ? tables : current;
        const c = zero();
        add(c, blockText(node, refName));
        sum(target.counts, c);
        if (!skipped && target.on) sum(total, c);
        return;
      }
      node.forEach((child) => {
        const name = node.type.name;
        const childName = child.type.name;
        let next = where;
        if (name === "figure" || childName === "figure" || childName === "tableCaption") next = "captions";
        else if (childName === "table") next = "tables";
        visit(child, next);
      });
    };
    if (block.type.name === "figure") visit(block, "captions");
    else visit(block, "body");
  });

  return { total, parts: [front, ...sections, captions, tables], partial };
}

const fmt = (n: number) => n.toLocaleString("en-US");

export function statusLabel(r: CountResult) {
  return `${fmt(r.total.words)} words${r.partial ? " (selected parts)" : ""}`;
}

/** Opens the Word count dialog. */
export function countDialog(
  editor: Editor,
  getExcluded: () => Set<Kind>,
  setExcluded: (s: Set<Kind>) => Promise<void>,
  refName: (label: string) => string,
  onChange: () => void,
) {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Word count");
  backdrop.append(box);
  document.body.append(backdrop);
  const close = () => {
    backdrop.remove();
    editor.commands.focus();
  };
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const draw = () => {
    const r = countDocument(editor.state.doc, getExcluded(), refName);
    box.replaceChildren();
    const head = document.createElement("div");
    head.className = "modal-head";
    head.innerHTML = `<strong>Word count</strong>`;
    const x = Object.assign(document.createElement("button"), { className: "small", textContent: "×", title: "Close (Esc)" });
    x.onclick = close;
    head.append(x);

    const tiles = document.createElement("div");
    tiles.className = "count-tiles";
    for (const [n, label] of [
      [r.total.words, "Words"],
      [r.total.noSpaces, "Characters (no spaces)"],
      [r.total.withSpaces, "Characters (with spaces)"],
      [r.total.paragraphs, "Paragraphs"],
    ] as const) {
      const t = document.createElement("div");
      t.className = "count-tile";
      t.innerHTML = `<b></b><span></span>`;
      t.querySelector("b")!.textContent = fmt(n);
      t.querySelector("span")!.textContent = label;
      tiles.append(t);
    }

    const h = document.createElement("div");
    h.className = "count-heading";
    h.textContent = "Count these parts";
    const list = document.createElement("div");
    list.className = "count-parts";
    for (const p of r.parts) {
      if (p.counts.words === 0 && p.id !== "front" && !p.headingPos) continue;
      const label = document.createElement("label");
      label.className = "count-part";
      const box2 = Object.assign(document.createElement("input"), { type: "checkbox", checked: p.on });
      const name = Object.assign(document.createElement("span"), { className: "label", textContent: p.label, title: p.label });
      const n = Object.assign(document.createElement("span"), { className: "n", textContent: fmt(p.counts.words) });
      label.append(box2, name, n);
      box2.addEventListener("change", async () => {
        if (p.headingPos !== undefined) {
          const node = editor.state.doc.nodeAt(p.headingPos);
          if (node) editor.view.dispatch(editor.state.tr.setNodeMarkup(p.headingPos, undefined, { ...node.attrs, noCount: !box2.checked }));
        } else {
          const s = new Set(getExcluded());
          if (box2.checked) s.delete(p.id as Kind);
          else s.add(p.id as Kind);
          await setExcluded(s);
        }
        onChange();
        draw();
      });
      list.append(label);
    }

    const foot = document.createElement("div");
    foot.className = "modal-foot";
    const note = document.createElement("p");
    note.className = "modal-note";
    note.textContent =
      "Saved with the document. A section left out here is marked “not counted” at its heading; you can also do this for a single subsection. The reference list and Typst code are never counted.";
    const done = Object.assign(document.createElement("button"), { className: "primary", textContent: "Done" });
    done.onclick = close;
    foot.append(note, done);
    box.append(head, tiles, h, list, foot);
    done.focus();
  };
  draw();
}

/** Loads and saves the document's count settings. */
export async function loadExcluded(): Promise<Set<Kind>> {
  const list = await invoke<string[]>("get_count_exclude").catch(() => []);
  return new Set<Kind>(list.filter((k): k is Kind => (KINDS as readonly string[]).includes(k)) as Kind[]);
}

export async function saveExcluded(s: Set<Kind>) {
  await invoke("set_count_exclude", { exclude: [...s] });
}
