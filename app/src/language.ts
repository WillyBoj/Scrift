// The language of a part of the document: a Danish summary in an English
// thesis, or an English abstract in a Danish one. The mark is an attribute
// (`lang`) on each paragraph, heading and caption of the part, so text
// typed into it, moved out of it or pasted from it keeps its language.
// It decides the spell check and grammar check, hyphenation and quotation
// marks in the PDF, and words such as "Figure"/"Figur"
// (core/src/language.rs reads the same attribute).

import { Extension, type Editor } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";

export type Lang = "en" | "da";

export const LANGUAGES: [Lang, string][] = [
  ["en", "English"],
  ["da", "Dansk"],
];

const TYPES = ["paragraph", "heading", "title", "figure", "tableCaption"];

export const PartLanguage = Extension.create({
  name: "partLanguage",
  addGlobalAttributes() {
    return [
      {
        types: TYPES,
        attributes: {
          lang: {
            default: null,
            parseHTML: (el: HTMLElement) => own(el.getAttribute("data-lang")),
            renderHTML: (attrs) => (attrs.lang ? { lang: attrs.lang, "data-lang": attrs.lang } : {}),
          },
        },
      },
    ];
  },
});

function own(value: unknown): Lang | null {
  return value === "da" || value === "en" ? value : null;
}

/** The language marked on this block itself, if any. */
export function ownLanguage(node: PMNode | null | undefined): Lang | null {
  return own(node?.attrs.lang);
}

/**
 * The language a whole block is in, if it is marked: its own, or for a
 * table, list or box the one all its text shares. As `of_block` in
 * core/src/language.rs.
 */
export function blockLanguage(node: PMNode): Lang | null {
  const mine = ownLanguage(node);
  if (mine || node.isTextblock) return mine;
  let found: Lang | null = null;
  let shared = true;
  node.descendants((child) => {
    if (!shared || child.type.spec.code) return false;
    if (!child.isTextblock) return true;
    if (!child.content.size) return false;
    const l = ownLanguage(child);
    if (!l || (found && found !== l)) shared = false;
    found = l;
    return false;
  });
  return shared ? found : null;
}

export type Scope = { from: number; to: number; name: string };

/** The section the cursor is in: its heading and all under it. Null before the first heading. */
export function sectionScope(editor: Editor): Scope | null {
  const { doc, selection } = editor.state;
  const at = selection.$from.index(0);
  let start = -1;
  let level = 0;
  for (let i = Math.min(at, doc.childCount - 1); i >= 0; i--) {
    const b = doc.child(i);
    if (b.type.name === "partStart" && i < at) return null;
    if (b.type.name === "heading") {
      start = i;
      level = b.attrs.level;
      break;
    }
  }
  if (start < 0) return null;
  let end = start + 1;
  while (end < doc.childCount) {
    const b = doc.child(end);
    if (b.type.name === "partStart" || (b.type.name === "heading" && b.attrs.level <= level)) break;
    end++;
  }
  let from = 0;
  for (let i = 0; i < start; i++) from += doc.child(i).nodeSize;
  let to = from;
  for (let i = start; i < end; i++) to += doc.child(i).nodeSize;
  return { from, to, name: doc.child(start).textContent.trim() || "Untitled section" };
}

/** The paragraphs with the cursor or the selection. */
export function selectionScope(editor: Editor): Scope {
  const { from, to, empty } = editor.state.selection;
  return { from, to, name: empty ? "This paragraph" : "Selected paragraphs" };
}

/** The language of the text at the cursor. */
export function languageAtCursor(editor: Editor, documentLang: Lang): Lang {
  const { $from } = editor.state.selection;
  for (let d = $from.depth; d > 0; d--) {
    const l = ownLanguage($from.node(d));
    if (l) return l;
  }
  return documentLang;
}

/** The one language all text in a range is in, or null if it has both. */
export function rangeLanguage(editor: Editor, scope: Scope, documentLang: Lang): Lang | null {
  const found = new Set<Lang>();
  editor.state.doc.nodesBetween(scope.from, scope.to, (node) => {
    if (TYPES.includes(node.type.name)) found.add(ownLanguage(node) ?? documentLang);
  });
  return found.size === 1 ? [...found][0] : null;
}

/** Marks everything in the range as being in `lang`. */
export function setLanguage(editor: Editor, scope: Scope, lang: Lang, documentLang: Lang) {
  const value = lang === documentLang ? null : lang;
  const { tr, doc } = editor.state;
  doc.nodesBetween(scope.from, scope.to, (node, pos) => {
    if (TYPES.includes(node.type.name) && ownLanguage(node) !== value) tr.setNodeAttribute(pos, "lang", value);
  });
  if (tr.docChanged) editor.view.dispatch(tr);
}
