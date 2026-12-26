// Abbreviations (References → Abbreviations): the list of abbreviations,
// built from what the text explains ("hazard ratio (HR)"), and an underline
// under one that is used before it is explained. What counts as an
// abbreviation is decided in core/src/abbreviations.rs, which also makes the
// list in the PDF and the Word copy; the editor only sends the text.

import { Extension, Node, mergeAttributes, type Editor } from "@tiptap/core";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet, type EditorView } from "@tiptap/pm/view";
import type { Node as PMNode } from "@tiptap/pm/model";
import { invoke } from "@tauri-apps/api/core";
import type { PlacedIssue } from "./grammar";
import { ownLanguage } from "./language";
import { getLayout, saveLayout } from "./layout";
import { quickButton } from "./quick";
import { button, check, dialog, textAttribute, textInput } from "./ui";
import { placeBelow } from "./below";

/** Saved with the document's layout. */
export type AbbreviationSettings = {
  check: boolean;
  entries: { short: string; long: string }[];
  ignored: string[];
};

type Found = { short: string; long: string; own: boolean; uses: number; explained: boolean };
type Report = { found: Found[]; issues: { paragraph: number; from: number; to: number; short: string; long: string }[] };
type Paragraph = { text: string; lang: string; prose: boolean; map: number[] };

/** An unexplained abbreviation, in the shape of a style suggestion (grammar.ts). */
export type AbbreviationIssue = PlacedIssue & { short: string; long: string };

const key = new PluginKey<DecorationSet>("abbreviations");
const EVENT = "scrift:abbreviations";
/** Stands for a citation, equation or other inline object. */
const ATOM = "\uFFFC";

let language = "en";
let report: Report = { found: [], issues: [] };
let view: EditorView | null = null;
let timer = 0;
let sent = "";
let typingAt = -1;

const settings = (): AbbreviationSettings => getLayout()?.abbreviations ?? { check: true, entries: [], ignored: [] };

/** The text as the checker wants it, with the place of each character. As `paragraphs` in core/src/abbreviations.rs. */
function paragraphs(doc: PMNode): Paragraph[] {
  const out: Paragraph[] = [];
  const visit = (node: PMNode, pos: number, prose: boolean) => {
    if (node.type.spec.code) return;
    if (!node.isTextblock) {
      node.forEach((c, offset) => visit(c, pos + 1 + offset, prose && node.type.name !== "table"));
      return;
    }
    let text = "";
    const map: number[] = [];
    node.forEach((child, offset) => {
      const at = pos + 1 + offset;
      if (child.isText && child.marks.some((m) => m.type.name === "deletion")) return;
      if (child.isText && !child.marks.some((m) => m.type.name === "code")) {
        for (let i = 0; i < child.text!.length; i++) map.push(at + i);
        text += child.text!;
      } else {
        map.push(at);
        text += child.type.name === "hardBreak" ? " " : ATOM;
      }
    });
    if (text.trim()) out.push({ text, lang: ownLanguage(node) ?? language, prose: prose && node.type.name === "paragraph", map });
  };
  doc.forEach((c, offset) => visit(c, offset, true));
  return out;
}

function issues(paras: Paragraph[]): AbbreviationIssue[] {
  const out: AbbreviationIssue[] = [];
  for (const i of report.issues) {
    const p = paras[i.paragraph];
    if (!p || i.to > p.map.length || i.from >= i.to) continue;
    const text = p.text.slice(i.from, i.to);
    const docFrom = p.map[i.from];
    const docTo = p.map[i.to - 1] + 1;
    out.push({
      from: i.from,
      to: i.to,
      docFrom,
      docTo,
      text,
      message: i.long
        ? `“${i.short}” is used here before it is explained (“${i.long}”).`
        : `“${i.short}” is not explained. Write it in full the first time, with the abbreviation in brackets after it.`,
      kind: "style",
      suggestions: i.long ? [`${i.long} (${text})`] : [],
      rule: "abbreviation",
      fixable: docTo - docFrom === i.to - i.from,
      short: i.short,
      long: i.long,
    });
  }
  return out;
}

async function recheck() {
  const v = view;
  if (!v) return;
  const paras = paragraphs(v.state.doc);
  const args = { paragraphs: paras.map(({ text, lang, prose }) => ({ text, lang, prose })), settings: settings(), language };
  const now = JSON.stringify(args);
  if (now !== sent) {
    let next: Report;
    try {
      next = await invoke<Report>("check_abbreviations", args);
    } catch {
      return;
    }
    // Edited while we asked: another check is on its way.
    if (view !== v || (v.state.doc.content.size && JSON.stringify(paragraphs(v.state.doc).map((p) => p.text)) !== JSON.stringify(paras.map((p) => p.text)))) return;
    sent = now;
    const changed = JSON.stringify(next.found) !== JSON.stringify(report.found);
    report = next;
    if (changed) document.dispatchEvent(new Event(EVENT));
  }
  const decos = issues(paragraphs(v.state.doc))
    // The word being typed is not marked until the cursor leaves it.
    .filter((i) => !(typingAt >= i.docFrom && typingAt <= i.docTo))
    .map((issue) => Decoration.inline(issue.docFrom, issue.docTo, { class: "style-issue abbreviation-issue" }, { issue }));
  v.dispatch(v.state.tr.setMeta(key, DecorationSet.create(v.state.doc, decos)).setMeta("addToHistory", false));
}

function schedule(delay = 700) {
  clearTimeout(timer);
  timer = window.setTimeout(() => void recheck(), delay);
}

export function configureAbbreviations(opts: { language?: string }) {
  if (opts.language) language = opts.language === "da" ? "da" : "en";
  schedule(0);
}

/** The unexplained abbreviation at a document position, if any. */
export function abbreviationIssueAt(editor: Editor, pos: number): AbbreviationIssue | null {
  const d = key.getState(editor.state)?.find(pos, pos)[0];
  return d ? (d.spec as { issue: AbbreviationIssue }).issue : null;
}

/** Every unexplained abbreviation that is marked now, for the list of issues. */
export function abbreviationIssues(state: EditorState): AbbreviationIssue[] {
  return (key.getState(state)?.find() ?? []).map((d) => ({ ...(d.spec as { issue: AbbreviationIssue }).issue, docFrom: d.from, docTo: d.to }));
}

async function saveSettings(next: AbbreviationSettings) {
  const layout = getLayout();
  if (layout) await saveLayout({ ...layout, abbreviations: next });
}

/** "Ignore in this document": not marked and not listed. */
export function ignoreAbbreviation(short: string) {
  const s = settings();
  return saveSettings({ ...s, ignored: [...s.ignored.filter((w) => w !== short), short] });
}

export const AbbreviationCheck = Extension.create({
  name: "abbreviationCheck",
  addProseMirrorPlugins() {
    return [
      new Plugin<DecorationSet>({
        key,
        state: {
          init: () => DecorationSet.empty,
          apply: (tr, set) => (tr.getMeta(key) as DecorationSet | undefined) ?? (tr.docChanged ? set.map(tr.mapping, tr.doc) : set),
        },
        props: { decorations: (state) => key.getState(state) },
        view(v) {
          view = v;
          const onLayout = () => schedule(0);
          document.addEventListener("scrift:layout", onLayout);
          schedule(0);
          return {
            update(v, prev) {
              if (v.state.doc !== prev.doc) {
                const { empty, head } = v.state.selection;
                typingAt = empty ? head : -1;
                schedule();
              } else if (typingAt >= 0 && !v.state.selection.eq(prev.selection)) {
                typingAt = -1;
                schedule(0);
              }
            },
            destroy() {
              document.removeEventListener("scrift:layout", onLayout);
              if (view === v) view = null;
            },
          };
        },
      }),
    ];
  },
});

/** The list of abbreviations as a block in the text. */
export const AbbreviationList = Node.create({
  name: "abbreviationList",
  group: "block",
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes: () => ({ title: textAttribute("data-title") }),
  parseHTML: () => [{ tag: "div[data-abbreviation-list]", getAttrs: (el) => ({ title: (el as HTMLElement).dataset.title ?? "" }) }],
  renderHTML: ({ node, HTMLAttributes }) => [
    "div",
    mergeAttributes(HTMLAttributes, { "data-abbreviation-list": "", "data-title": node.attrs.title, class: "outline-block" }),
  ],
  addNodeView() {
    return ({ editor, node }) => {
      let current = node;
      const dom = document.createElement("div");
      dom.className = "outline-block";
      const head = document.createElement("div");
      head.className = "outline-head";
      const list = document.createElement("div");
      list.className = "outline-list abbreviation-rows";
      dom.append(head, list);
      const draw = () => {
        head.replaceChildren(
          current.attrs.title || (language === "da" ? "Forkortelser" : "Abbreviations"),
          quickButton("Edit abbreviations", "See, explain, add and leave out abbreviations", () => abbreviationsDialog(editor)),
        );
        const rows = report.found.filter((f) => f.long);
        const missing = report.found.filter((f) => !f.long).map((f) => f.short);
        list.replaceChildren(
          ...rows.flatMap((f) => [Object.assign(document.createElement("b"), { textContent: f.short }), Object.assign(document.createElement("span"), { textContent: f.long })]),
        );
        if (!rows.length) list.append(Object.assign(document.createElement("p"), { textContent: "Abbreviations explained in the text, such as “hazard ratio (HR)”, are listed here." }));
        if (missing.length) list.append(Object.assign(document.createElement("p"), { textContent: `Not listed, as they are not explained: ${missing.join(", ")}.` }));
      };
      draw();
      document.addEventListener(EVENT, draw);
      return {
        dom,
        update: (n) => {
          if (n.type.name !== "abbreviationList") return false;
          current = n;
          draw();
          return true;
        },
        stopEvent: (e) => e.target instanceof HTMLButtonElement,
        ignoreMutation: () => true,
        destroy: () => document.removeEventListener(EVENT, draw),
      };
    };
  },
});

function hasList(editor: Editor) {
  let found = false;
  editor.state.doc.descendants((n) => {
    if (n.type.name === "abbreviationList") found = true;
    return !found;
  });
  return found;
}

/** References → Abbreviations. `focus`: the abbreviation to explain. */
export function abbreviationsDialog(editor: Editor, focus = "") {
  const s = settings();
  const d = dialog("Abbreviations", {
    className: "abbreviations-dialog",
    note: "Saved with the document. What you write here goes before what the text says.",
    onClose: () => editor.commands.focus(),
  });
  const intro = Object.assign(document.createElement("p"), {
    className: "modal-note",
    textContent: "Scrift finds the abbreviations, and what they stand for when the text explains them, as in “hazard ratio (HR)”. Fill in the rest here.",
  });
  const on = check("Underline an abbreviation used before it is explained", s.check);

  const table = document.createElement("div");
  table.className = "abbr-table";
  type Row = { short: () => string; long: HTMLInputElement; found?: Found; listed: HTMLInputElement; el: HTMLElement[] };
  const rows: Row[] = [];
  const addRow = (f: Found | null, listed = true) => {
    const listedBox = Object.assign(document.createElement("input"), { type: "checkbox", checked: listed, title: "In the list, and underlined if it is not explained" });
    const long = textInput(f?.own || f?.long ? f.long : "", "What it stands for");
    long.lang = language;
    let name: HTMLElement;
    let short: () => string;
    if (f) {
      name = Object.assign(document.createElement("b"), { textContent: f.short });
      short = () => f.short;
    } else {
      const input = textInput("", "Such as HR");
      name = input;
      short = () => input.value.trim();
    }
    const note = Object.assign(document.createElement("span"), {
      className: "abbr-note" + (f && listed && !f.long ? " abbr-missing" : ""),
      textContent: !f ? "" : !listed ? "left out" : f.own ? (f.uses ? `${f.uses}×, your text` : "not in the text") : f.long ? `${f.uses}×, from the text` : `${f.uses}×, not explained`,
    });
    const row = { short, long, found: f ?? undefined, listed: listedBox, el: [listedBox, name, long, note] };
    const dim = () => (long.disabled = !listedBox.checked);
    listedBox.addEventListener("change", dim);
    dim();
    rows.push(row);
    table.append(...row.el);
    return row;
  };
  for (const f of report.found) addRow(f);
  for (const short of s.ignored) {
    const e = s.entries.find((x) => x.short === short);
    addRow({ short, long: e?.long ?? "", own: !!e, uses: 0, explained: false }, false);
  }
  const none = Object.assign(document.createElement("p"), { className: "modal-note", textContent: "No abbreviations in the text yet.", hidden: rows.length > 0 });
  const add = button("Add an abbreviation", () => {
    none.hidden = true;
    const r = addRow(null);
    (r.el[1] as HTMLInputElement).focus();
  });
  add.className = "small";
  d.body.append(intro, on.label, table, none, add);

  const save = async (insert: boolean) => {
    const entries: AbbreviationSettings["entries"] = [];
    const ignored: string[] = [];
    for (const r of rows) {
      const short = r.short();
      const long = r.long.value.trim();
      if (!short) continue;
      if (!r.listed.checked) ignored.push(short);
      // Only what differs from the text is kept, so the list follows the text.
      if (long && (!r.found || r.found.own || long !== r.found.long)) entries.push({ short, long });
    }
    d.close();
    if (insert) editor.chain().focus().command(placeBelow).insertContent([{ type: "abbreviationList" }, { type: "paragraph" }]).run();
    const next = { check: on.input.checked, entries, ignored };
    if (JSON.stringify(next) !== JSON.stringify(s)) await saveSettings(next);
  };
  d.buttons.append(button("Cancel", d.close));
  if (!hasList(editor)) d.buttons.append(button("Save and insert list", () => void save(true), false, "Puts the list of abbreviations at the cursor; it follows the text"));
  d.buttons.append(button("Save", () => void save(false), true));
  d.box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      e.preventDefault();
      void save(false);
    }
  });
  const wanted = rows.find((r) => r.short() === focus) ?? rows.find((r) => r.listed.checked && !r.long.value);
  (wanted?.long ?? add).focus();
  wanted?.long.scrollIntoView({ block: "nearest" });
}
