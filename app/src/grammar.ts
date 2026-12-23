// Grammar and style checking, next to spell checking (spell.ts). Paragraphs
// are sent to the checker in grammar.rs and problems get an underline: blue
// for grammar, dotted for style. Right-click shows what is wrong and the
// suggested fixes.
//
// The checker: Scrift's own, for English and Danish (scrift_core::grammar);
// or, chosen in Review → Grammar settings, a LanguageTool server running on
// this computer. Nothing is checked online.
//
// Only paragraphs that changed are checked again: results are kept per
// paragraph text. A little later the whole document is checked for things
// written in two ways ("follow-up" and "followup"); what that finds is
// marked as style.

import { Extension, type Editor } from "@tiptap/core";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";
import { invoke } from "@tauri-apps/api/core";
import { modal } from "./dialogs";
import { english, isIssueIgnored, onProofingChange } from "./proofing";
import { ownLanguage } from "./language";

export type Issue = {
  from: number;
  to: number;
  message: string;
  kind: "grammar" | "style";
  suggestions: string[];
  rule: string;
};

/** An issue placed in the document: positions are document positions. */
export type PlacedIssue = Issue & { docFrom: number; docTo: number; text: string; fixable: boolean };

type Paragraph = {
  text: string;
  /** The document's language, or the one the paragraph is marked with (language.ts). */
  lang: string;
  /** Document position of each character of `text`. */
  map: number[];
  /** Characters that stand for something that is not text (a citation, an equation). */
  atoms: Set<number>;
};

const key = new PluginKey<DecorationSet>("grammar");
/** Marks whose text is not prose: inline code, and deleted text in track changes. */
const SKIP_MARKS = new Set(["code", "deletion"]);
/** Stands for a citation, equation, footnote or other inline object (U+FFFC, which the checker skips). */
const ATOM = "\uFFFC";

const STORE_ON = "scrift-grammar";
const STORE_SERVER = "scrift-grammar-server";

let language = "en";
let enabled = localStorage.getItem(STORE_ON) !== "0";
/** "" = Scrift's own checker; otherwise a LanguageTool server on this computer. */
let server = localStorage.getItem(STORE_SERVER) ?? "";
if (!isLocal(server)) server = "";

/** Only servers on this computer: nothing is sent online. */
function isLocal(url: string) {
  return /^https?:\/\/(localhost|127\.0\.0\.1|\[::1\])(:\d+)?(\/\S*)?$/.test(url.trim());
}
/** Per checker and language: paragraph text → issues. */
const cache = new Map<string, Map<string, Issue[]>>();
/** What the check across the document found, by language and paragraph text. */
let across = new Map<string, Issue[]>();
/** The paragraphs it last looked at, so an unchanged document is not checked again. */
let acrossSeen = "";
let acrossTimer = 0;
let view: EditorView | null = null;
let timer = 0;
let running = false;
let again = false;
let typingAt = -1;
/** A message for the status bar, sent once per kind of problem. */
let notify: (text: string, error?: boolean) => void = () => {};
let lastNotice = "";
let onChange: () => void = () => {};

function cacheKey(lang = language) {
  return `${server || "scrift"}|${lang}|${english()}`;
}

function paragraphs(doc: PMNode): Paragraph[] {
  const out: Paragraph[] = [];
  doc.descendants((node, pos) => {
    if (node.type.spec.code) return false;
    if (!node.isTextblock) return true;
    let text = "";
    const map: number[] = [];
    const atoms = new Set<number>();
    node.forEach((child, offset) => {
      const at = pos + 1 + offset;
      if (child.isText) {
        if (child.marks.some((m) => m.type.name === "deletion")) return;
        if (child.marks.some((m) => SKIP_MARKS.has(m.type.name))) {
          atoms.add(text.length);
          map.push(at);
          text += ATOM;
          return;
        }
        const t = child.text!;
        for (let i = 0; i < t.length; i++) map.push(at + i);
        text += t;
      } else if (child.type.name === "hardBreak") {
        map.push(at);
        text += " ";
      } else {
        atoms.add(text.length);
        map.push(at);
        text += ATOM;
      }
    });
    if (/\p{L}/u.test(text)) out.push({ text, lang: ownLanguage(node) ?? language, map, atoms });
    return false;
  });
  return out;
}

function place(p: Paragraph, issue: Issue): PlacedIssue | null {
  if (issue.from < 0 || issue.to > p.text.length || issue.from >= issue.to) return null;
  const docFrom = p.map[issue.from];
  const docTo = p.map[issue.to - 1] + 1;
  let fixable = true;
  for (let i = issue.from; i < issue.to; i++) if (p.atoms.has(i)) fixable = false;
  // Text in between that is not part of the paragraph's text (deleted text in track changes).
  if (docTo - docFrom !== issue.to - issue.from) fixable = false;
  return { ...issue, docFrom, docTo, text: p.text.slice(issue.from, issue.to), fixable };
}

function decorations(state: EditorState, paras: Paragraph[]): DecorationSet {
  if (!enabled) return DecorationSet.empty;
  const decos: Decoration[] = [];
  for (const p of paras) {
    const own = cache.get(cacheKey(p.lang))?.get(p.text) ?? [];
    // One mark per place: a mistake in the sentence comes before consistency.
    const clear = (x: Issue) => own.every((o) => o.rule === "long_sentence" || x.to <= o.from || x.from >= o.to);
    for (const issue of [...own, ...(across.get(`${p.lang}|${p.text}`) ?? []).filter(clear)]) {
      const placed = place(p, issue);
      if (!placed || isIssueIgnored(issue.rule, placed.text)) continue;
      // The word being typed is not marked until the cursor leaves it.
      if (typingAt >= placed.docFrom && typingAt <= placed.docTo) continue;
      decos.push(
        Decoration.inline(placed.docFrom, placed.docTo, { class: issue.kind === "style" ? "style-issue" : "grammar-issue" }, { issue: placed }),
      );
    }
  }
  return DecorationSet.create(state.doc, decos);
}

function show(v: EditorView) {
  v.dispatch(v.state.tr.setMeta(key, decorations(v.state, paragraphs(v.state.doc))).setMeta("addToHistory", false));
}

function notice(text: string, error = false) {
  if (text === lastNotice) return;
  lastNotice = text;
  notify(text, error);
}

async function recheck() {
  const v = view;
  if (!v) return;
  if (!enabled) {
    v.dispatch(v.state.tr.setMeta(key, DecorationSet.empty).setMeta("addToHistory", false));
    return;
  }
  if (running) {
    again = true;
    return;
  }
  const k = cacheKey();
  // Paragraphs near the cursor first.
  const head = v.state.selection.head;
  const near = paragraphs(v.state.doc).sort((a, b) => distance(a, head) - distance(b, head));
  const jobs = [...new Set(near.map((p) => p.lang))].flatMap((lang) => {
    let known = cache.get(cacheKey(lang));
    if (!known) cache.set(cacheKey(lang), (known = new Map()));
    const texts = [...new Set(near.filter((p) => p.lang === lang).map((p) => p.text))].filter((t) => !known.has(t));
    return texts.length ? batches(texts).map((batch) => ({ lang, known, batch })) : [];
  });
  if (jobs.length) {
    running = true;
    try {
      for (const { lang, known, batch } of jobs) {
        const found = await invoke<Issue[][]>("grammar_check", { language: lang, english: english(), texts: batch, server: server || null });
        if (k !== cacheKey()) break;
        batch.forEach((t, j) => known.set(t, found[j] ?? []));
        if (view) show(view);
      }
      lastNotice = "";
    } catch (e) {
      const msg = String(e);
      notice(`Grammar: ${msg}`, true);
      // LanguageTool not running or busy: try again in a while.
      schedule(msg.includes("busy") ? 30_000 : 60_000);
    } finally {
      running = false;
    }
    if (again) {
      again = false;
      schedule();
      return;
    }
  }
  if (view === v && k === cacheKey()) show(v);
}

function distance(p: Paragraph, pos: number) {
  const a = p.map[0];
  const b = p.map[p.map.length - 1];
  return pos < a ? a - pos : pos > b ? pos - b : 0;
}

/**
 * Paragraphs to send at a time. LanguageTool's free service takes 20 KB a
 * check and 75 KB a minute, so its batches are small enough that what was
 * checked is kept when it says it is busy.
 */
function batches(texts: string[]): string[][] {
  const limit = server ? 14_000 : 200_000;
  const out: string[][] = [];
  let size = Infinity;
  for (const t of texts) {
    if (size + t.length > limit) {
      out.push([]);
      size = 0;
    }
    out[out.length - 1].push(t);
    size += t.length + 2;
  }
  return out;
}

/** Looks for things written in two ways in the whole document. */
async function recheckAcross() {
  const v = view;
  if (!v || !enabled) return;
  const paras = paragraphs(v.state.doc);
  const list = paras.map((p) => ({ language: p.lang, text: p.text }));
  const seen = JSON.stringify([english(), list]);
  if (seen === acrossSeen) return;
  const found = await invoke<Issue[][]>("consistency_check", { paragraphs: list, english: english() }).catch(() => null);
  // Edited meanwhile: another check is on its way.
  if (!found || view !== v) return;
  acrossSeen = seen;
  across = new Map(paras.map((p, i) => [`${p.lang}|${p.text}`, found[i] ?? []]));
  show(v);
}

/** Scrift's checker answers in milliseconds; LanguageTool is asked less often. */
function schedule(delay = server ? 2500 : 600) {
  clearTimeout(timer);
  timer = window.setTimeout(() => void recheck(), delay);
  clearTimeout(acrossTimer);
  acrossTimer = window.setTimeout(() => void recheckAcross(), Math.max(delay, 300) + 900);
}

export const GrammarCheck = Extension.create({
  name: "grammarCheck",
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
                // The cursor moved away from where the user typed: show what was held back.
                typingAt = -1;
                if (!running) show(v);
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

/** Sets the document's language. */
export function configureGrammar(opts: { language?: string }) {
  const lang = opts.language === "da" ? "da" : opts.language ? "en" : language;
  if (lang !== language) {
    language = lang;
    lastNotice = "";
  }
  schedule(0);
}

/** Where grammar messages go (the status bar). */
export function onGrammarNotice(f: (text: string, error?: boolean) => void) {
  notify = f;
}

/** Called when grammar checking is turned on or off (for the ribbon button). */
export function onGrammarChange(f: () => void) {
  onChange = f;
}

export function grammarEnabled() {
  return enabled;
}

export function setGrammarEnabled(on: boolean) {
  enabled = on;
  localStorage.setItem(STORE_ON, on ? "1" : "0");
  lastNotice = "";
  onChange();
  schedule(0);
}

function setServer(s: string) {
  server = s.trim();
  localStorage.setItem(STORE_SERVER, server);
  lastNotice = "";
  schedule(0);
}

/** The grammar issue at a document position, if any. */
export function grammarIssueAt(editor: Editor, pos: number): PlacedIssue | null {
  const set = key.getState(editor.state);
  const d = set?.find(pos, pos)[0];
  if (!d) return null;
  return { ...(d.spec as { issue: PlacedIssue }).issue, docFrom: d.from, docTo: d.to };
}

/** Every issue that is marked now. */
export function grammarIssues(state: EditorState): PlacedIssue[] {
  // An edit moves the marks before the next check has run.
  return (key.getState(state)?.find() ?? []).map((d) => ({ ...(d.spec as { issue: PlacedIssue }).issue, docFrom: d.from, docTo: d.to }));
}

/** Replaces the issue's text with a suggestion. */
export function applyFix(editor: Editor, issue: PlacedIssue, replacement: string) {
  editor
    .chain()
    .focus()
    .command(({ tr }) => {
      if (tr.doc.textBetween(issue.docFrom, issue.docTo) !== issue.text) return false;
      if (replacement) tr.insertText(replacement, issue.docFrom, issue.docTo);
      else {
        // Removing a word: take a space with it, so no double space is left.
        const before = tr.doc.textBetween(Math.max(0, issue.docFrom - 1), issue.docFrom);
        tr.delete(before === " " ? issue.docFrom - 1 : issue.docFrom, issue.docTo);
      }
      return true;
    })
    .run();
}

// Another English was chosen, or a problem was ignored or restored.
onProofingChange(() => schedule(0));

/** Review → Grammar settings. */
export function grammarSettingsDialog(onClose: () => void) {
  const { box, done } = modal("Grammar and style", onClose);
  const choice = server === "" ? "local" : "own";

  const on = document.createElement("label");
  on.className = "modal-row";
  const onBox = Object.assign(document.createElement("input"), { type: "checkbox", checked: enabled });
  on.append(onBox, "Check grammar and style while I write");

  const options = document.createElement("div");
  options.className = "grammar-options";
  const own = Object.assign(document.createElement("input"), {
    type: "text",
    className: "small-input",
    placeholder: "http://localhost:8081",
    value: choice === "own" ? server : "http://localhost:8081",
  });
  const radio = (value: string, title: string, text: string, extra?: HTMLElement) => {
    const label = document.createElement("label");
    label.className = "grammar-option";
    const input = Object.assign(document.createElement("input"), { type: "radio", name: "grammar-checker", value, checked: value === choice });
    const body = document.createElement("div");
    const strong = document.createElement("strong");
    strong.textContent = title;
    const p = document.createElement("p");
    p.className = "modal-note";
    p.textContent = text;
    body.append(strong, p);
    if (extra) body.append(extra);
    label.append(input, body);
    options.append(label);
    return input;
  };
  radio(
    "local",
    "Built in (English and Danish)",
    "Scrift's own checker: grammar, commas, punctuation and wordy phrases. Fast, and needs nothing installed.",
  );
  const ownRadio = radio(
    "own",
    "LanguageTool on this computer (English, Danish and more)",
    "Many more English rules. Needs LanguageTool's free server (and Java) installed and running on this computer. Its address:",
    own,
  );
  const offline = document.createElement("p");
  offline.className = "modal-note";
  offline.textContent = "Both check your text on this computer only. Nothing is sent online. Spelling is checked separately (Spell check).";
  own.addEventListener("focus", () => (ownRadio.checked = true));

  const link = document.createElement("p");
  link.className = "modal-note";
  const a = Object.assign(document.createElement("a"), { href: "#", textContent: "languagetool.org" });
  a.onclick = (e) => {
    e.preventDefault();
    void invoke("open_project_page", { page: "languagetool" });
  };
  link.append("LanguageTool is free and open source: ", a, ".");

  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const error = document.createElement("p");
  error.className = "modal-note";
  const save = Object.assign(document.createElement("button"), { className: "primary", textContent: "Done" });
  save.onclick = () => {
    const picked = (options.querySelector("input[name=grammar-checker]:checked") as HTMLInputElement | null)?.value ?? "local";
    let next = "";
    if (picked === "own") {
      next = own.value.trim();
      if (!isLocal(next)) {
        error.textContent = "Enter the address of LanguageTool on this computer, such as http://localhost:8081";
        own.focus();
        return;
      }
    }
    if (next !== server) setServer(next);
    if (onBox.checked !== enabled) setGrammarEnabled(onBox.checked);
    done();
  };
  foot.append(error, save);
  box.append(on, options, offline, link, foot);
  save.focus();
}
