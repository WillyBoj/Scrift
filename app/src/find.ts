// Find and replace (Ctrl+F / Ctrl+H): highlights every match, steps through
// them, and replaces one or all. Searches all text, including captions and
// table cells. Matches do not cross paragraph boundaries.

import { Extension, type Editor } from "@tiptap/core";
import { Plugin, PluginKey, TextSelection, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";

type Match = { from: number; to: number };
type FindState = { query: string; caseSensitive: boolean; wholeWord: boolean; matches: Match[]; current: number };

const key = new PluginKey<FindState>("find");
const empty: FindState = { query: "", caseSensitive: false, wholeWord: false, matches: [], current: -1 };

function escapeRegExp(s: string) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

function search(doc: PMNode, query: string, caseSensitive: boolean, wholeWord: boolean): Match[] {
  if (!query) return [];
  const pattern = escapeRegExp(query);
  const re = new RegExp(wholeWord ? `(?<![\\p{L}\\p{N}_])${pattern}(?![\\p{L}\\p{N}_])` : pattern, caseSensitive ? "gu" : "giu");
  const matches: Match[] = [];
  doc.descendants((node, pos) => {
    if (!node.isTextblock) return true;
    // Text of the paragraph, with the document position of each character.
    let text = "";
    const positions: number[] = [];
    node.forEach((child, offset) => {
      const start = pos + 1 + offset;
      if (child.isText) {
        for (let i = 0; i < child.text!.length; i++) positions.push(start + i);
        // Text marked as deleted (track changes) is not there to be found:
        // replacing it would add the replacement again and again.
        const deleted = child.marks.some((m) => m.type.name === "deletion");
        text += deleted ? "\u0000".repeat(child.text!.length) : child.text;
      } else {
        positions.push(start);
        text += "\u0000"; // line breaks and other inline items never match
      }
    });
    for (const m of text.matchAll(re)) {
      if (!m[0].length) continue;
      const from = positions[m.index!];
      const to = positions[m.index! + m[0].length - 1] + 1;
      matches.push({ from, to });
    }
    return false;
  });
  return matches;
}

function recompute(state: FindState, doc: PMNode, cursor: number): FindState {
  const matches = search(doc, state.query, state.caseSensitive, state.wholeWord);
  let current = matches.findIndex((m) => m.from >= cursor);
  if (current < 0) current = matches.length ? 0 : -1;
  return { ...state, matches, current };
}

export const FindReplace = Extension.create({
  name: "findReplace",
  addProseMirrorPlugins() {
    return [
      new Plugin<FindState>({
        key,
        state: {
          init: () => empty,
          apply(tr, value, _old, newState) {
            const meta = tr.getMeta(key) as Partial<FindState> | undefined;
            if (meta) return recompute({ ...value, ...meta }, newState.doc, newState.selection.from);
            if (tr.docChanged && value.query) {
              const next = recompute(value, newState.doc, newState.selection.from);
              return next;
            }
            return value;
          },
        },
        props: {
          decorations(state) {
            const s = key.getState(state);
            if (!s || !s.matches.length) return DecorationSet.empty;
            return DecorationSet.create(
              state.doc,
              s.matches.map((m, i) =>
                Decoration.inline(m.from, m.to, { class: i === s.current ? "find-match current" : "find-match" }),
              ),
            );
          },
        },
      }),
    ];
  },
});

export function findState(state: EditorState): FindState {
  return key.getState(state) ?? empty;
}

export function setSearch(editor: Editor, opts: Partial<Pick<FindState, "query" | "caseSensitive" | "wholeWord">>) {
  editor.view.dispatch(editor.state.tr.setMeta(key, opts));
}

/** Scrolls the editor so the current match is in view, centred if it was off screen or under the find bar. */
export function scrollToCurrent(editor: Editor) {
  const el = editor.view.dom.querySelector<HTMLElement>(".find-match.current");
  if (!el) return;
  const pane = el.closest<HTMLElement>(".editor-pane");
  const r = el.getBoundingClientRect();
  if (pane) {
    const p = pane.getBoundingClientRect();
    const bar = pane.querySelector<HTMLElement>(".find-bar");
    const top = p.top + (bar && !bar.hidden ? bar.getBoundingClientRect().height + 16 : 0);
    if (r.top >= top && r.bottom <= p.bottom - 8 && r.left >= p.left && r.right <= p.right) return;
  }
  el.scrollIntoView({ block: "center", inline: "nearest" });
}

function select(editor: Editor, index: number) {
  const s = findState(editor.state);
  const m = s.matches[index];
  if (!m) return;
  const tr = editor.state.tr
    .setMeta(key, { current: index } as Partial<FindState>)
    .setSelection(TextSelection.create(editor.state.doc, m.from, m.to));
  // recompute() would reset `current` from the cursor, which is the match start: same index.
  // No tr.scrollIntoView(): ProseMirror would scroll the match just to the edge, under the find bar.
  editor.view.dispatch(tr);
  scrollToCurrent(editor);
}

/** Next (or previous) match: selects it, scrolls to it and marks it as the current one. */
export function findNext(editor: Editor, backwards = false) {
  const s = findState(editor.state);
  if (!s.matches.length) return;
  const n = s.matches.length;
  const { from, to } = editor.state.selection;
  const cur = s.matches[s.current];
  // The current match only counts as visited once it is selected; until then
  // (just after typing, or after a replace) Next goes to it first.
  const onCurrent = !!cur && cur.from === from && cur.to === to;
  let next: number;
  if (!backwards) next = s.current < 0 ? 0 : onCurrent ? (s.current + 1) % n : s.current;
  else if (onCurrent) next = (s.current - 1 + n) % n;
  else {
    // The last match before the cursor, or the last one in the document.
    let i = n - 1;
    while (i >= 0 && s.matches[i].from >= from) i--;
    next = i >= 0 ? i : n - 1;
  }
  select(editor, next);
}

/** Replaces the current match (keeping its formatting) and moves on to the next one. */
export function replaceCurrent(editor: Editor, replacement: string) {
  const s = findState(editor.state);
  const m = s.matches[s.current];
  if (!m) return;
  const tr = editor.state.tr;
  if (replacement) tr.insertText(replacement, m.from, m.to);
  else tr.delete(m.from, m.to);
  tr.setSelection(TextSelection.create(tr.doc, m.from + replacement.length));
  editor.view.dispatch(tr);
  // The search ran again on the changed text and `current` is now the first
  // match after the replaced one: go there (wrapping round at the end).
  const after = findState(editor.state);
  if (after.matches.length) select(editor, after.current);
}

/** Replaces every match as one undoable step. Returns how many. */
export function replaceAll(editor: Editor, replacement: string): number {
  const s = findState(editor.state);
  if (!s.matches.length) return 0;
  const tr = editor.state.tr;
  // From the end, so earlier positions stay valid.
  for (const m of [...s.matches].reverse()) {
    if (replacement) tr.insertText(replacement, m.from, m.to);
    else tr.delete(m.from, m.to);
  }
  editor.view.dispatch(tr);
  return s.matches.length;
}
