// Spell checking in the document's language. The webview's own checker
// ignores the editor's `lang` and guesses the language from the system and
// the text, so an English document on a Danish PC could be checked in Danish,
// also after spelling was turned off and on. Here the words go to the
// system's checker for exactly the document's language (Windows spell
// checker, macOS spell checker, Hunspell on Linux, see spell.rs), and
// misspellings get a red wavy line from the editor itself.
//
// If the system has no dictionary for the language, the webview's own
// checking is used as before.
//
// A part marked as being in the other language (language.ts) is checked in
// that one. Without a dictionary for it, that part is left alone.

import { Extension, type Editor } from "@tiptap/core";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";
import { invoke } from "@tauri-apps/api/core";
import { english, isWordIgnored, onProofingChange } from "./proofing";
import { ownLanguage } from "./language";

type Word = { from: number; to: number; word: string; lang: string };

const key = new PluginKey<DecorationSet>("spell");

/** Letters, with apostrophes inside a word (don't, children's). Hyphenated words are checked part by part. */
const WORD = /[\p{L}\p{M}]+(?:['’][\p{L}\p{M}]+)*/gu;
/** Marks whose text is not prose: inline code, and deleted text in track changes. */
const SKIP_MARKS = new Set(["code", "deletion"]);

let language = "en";
let enabled = true;
/** "own": Scrift's checker; "native": the webview's (no dictionary here); "unknown": not asked yet. */
let mode: "own" | "native" | "unknown" = "unknown";
/** Misspelled: `other` is the right spelling when only the English is wrong ("tumour" in an American text). */
type Wrong = { other: string | null };
/** Per language and English: word → misspelled, or null when it is right. */
const cache = new Map<string, Map<string, Wrong | null>>();
/** Languages this computer has no dictionary for, other than the document's. */
const noDictionary = new Set<string>();
/** The user's own words (Add to dictionary), kept on this computer. */
let own = new Set<string>();
let onNative: () => void = () => {};
let view: EditorView | null = null;
let timer = 0;
/** Where the user is typing: that word is not marked until they leave it. */
let typingAt = -1;

/** English is checked as British, American or either. */
function cacheKey(lang: string) {
  return lang === "da" ? lang : `${lang}|${english()}`;
}

function words(doc: PMNode): Word[] {
  const out: Word[] = [];
  doc.descendants((node, pos) => {
    if (node.type.spec.code) return false;
    if (!node.isTextblock) return true;
    const lang = ownLanguage(node) ?? language;
    let text = "";
    const starts: number[] = [];
    node.forEach((child, offset) => {
      const prose = child.isText && !child.marks.some((m) => SKIP_MARKS.has(m.type.name));
      const t = prose ? child.text! : "\u0000".repeat(child.nodeSize);
      for (let i = 0; i < t.length; i++) starts.push(pos + 1 + offset + i);
      text += t;
    });
    for (const m of text.matchAll(WORD)) {
      const i = m.index!;
      const before = text[i - 1] ?? " ";
      const after = text[i + m[0].length] ?? " ";
      // 3rd, x2, file.docx, user@mail, www.site.dk: not words to check.
      if (/[\p{N}_@/\\]/u.test(before) || /[\p{N}_@/\\]/u.test(after)) continue;
      if ((before === "." && /\p{L}/u.test(text[i - 2] ?? "")) || (after === "." && /\p{L}/u.test(text[i + m[0].length + 1] ?? ""))) continue;
      const word = m[0].replace(/’/g, "'");
      out.push({ from: starts[i], to: starts[i + m[0].length - 1] + 1, word, lang });
    }
    return false;
  });
  return out;
}

function decorations(state: EditorState, all: Word[]): DecorationSet {
  if (!enabled || mode !== "own") return DecorationSet.empty;
  const wrong = (w: Word) => cache.get(cacheKey(w.lang))?.get(w.word);
  const decos = all
    .filter((w) => wrong(w) && !isWordIgnored(w.word) && !inDictionary(w.word) && !(typingAt >= w.from && typingAt <= w.to))
    .map((w) => Decoration.inline(w.from, w.to, { class: "spell-error" }, { word: w.word, lang: w.lang, other: wrong(w)!.other }));
  return DecorationSet.create(state.doc, decos);
}

async function recheck() {
  const v = view;
  if (!v) return;
  if (!enabled || mode === "native") {
    v.dispatch(v.state.tr.setMeta(key, DecorationSet.empty).setMeta("addToHistory", false));
    return;
  }
  const lang = language;
  const side = english();
  const all = words(v.state.doc);
  // The document's language first: it decides whether Scrift checks at all.
  for (const l of new Set([lang, ...all.map((w) => w.lang)])) {
    if (l !== lang && noDictionary.has(l)) continue;
    let known = cache.get(cacheKey(l));
    if (!known) cache.set(cacheKey(l), (known = new Map()));
    const unknown = [...new Set(all.filter((w) => w.lang === l).map((w) => w.word))].filter((w) => !known.has(w));
    for (let i = 0; i < unknown.length; i += 5000) {
      const batch = unknown.slice(i, i + 5000);
      const wrong = await invoke<{ word: string; other: string | null }[] | null>("spell_check", { language: l, english: side, words: batch }).catch(() => null);
      if (wrong === null && l !== lang) {
        noDictionary.add(l);
        break;
      }
      if (wrong === null) {
        // No dictionary for this language on this system (or no checker at all).
        mode = "native";
        v.dispatch(v.state.tr.setMeta(key, DecorationSet.empty));
        onNative();
        return;
      }
      if (l === lang) mode = "own";
      const bad = new Map(wrong.map((w) => [w.word, { other: w.other }]));
      for (const w of batch) known.set(w, bad.get(w) ?? null);
    }
  }
  if (mode === "unknown") mode = "own";
  // The language or the text may have changed while we asked: then another check is on its way.
  if (lang !== language || side !== english() || view !== v) return;
  v.dispatch(v.state.tr.setMeta(key, decorations(v.state, words(v.state.doc))));
}

function schedule(delay = 300) {
  clearTimeout(timer);
  timer = window.setTimeout(() => void recheck(), delay);
}

export const SpellCheck = Extension.create({
  name: "spellCheck",
  addProseMirrorPlugins() {
    return [
      new Plugin<DecorationSet>({
        key,
        state: {
          init: () => DecorationSet.empty,
          apply(tr, set) {
            const next = tr.getMeta(key) as DecorationSet | undefined;
            if (next) return next;
            return tr.docChanged ? set.map(tr.mapping, tr.doc) : set;
          },
        },
        props: {
          decorations: (state) => key.getState(state),
        },
        view(v) {
          view = v;
          schedule(0);
          return {
            update(v, prev) {
              if (v.state.doc !== prev.doc) {
                const { empty, head } = v.state.selection;
                typingAt = empty ? head : -1;
                schedule();
              } else if (typingAt >= 0 && !v.state.selection.eq(prev.selection)) {
                // The cursor left the word being typed: mark it now if it is wrong.
                const at = v.state.selection.head;
                const $p = v.state.doc.resolve(typingAt);
                const word = $p.parent.isTextblock ? wordAround($p.parent.textContent, $p.parentOffset) : null;
                const start = typingAt - $p.parentOffset;
                if (!word || at < start + word[0] || at > start + word[1]) {
                  typingAt = -1;
                  schedule(0);
                }
              }
            },
            destroy() {
              if (view === v) view = null;
            },
          };
        },
      }),
    ];
  },
});

function wordAround(text: string, offset: number): [number, number] | null {
  let a = offset;
  let b = offset;
  while (a > 0 && /[\p{L}\p{M}'’]/u.test(text[a - 1])) a--;
  while (b < text.length && /[\p{L}\p{M}'’]/u.test(text[b])) b++;
  return a === b ? null : [a, b];
}

/**
 * Sets the language (the document's) and whether spelling is on. The
 * language is kept as given: turning spelling off and on does not change it.
 */
export function configureSpelling(opts: { language?: string; enabled?: boolean }) {
  const lang = opts.language === "da" ? "da" : opts.language ? "en" : language;
  if (lang !== language) {
    language = lang;
    // A language without a dictionary may have put us on the webview's
    // checker: ask again for the new one.
    if (mode === "native") mode = "unknown";
  }
  if (opts.enabled !== undefined) enabled = opts.enabled;
  schedule(0);
}

/** True when the webview's own checker is in use (no dictionary for the language here). */
export function usingNativeSpelling() {
  return mode === "native";
}

/** Called when Scrift falls back to the webview's checker, so the editor can turn it on. */
export function onNativeSpelling(f: () => void) {
  onNative = f;
}

/** A misspelled word in the text. `other`: right, but British in an American text or the other way round. */
export type Misspelling = Word & { other: string | null };

function toMisspelling(d: Decoration): Misspelling {
  return { from: d.from, to: d.to, ...(d.spec as { word: string; lang: string; other: string | null }) };
}

/** The misspelled word at a document position, if any. */
export function misspellingAt(editor: Editor, pos: number): Misspelling | null {
  const d = key.getState(editor.state)?.find(pos, pos)[0];
  return d ? toMisspelling(d) : null;
}

/** Every misspelled word that is marked now. */
export function misspellings(state: EditorState): Misspelling[] {
  return (key.getState(state)?.find() ?? []).map(toMisspelling);
}

/** What is wrong with it, in a sentence. */
export function misspellingMessage(m: Misspelling) {
  if (!m.other) return "Not in the dictionary";
  return english() === "us" ? "British spelling, but this document is in American English" : "American spelling, but this document is in British English";
}

export async function suggestions(word: string, lang = language): Promise<string[]> {
  try {
    return await invoke<string[]>("spell_suggest", { language: lang, english: english(), word });
  } catch {
    return [];
  }
}

/** Whether the user added this word to the dictionary. A word added in small letters also covers it with a capital. */
export function inDictionary(word: string) {
  const w = word.replace(/’/g, "'");
  const base = w.replace(/'s$/, "");
  return [w, base].some((x) => own.has(x) || own.has(x.toLowerCase()));
}

export function dictionaryWords() {
  return [...own];
}

/** Reads the words again: another window may have added some. */
export async function loadDictionary() {
  const words = await invoke<string[]>("get_dictionary").catch(() => null);
  if (!words || (words.length === own.size && words.every((w) => own.has(w)))) return;
  own = new Set(words);
  schedule(0);
}

export async function changeDictionary(word: string, remove = false) {
  own = new Set(await invoke<string[]>("change_dictionary", { word, remove }));
  schedule(0);
}

// Another English was chosen, or a word was ignored or restored.
onProofingChange(() => schedule(0));
