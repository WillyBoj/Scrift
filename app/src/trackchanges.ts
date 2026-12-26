// Review → Track changes, as in Word. While it is on, typing is marked as
// inserted and deleting marks text as deleted instead of removing it, with
// who and when. Each change can be accepted or rejected, one by one or all
// at once. The PDF shows the text with every change accepted; the Word copy
// gets real Word tracked changes, and Word's come in as suggestions.
//
// How: after each edit (appendTransaction) the inserted text gets an
// "insertion" mark, and deleted text is put back with a "deletion" mark.
// Deleting your own suggested insertion really deletes it. Whole figures,
// tables and equations, code, and joining or splitting paragraphs, are not
// tracked.

import { Extension, Mark } from "@tiptap/core";
import type { Node as PMNode, Slice } from "@tiptap/pm/model";
import { Plugin, PluginKey, TextSelection, type EditorState, type Transaction } from "@tiptap/pm/state";
import { Mapping, ReplaceStep } from "@tiptap/pm/transform";
import { ySyncPluginKey } from "y-prosemirror";

export const NO_TRACK = "scrift-no-track";

/** A colour per author, so co-authors' changes are told apart. */
export function authorColour(author: string) {
  let h = 0;
  for (const c of author) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const hues = [350, 210, 140, 30, 275, 185, 10, 95];
  return `hsl(${hues[h % hues.length]} 70% 36%)`;
}

function when(date: string) {
  const d = new Date(date);
  return isNaN(d.getTime()) ? "" : d.toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
}

function changeMark(name: "insertion" | "deletion", tag: "ins" | "del", verb: string) {
  return Mark.create({
    name,
    inclusive: false,
    // Text can be both inserted (by one person) and deleted (by another).
    excludes: name,
    addAttributes: () => ({
      author: { default: "" },
      date: { default: "" },
    }),
    // Before the strikethrough rule, which takes every <del>.
    parseHTML: () => [{ tag: `${tag}[data-change]`, priority: 60, getAttrs: (el) => ({ author: (el as HTMLElement).dataset.author ?? "", date: (el as HTMLElement).dataset.date ?? "" }) }],
    renderHTML: ({ HTMLAttributes }) => {
      const author = String(HTMLAttributes.author ?? "");
      const date = String(HTMLAttributes.date ?? "");
      return [
        tag,
        {
          "data-change": name,
          "data-author": author,
          "data-date": date,
          class: `tc-${tag}`,
          style: `--tc: ${authorColour(author)}`,
          title: `${verb} by ${author || "someone"}${when(date) ? `, ${when(date)}` : ""}`,
        },
        0,
      ];
    },
  });
}

export const Insertion = changeMark("insertion", "ins", "Inserted");
export const Deletion = changeMark("deletion", "del", "Deleted");

/** One change in the document: a stretch of text inserted or deleted by one person. */
export interface Change {
  from: number;
  to: number;
  kind: "insertion" | "deletion";
  author: string;
  date: string;
}

/** Every change, in document order; neighbouring pieces by the same person are one change. */
export function listChanges(doc: PMNode): Change[] {
  const out: Change[] = [];
  doc.descendants((node, pos) => {
    if (!node.isInline) return true;
    for (const m of node.marks) {
      if (m.type.name !== "insertion" && m.type.name !== "deletion") continue;
      const kind = m.type.name as Change["kind"];
      const last = [...out].reverse().find((c) => c.kind === kind);
      if (last && last.to === pos && last.author === m.attrs.author) last.to = pos + node.nodeSize;
      else out.push({ from: pos, to: pos + node.nodeSize, kind, author: m.attrs.author, date: m.attrs.date });
    }
    return false;
  });
  return out.sort((a, b) => a.from - b.from || a.to - b.to);
}

/** Accepts (true) or rejects (false) the given changes in one step. */
function settle(state: EditorState, changes: Change[], accept: boolean): Transaction | null {
  if (!changes.length) return null;
  const tr = state.tr.setMeta(NO_TRACK, true);
  const ins = state.schema.marks.insertion;
  const del = state.schema.marks.deletion;
  // From the end, so earlier positions stay right.
  for (const c of [...changes].sort((a, b) => b.from - a.from)) {
    const removeText = (c.kind === "insertion") !== accept;
    if (removeText) tr.delete(c.from, c.to);
    else tr.removeMark(c.from, c.to, c.kind === "insertion" ? ins : del);
  }
  return tr;
}

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    trackChanges: {
      setTrackChanges: (on: boolean) => ReturnType;
      /** The change at the cursor, or every change in the selection. */
      acceptChange: () => ReturnType;
      rejectChange: () => ReturnType;
      acceptAllChanges: () => ReturnType;
      rejectAllChanges: () => ReturnType;
      /** Selects the next (or previous) change. */
      nextChange: (back?: boolean) => ReturnType;
    };
  }
  interface Storage {
    trackChanges: { on: boolean; author: string };
  }
}

/** The changes the selection touches (or the one at the cursor). */
export function changesAt(state: EditorState): Change[] {
  const { from, to, empty } = state.selection;
  return listChanges(state.doc).filter((c) => (empty ? c.from <= from && from <= c.to && (c.from < from || c.to > from || c.from === c.to) : c.to > from && c.from < to));
}

const key = new PluginKey("trackChanges");

export const TrackChanges = Extension.create({
  name: "trackChanges",

  addStorage: () => ({ on: false, author: "" }),

  addCommands() {
    return {
      setTrackChanges:
        (on) =>
        ({ editor }) => {
          editor.storage.trackChanges.on = on;
          editor.view.dispatch(editor.state.tr.setMeta(key, { on }));
          return true;
        },
      acceptChange:
        () =>
        ({ state, dispatch }) => {
          const tr = settle(state, changesAt(state), true);
          if (tr && dispatch) dispatch(tr);
          return !!tr;
        },
      rejectChange:
        () =>
        ({ state, dispatch }) => {
          const tr = settle(state, changesAt(state), false);
          if (tr && dispatch) dispatch(tr);
          return !!tr;
        },
      acceptAllChanges:
        () =>
        ({ state, dispatch }) => {
          const tr = settle(state, listChanges(state.doc), true);
          if (tr && dispatch) dispatch(tr);
          return !!tr;
        },
      rejectAllChanges:
        () =>
        ({ state, dispatch }) => {
          const tr = settle(state, listChanges(state.doc), false);
          if (tr && dispatch) dispatch(tr);
          return !!tr;
        },
      nextChange:
        (back = false) =>
        ({ state, dispatch, view }) => {
          const all = listChanges(state.doc);
          if (!all.length) return false;
          const { from, to } = state.selection;
          const target = back ? [...all].reverse().find((c) => c.to < from) ?? all[all.length - 1] : all.find((c) => c.from > from || (c.from === from && c.to > to)) ?? all[0];
          if (dispatch) {
            dispatch(state.tr.setSelection(TextSelection.create(state.doc, target.from, target.to)).scrollIntoView());
            view.focus();
          }
          return true;
        },
    };
  },

  addProseMirrorPlugins() {
    const storage = this.storage;
    // Text typed during composition (accents, IME) is marked once it is done.
    let pending: { from: number; to: number }[] = [];
    return [
      new Plugin({
        key,
        props: {
          handleDOMEvents: {
            compositionend: (view) => {
              setTimeout(() => view.dispatch(view.state.tr.setMeta("scrift-flush", true)), 0);
              return false;
            },
          },
        },
        appendTransaction(trs, oldState, newState) {
          // Keep remembered composition text in step with the document.
          for (const tr of trs) pending = pending.map((r) => ({ from: tr.mapping.map(r.from, 1), to: tr.mapping.map(r.to, -1) })).filter((r) => r.to > r.from);
          if (!storage.on) {
            pending = [];
            return null;
          }
          const author = storage.author || "Me";
          // To the minute, as Word does: otherwise each letter typed would be a
          // change of its own, in the document and in the Word copy.
          const date = `${new Date().toISOString().slice(0, 16)}:00.000Z`;
          const ins = newState.schema.marks.insertion.create({ author, date });
          const del = newState.schema.marks.deletion;
          const tracked = trs.filter(
            (tr) => tr.docChanged && !tr.getMeta(NO_TRACK) && !tr.getMeta(ySyncPluginKey) && !tr.getMeta("history$") && !tr.getMeta("appendedTransaction"),
          );
          const composing = trs.some((tr) => tr.getMeta("composition"));

          // What was inserted and deleted, in positions of the new document.
          const insertions: { from: number; to: number }[] = [];
          const deletions: { at: number; slice: Slice; backspace: boolean; pure: boolean }[] = [];
          trs.forEach((tr, t) => {
            if (!tracked.includes(tr)) return;
            tr.steps.forEach((step, i) => {
              if (!(step instanceof ReplaceStep)) return;
              const after = new Mapping();
              after.appendMapping(tr.mapping.slice(i + 1));
              for (const later of trs.slice(t + 1)) after.appendMapping(later.mapping);
              const { from, to, slice } = step as unknown as { from: number; to: number; slice: Slice };
              if (slice.size > 0) {
                const a = after.mapResult(from, 1);
                const b = after.mapResult(from + slice.size, -1);
                if (b.pos > a.pos) (composing ? pending : insertions).push({ from: a.pos, to: b.pos });
              }
              if (to > from && !composing) {
                const docBefore = tr.docs[i];
                // Code (Typst, R) can't carry change marks: edited directly.
                if (docBefore.resolve(from).parent.type.spec.code) return;
                const removed = docBefore.slice(from, to);
                if (!trackable(removed, author)) return;
                const at = after.mapResult(from, -1);
                if (at.deleted) return;
                const sel = (t === 0 && i === 0 ? oldState : null)?.selection;
                deletions.push({ at: at.pos, slice: removed, backspace: !!sel && sel.empty && sel.from === to, pure: slice.size === 0 });
              }
            });
          });
          if (!composing && pending.length) {
            insertions.push(...pending);
            pending = [];
          }
          if (!insertions.length && !deletions.length) return null;

          const fix = newState.tr.setMeta(NO_TRACK, true);
          // Inserted text: marked as this person's insertion.
          for (const r of insertions) {
            const from = fix.mapping.map(r.from, 1);
            const to = fix.mapping.map(r.to, -1);
            if (to <= from) continue;
            fix.removeMark(from, to, del);
            fix.addMark(from, to, ins);
          }
          // Deleted text: put back, marked as deleted. Own suggestions go for good.
          let cursor: number | null = null;
          for (const d of deletions) {
            const at = fix.mapping.map(d.at, -1);
            const before = fix.doc.content.size;
            fix.replace(at, at, d.slice);
            const end = at + (fix.doc.content.size - before);
            const own: { from: number; to: number }[] = [];
            fix.doc.nodesBetween(at, end, (node, pos) => {
              if (!node.isInline) return true;
              const from = Math.max(pos, at);
              const to = Math.min(pos + node.nodeSize, end);
              const insMark = node.marks.find((m) => m.type.name === "insertion");
              if (insMark && insMark.attrs.author === author) own.push({ from, to });
              else if (!node.marks.some((m) => m.type.name === "deletion")) fix.addMark(from, to, del.create({ author, date }));
              return false;
            });
            let gone = 0;
            for (const o of own.reverse()) {
              fix.delete(o.from, o.to);
              gone += o.to - o.from;
            }
            // Backspace leaves the cursor before the deleted text, Delete after
            // it. (Typing over a selection leaves it after the typing.)
            if (deletions.length === 1 && d.pure) cursor = d.backspace ? at : end - gone;
          }
          if (cursor !== null) fix.setSelection(TextSelection.create(fix.doc, Math.min(cursor, fix.doc.content.size)));
          return fix;
        },
      }),
    ];
  },
});

/** Whether a deletion is kept as a suggestion (see the top of the file). */
function trackable(removed: Slice, author: string) {
  let text = false;
  let others = false;
  let blocks = false;
  removed.content.descendants((node) => {
    if (node.isBlock && !node.isTextblock && !["bulletList", "orderedList", "listItem", "blockquote", "taskList", "taskItem"].includes(node.type.name)) blocks = true;
    if (node.isInline) {
      text = true;
      const insMark = node.marks.find((m) => m.type.name === "insertion");
      if (!insMark || insMark.attrs.author !== author) others = true;
    }
    return true;
  });
  // Whole figures, tables, equations: deleted as usual. Only paragraph
  // breaks: joined as usual. Only own suggested text: really deleted.
  return !blocks && text && others;
}
