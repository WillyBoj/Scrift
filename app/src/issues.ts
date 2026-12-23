// The list of everything the checkers found (Review → Go through issues,
// F7), like the Editor pane in Word: spelling, grammar, style and
// consistency in the order of the text. The one that is open shows what is
// wrong and can be fixed or ignored; then the next one opens.

import type { Editor } from "@tiptap/core";
import { TextSelection, type EditorState } from "@tiptap/pm/state";
import { abbreviationIssues, ignoreAbbreviation } from "./abbreviations";
import { applyFix, grammarIssues, type PlacedIssue } from "./grammar";
import { ignoredList, ignoreIssue, ignoreRule, ignoreWord, onProofingChange } from "./proofing";
import { changeDictionary, misspellingMessage, misspellings, suggestions } from "./spell";
import { button } from "./ui";

type Kind = "spelling" | "grammar" | "style" | "consistency";
type Listed = {
  kind: Kind;
  from: number;
  to: number;
  text: string;
  message: string;
  /** The rule that found it; none for spelling. */
  rule: string | null;
  /** Suggested replacements; null: ask the dictionary when it is opened. */
  fixes: string[] | null;
  fixable: boolean;
  /** For the dictionary to ask, when it is a misspelled word. */
  lang: string;
};

const KINDS: [Kind, string][] = [
  ["spelling", "Spelling"],
  ["grammar", "Grammar"],
  ["style", "Style"],
  ["consistency", "Consistency"],
];
/** Rows drawn at a time: a long thesis can have thousands. */
const MOST = 200;

let editor: Editor;
let pane: HTMLElement;
let status: (text: string, error?: boolean) => void = () => {};
let all: Listed[] = [];
/** The kind shown; null: every kind. */
let only: Kind | null = null;
/** The open issue: kept by its place, so it is still open after a check. */
let open: { from: number; key: string } | null = null;
/** After a fix or Ignore: open the first issue from this place on. */
let nextFrom: number | null = null;
let showIgnored = false;
let timer = 0;
let drawn = "";

const keyOf = (i: Listed) => `${i.rule ?? "spelling"}\u0001${i.text}`;

/** Grammar, style, consistency and abbreviations. */
const found = (state: EditorState): PlacedIssue[] => [...grammarIssues(state), ...abbreviationIssues(state)];

function collect(state: EditorState): Listed[] {
  const spelling = misspellings(state).map(
    (m): Listed => ({ kind: "spelling", from: m.from, to: m.to, text: m.word, message: misspellingMessage(m), rule: null, fixes: null, fixable: true, lang: m.lang }),
  );
  const rest = found(state).map(
    (i): Listed => ({
      kind: i.rule.startsWith("doc.") ? "consistency" : i.kind,
      from: i.docFrom,
      to: i.docTo,
      text: i.text,
      message: i.message,
      rule: i.rule,
      fixes: i.suggestions,
      fixable: i.fixable,
      lang: "",
    }),
  );
  // "followup", when the rest says "follow-up": one issue, with the better fix.
  const covered = (m: Listed) => rest.some((i) => i.kind === "consistency" && i.from <= m.from && i.to >= m.to);
  return [...spelling.filter((m) => !covered(m)), ...rest].sort((a, b) => a.from - b.from || a.to - b.to);
}

const shown = () => all.filter((i) => !only || i.kind === only);

function current(): Listed | undefined {
  const o = open;
  if (!o) return undefined;
  return shown().find((i) => i.from === o.from && keyOf(i) === o.key);
}

export function setupIssues(ed: Editor, el: HTMLElement, setStatus: typeof status) {
  editor = ed;
  pane = el;
  status = setStatus;
  editor.on("transaction", ({ transaction }) => {
    // Edits elsewhere move the open issue along.
    if (open && transaction.docChanged) open.from = transaction.mapping.map(open.from);
    if (nextFrom !== null && transaction.docChanged) nextFrom = transaction.mapping.map(nextFrom);
    if (!pane.hidden) refresh();
  });
  onProofingChange(() => !pane.hidden && refresh());
  // A click in the list leaves the cursor in the text.
  pane.addEventListener("mousedown", (e) => {
    if (!(e.target as HTMLElement).closest("input, select")) e.preventDefault();
  });
}

function refresh() {
  clearTimeout(timer);
  timer = window.setTimeout(() => {
    all = collect(editor.state);
    if (nextFrom !== null) {
      const at = nextFrom;
      nextFrom = null;
      const next = shown().find((i) => i.from >= at) ?? shown()[0];
      if (next) return openIssue(next);
      open = null;
    }
    draw();
  }, 120);
}

export function toggleIssues(show = pane.hidden) {
  pane.hidden = !show;
  if (!show) return;
  open = null;
  drawn = "";
  all = collect(editor.state);
  draw();
}

/** F7: opens the list, or goes to the next issue (Shift: the one before). */
export function nextIssue(back = false) {
  if (pane.hidden) toggleIssues(true);
  step(back);
}

function step(back = false) {
  const list = shown();
  if (!list.length) {
    open = null;
    draw();
    return;
  }
  const now = current();
  if (now) {
    const i = list.indexOf(now) + (back ? -1 : 1);
    openIssue(list[(i + list.length) % list.length]);
    return;
  }
  const at = editor.state.selection.from;
  openIssue((back ? [...list].reverse().find((i) => i.to <= at) : list.find((i) => i.from >= at)) ?? list[back ? list.length - 1 : 0]);
}

/** Opens an issue in the list and selects its text. */
function openIssue(i: Listed) {
  open = { from: i.from, key: keyOf(i) };
  const { state, view } = editor;
  if (i.to <= state.doc.content.size) {
    view.dispatch(state.tr.setSelection(TextSelection.create(state.doc, i.from, i.to)));
    view.focus();
    const dom = view.domAtPos(i.from).node;
    (dom instanceof Element ? dom : dom.parentElement)?.scrollIntoView({ block: "center" });
  }
  draw();
}

/** Replaces the issue's text; with `everywhere`, all with the same problem and text. */
function fix(i: Listed, replacement: string, everywhere = false) {
  nextFrom = i.from;
  open = null;
  if (!everywhere && i.rule) {
    const issue = found(editor.state).find((g) => g.docFrom === i.from && g.rule === i.rule);
    if (issue) applyFix(editor, issue, replacement);
    return;
  }
  const places = everywhere ? all.filter((x) => keyOf(x) === keyOf(i) && x.fixable) : [i];
  editor
    .chain()
    .focus()
    .command(({ tr }) => {
      // From the end, so the places before stay where they are.
      for (const p of [...places].sort((a, b) => b.from - a.from)) tr.insertText(replacement, p.from, p.to);
      return true;
    })
    .run();
  if (everywhere) status(`Changed in ${places.length} places. Undo takes all of them back.`);
}

function ignore(i: Listed, what: () => void) {
  nextFrom = i.from;
  open = null;
  what();
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text = "") {
  return Object.assign(document.createElement(tag), { className, textContent: text });
}

function draw() {
  const list = shown();
  const now = current();
  const ignored = ignoredList();
  // Typing sends many transactions that change nothing here.
  const state = JSON.stringify([all.map((i) => [i.from, i.to, keyOf(i), i.message]), open, only, showIgnored, ignored.length]);
  if (state === drawn) return;
  drawn = state;

  const head = el("div", "pane-head");
  const title = el("span", "pane-title", all.length ? `Issues (${all.length})` : "Issues");
  const close = Object.assign(el("button", "small icon-x", "×"), { title: "Hide the list (Review → Go through issues shows it again)" });
  close.setAttribute("aria-label", "Hide the list of issues");
  close.onclick = () => toggleIssues(false);
  head.append(title, close);

  const kinds = el("div", "is-kinds");
  for (const [kind, name] of KINDS) {
    const n = all.filter((i) => i.kind === kind).length;
    const b = el("button", `is-kind ${kind}`, `${name} ${n}`);
    b.classList.toggle("active", only === kind);
    b.setAttribute("aria-pressed", String(only === kind));
    b.disabled = !n && only !== kind;
    b.title = only === kind ? "Show every kind" : `Show only ${name.toLowerCase()}`;
    b.onclick = () => {
      only = only === kind ? null : kind;
      draw();
    };
    kinds.append(b);
  }

  const steps = el("div", "is-steps");
  const at = now ? list.indexOf(now) : -1;
  const previous = button("Previous", () => step(true), false, "The issue before (Shift+F7)");
  const next = button(at < 0 ? "Start" : "Next", () => step(), true, "The next issue (F7)");
  previous.disabled = next.disabled = !list.length;
  steps.append(previous, el("span", "is-count", at < 0 ? "" : `${at + 1} of ${list.length}`), next);

  const rows = el("div", "is-list");
  // The rows around the open one.
  const first = Math.max(0, Math.min(at - 50, list.length - MOST));
  for (const i of list.slice(first, first + MOST)) rows.append(i === now ? card(i) : row(i));
  if (list.length > MOST) rows.append(el("p", "modal-note", `${MOST} of ${list.length} are listed. Next goes on to the rest.`));
  if (!list.length) rows.append(el("p", "is-none", all.length ? "None of this kind." : "Nothing to correct."));

  const foot = el("div", "is-ignored");
  if (ignored.length) {
    const toggle = el("button", "small", `${showIgnored ? "Hide" : "Show"} ignored (${ignored.length})`);
    toggle.setAttribute("aria-expanded", String(showIgnored));
    toggle.onclick = () => {
      showIgnored = !showIgnored;
      draw();
    };
    foot.append(toggle);
    if (showIgnored) {
      for (const g of ignored) {
        const r = el("div", "is-ignored-row");
        const what = el("div", "is-what");
        what.append(el("b", "", g.label), el("span", "", g.note));
        const back = button("Restore", g.restore, false, "Mark it again");
        back.className = "small";
        r.append(what, back);
        foot.append(r);
      }
    }
  }
  const scroll = pane.querySelector(".is-list")?.scrollTop ?? 0;
  pane.replaceChildren(head, kinds, steps, rows, foot);
  rows.scrollTop = scroll;
  pane.querySelector(".is-card")?.scrollIntoView({ block: "nearest" });
}

function row(i: Listed) {
  const b = el("button", `is-row ${i.kind}`);
  b.append(el("b", "", brief(i.text)), el("span", "", i.message));
  b.onclick = () => openIssue(i);
  return b;
}

const brief = (s: string) => {
  const t = s.replace(/\uFFFC/g, "…").replace(/^ +$/, "(spaces)").trim();
  return t.length > 60 ? `${t.slice(0, 57)}…` : t;
};

/** The words around the issue, with the issue itself marked. */
function context(i: Listed) {
  const doc = editor.state.doc;
  const $from = doc.resolve(i.from);
  const start = $from.start();
  const end = $from.end();
  const text = (a: number, b: number) => doc.textBetween(a, b, " ", "…");
  let before = text(Math.max(start, i.from - 60), i.from);
  let after = text(Math.min(i.to, end), Math.min(end, i.to + 60));
  if (i.from - 60 > start) before = `…${before.replace(/^\S*\s/, "")}`;
  if (i.to + 60 < end) after = `${after.replace(/\s\S*$/, "")}…`;
  const p = el("p", "is-context");
  p.append(before, el("mark", i.kind, text(i.from, i.to)), after);
  return p;
}

function card(i: Listed) {
  const box = el("div", `is-card ${i.kind}`);
  box.append(el("p", "is-message", i.message));
  // A long sentence is its own context.
  box.append(context(i.to - i.from > 200 ? { ...i, to: i.from + 200 } : i));

  const fixes = el("div", "is-fixes");
  const same = all.filter((x) => keyOf(x) === keyOf(i) && x.fixable).length;
  const show = (list: string[]) => {
    fixes.replaceChildren();
    if (!i.fixable || !list.length) {
      if (i.kind === "spelling") fixes.append(el("span", "modal-note", "No suggestions"));
      return;
    }
    list.slice(0, 5).forEach((s, n) => {
      const line = el("div", "is-fix");
      const name = s === "" ? "Remove it" : s === " " ? "One space" : s;
      line.append(button(name, () => fix(i, s), n === 0, `Change to “${s}”`));
      // A comma or a verb form depends on the sentence; a word does not.
      if (same > 1 && (i.kind === "spelling" || i.kind === "consistency")) {
        const every = button(`All ${same}`, () => fix(i, s, true), false, `Change all ${same} to “${s}”`);
        every.className = "small";
        line.append(every);
      }
      fixes.append(line);
    });
  };
  if (i.fixes) show(i.fixes);
  else {
    fixes.append(el("span", "modal-note", "Looking for suggestions…"));
    void suggestions(i.text, i.lang).then(show);
  }

  const actions = el("div", "is-actions");
  const small = (text: string, title: string, run: () => void) => {
    const b = button(text, run, false, title);
    b.className = "small";
    actions.append(b);
  };
  if (i.rule === null) {
    small("Ignore", "Don't mark this word in this document", () => ignore(i, () => ignoreWord(i.text)));
    small("Add to dictionary", "Never mark this word, in any document on this computer", () =>
      ignore(i, () => void changeDictionary(i.text).then(() => status(`“${i.text}” is in your dictionary.`), (e) => status(String(e), true))),
    );
  } else if (i.rule === "abbreviation") {
    small("Ignore", "Don't mark or list this abbreviation in this document", () => ignore(i, () => void ignoreAbbreviation(i.text)));
  } else {
    const rule = i.rule;
    small("Ignore", "Don't mark this again in this document", () =>
      ignore(i, () => {
        // "followup" may not be in the dictionary either: ignoring it covers both.
        for (const m of misspellings(editor.state)) if (i.kind === "consistency" && m.from >= i.from && m.to <= i.to) ignoreWord(m.word);
        ignoreIssue({ rule, text: i.text, message: i.message });
      }),
    );
    small("Ignore rule", "Don't mark problems of this kind in this document", () => ignore(i, () => ignoreRule(rule)));
  }
  box.append(fixes, actions);
  return box;
}
