// Click the preview to jump to the text: Rust says which line of which block
// was typeset at the click, and this finds the same words in the editor.

import type { Editor } from "@tiptap/core";
import { NodeSelection, TextSelection } from "@tiptap/pm/state";
import type { Node as PMNode } from "@tiptap/pm/model";
import { invoke } from "@tauri-apps/api/core";

export type Hit = { block: number | null; text: string; offset: number; before: number; picture: boolean };

/** Typeset text has curly quotes, real dashes and its own spaces: compare without them. Keeps the length. */
function plain(s: string) {
  return s
    .replace(/[\u2018\u2019\u201a\u201b]/g, "'")
    .replace(/[\u201c\u201d\u201e\u201f\u00ab\u00bb]/g, '"')
    .replace(/[\u2010-\u2015\u2212]/g, "-")
    .replace(/\s/g, " ")
    .toLowerCase();
}

/** The text of a node and the document position of each of its characters. */
function textOf(node: PMNode, start: number) {
  let text = "";
  const at: number[] = [];
  node.descendants((n, pos) => {
    if (n.isText) {
      for (let i = 0; i < n.text!.length; i++) at.push(start + pos + i);
      text += n.text;
    } else if (n.isTextblock && text) {
      text += " ";
      at.push(start + pos);
    }
    return true;
  });
  return { text: plain(text), at };
}

/** The place in `text` of the words around the click, nearest to `expected`; -1 if they are not there. */
function find(text: string, hit: Hit, expected: number) {
  const chars = [...hit.text];
  const offset = chars.slice(0, hit.offset).join("").length;
  const line = plain(hit.text);
  // The whole line first, then less and less of it around the click: a line
  // can hold typeset things that are not in the text, such as [1].
  for (const reach of [Infinity, 30, 12, 0]) {
    let from = Math.max(0, offset - reach);
    let to = Math.min(line.length, offset + reach);
    // Whole words only.
    while (from > 0 && line[from - 1] !== " ") from--;
    while (to < line.length && line[to] !== " ") to++;
    const lead = line.slice(from, to).length - line.slice(from, to).trimStart().length;
    // A word split at the end of the line has a hyphen that is not in the text.
    const needle = line.slice(from, to).trim().replace(/-$/, "");
    if (needle.length < 2) continue;
    let best = -1;
    for (let i = text.indexOf(needle); i >= 0; i = text.indexOf(needle, i + 1)) {
      if (best < 0 || Math.abs(i - expected) < Math.abs(best - expected)) best = i;
    }
    if (best >= 0) return best + Math.max(0, Math.min(offset - from - lead, needle.length));
  }
  return -1;
}

/** Where a hit is in the document: a position in the text, or a node to select. */
export function placeOf(doc: PMNode, hit: Hit): { pos: number; node: boolean } | null {
  const starts: number[] = [];
  doc.forEach((_n, pos) => starts.push(pos));
  const block = hit.block !== null && hit.block < doc.childCount ? hit.block : null;
  if (hit.picture) {
    // A figure at the top of a page comes before its own place in the text.
    for (let i = block ?? 0; i < Math.min(doc.childCount, (block ?? 0) + 40); i++) {
      if (doc.child(i).type.name === "figure") return { pos: starts[i], node: true };
      // The plots of an R block are inside it.
      if (doc.child(i).type.name === "rBlock") {
        let plot = -1;
        doc.child(i).forEach((n, at) => {
          if (plot < 0 && n.type.name === "figure") plot = starts[i] + 1 + at;
        });
        if (plot >= 0) return { pos: plot, node: true };
      }
    }
  } else {
    if (block !== null) {
      const { text, at } = textOf(doc.child(block), starts[block] + 1);
      const i = find(text, hit, hit.before);
      if (i >= 0) return { pos: i < at.length ? at[i] : at[at.length - 1] + 1, node: false };
    }
    // Footnotes, captions and floating figures are typeset away from their
    // place in the text: look in the blocks around, nearest first.
    if (plain(hit.text).trim().length >= 4) {
      const middle = block ?? 0;
      const order = [...starts.keys()].filter((i) => i !== block).sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle));
      for (const i of order) {
        const { text, at } = textOf(doc.child(i), starts[i] + 1);
        // Only the line as a whole: single words are everywhere.
        const line = plain(hit.text).trim().replace(/-$/, "");
        const found = text.indexOf(line);
        if (found >= 0) return { pos: at[Math.min(found + hit.offset, at.length - 1)], node: false };
      }
    }
  }
  if (block === null) return null;
  return { pos: starts[block], node: !doc.child(block).isTextblock };
}

/** Clicks in the preview go to the text. `ready` is false while there is nothing to go to. */
export function setupPreviewClicks(preview: HTMLElement, editor: Editor, ready: () => boolean) {
  let down: [number, number] | null = null;
  preview.addEventListener("mousedown", (e) => (down = e.button === 0 ? [e.clientX, e.clientY] : null));
  preview.addEventListener("click", (e) => {
    const page = (e.target as HTMLElement).closest<HTMLElement>(".page");
    // Dragging is not a click.
    if (!page || !ready() || !down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4) return;
    const r = page.getBoundingClientRect();
    const number = [...preview.querySelectorAll(":scope > .page")].indexOf(page) + 1;
    void invoke<Hit | null>("locate_click", { page: number, x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height })
      .then((hit) => hit && goTo(editor, hit))
      .catch(() => {});
  });
}

export function goTo(editor: Editor, hit: Hit) {
  const { doc } = editor.state;
  const place = placeOf(doc, hit);
  if (!place) return;
  const selection = place.node && doc.nodeAt(place.pos)?.type.spec.selectable !== false ? NodeSelection.create(doc, place.pos) : TextSelection.near(doc.resolve(Math.min(place.pos + (place.node ? 1 : 0), doc.content.size)));
  editor.view.dispatch(editor.state.tr.setSelection(selection));
  editor.view.focus();
  const dom = selection instanceof NodeSelection ? editor.view.nodeDOM(place.pos) : editor.view.domAtPos(selection.from).node;
  const el = dom instanceof HTMLElement ? dom : dom?.parentElement;
  const scroller = el?.closest<HTMLElement>(".page-surface");
  if (!el || !scroller) return;
  // The line itself in the middle: a paragraph can be taller than the window.
  const box = scroller.getBoundingClientRect();
  const y = selection instanceof NodeSelection ? el.getBoundingClientRect().top + 60 : editor.view.coordsAtPos(selection.from).top;
  scroller.scrollBy({ top: y - box.top - box.height / 2 });
  el.classList.add("jumped-to");
  window.setTimeout(() => el.classList.remove("jumped-to"), 900);
}
