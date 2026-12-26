// File → Info, like Word's: the document's properties (title, authors,
// subject, keywords, description, language), which go into the PDF's and
// the Word copy's metadata and are read by the front page and the header
// and footer; facts about the file; and Inspect before sharing, which
// removes comments, settles tracked changes and blanks author names.

import type { Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { NO_TRACK, listChanges } from "./trackchanges";
import * as comments from "./comments";
import { getLayout, saveLayout, type DocumentInfo } from "./layout";
import { button, check, dialog, section } from "./ui";

type FileFacts = { path: string; folder: string; size: number; modified: string; shared: boolean };

export type InfoDeps = {
  editor: Editor;
  pages: () => string;
  words: () => number;
  language: () => string;
  setLanguage: (lang: string) => void;
  myName: () => string;
  status: (text: string, error?: boolean) => void;
  showInFolder: (path: string) => void;
};

/** Authors of tracked changes, in the order they first appear. */
function changeAuthors(editor: Editor) {
  const names = new Set<string>();
  editor.state.doc.descendants((node) => {
    for (const m of node.marks) {
      if ((m.type.name === "insertion" || m.type.name === "deletion") && m.attrs.author) names.add(m.attrs.author);
    }
  });
  return [...names];
}

function when(iso: string, lang: string) {
  if (!iso) return "—";
  const d = new Date(iso.endsWith("Z") || iso.includes("+") ? iso : `${iso}Z`);
  if (Number.isNaN(d.getTime())) return "—";
  return d.toLocaleString(lang === "da" ? "da-DK" : "en-GB", { day: "numeric", month: "long", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

function size(bytes: number) {
  if (bytes < 1024) return `${bytes} bytes`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

let timer = 0;
/** What is typed on the Info page and not yet in the document. */
let unsaved: (() => Promise<void>) | null = null;

/** Puts it in now, before the document is saved or closed. */
export async function flushInfo() {
  window.clearTimeout(timer);
  const store = unsaved;
  unsaved = null;
  await store?.();
}

/** Fills the backstage's Info page. */
export async function showInfo(page: HTMLElement, deps: InfoDeps) {
  const layout = getLayout();
  if (!layout) return;
  const info: DocumentInfo = structuredClone(layout.info);
  const facts = await invoke<FileFacts>("file_facts").catch(() => null);
  page.replaceChildren();
  page.append(Object.assign(document.createElement("h1"), { textContent: "Info" }));

  const cols = document.createElement("div");
  cols.className = "info-cols";
  const left = document.createElement("div");
  left.className = "info-props";
  const right = document.createElement("div");
  right.className = "info-facts";
  cols.append(left, right);
  page.append(cols);

  // ---- Properties ----
  left.append(Object.assign(document.createElement("h2"), { textContent: "Properties" }));
  left.append(
    Object.assign(document.createElement("p"), {
      className: "bs-lead",
      textContent: "Written into the PDF and the Word copy, so PDF readers and university repositories show the real title and authors. The front page and the header and footer use the title and authors from here when their own are empty ({title} and {authors}).",
    }),
  );
  const changed = () => {
    window.clearTimeout(timer);
    unsaved = async () => {
      const now = getLayout();
      if (now) await saveLayout({ ...now, info: structuredClone(info) });
    };
    timer = window.setTimeout(() => void flushInfo(), 500);
  };
  const row = (label: string, control: HTMLElement, note = "") => {
    const l = document.createElement("label");
    l.className = "info-row";
    l.append(Object.assign(document.createElement("span"), { textContent: label }), control);
    if (note) l.append(Object.assign(document.createElement("small"), { textContent: note }));
    left.append(l);
  };
  const text = (value: string, placeholder: string, set: (v: string) => void, multi = false) => {
    const el = multi ? document.createElement("textarea") : Object.assign(document.createElement("input"), { type: "text" });
    el.value = value;
    el.placeholder = placeholder;
    if (multi) (el as HTMLTextAreaElement).rows = 3;
    el.addEventListener("input", () => {
      set(el.value);
      changed();
    });
    return el;
  };
  const list = (v: string[]) => v.join("; ");
  const parse = (s: string) =>
    s
      .split(/[;\n]/)
      .map((x) => x.trim())
      .filter(Boolean);
  row("Title", text(info.title, "From the front page or Title paragraph if empty", (v) => (info.title = v)));
  row("Authors", text(list(info.authors), "Anna Hansen; Bo Lund", (v) => (info.authors = parse(v))), "Separate names with ;");
  row("Subject", text(info.subject, "What the document is about", (v) => (info.subject = v)));
  row("Keywords", text(list(info.keywords), "registers; cohort", (v) => (info.keywords = parse(v))), "Separate keywords with ;");
  row("Description", text(info.description, "A short abstract or note", (v) => (info.description = v), true));
  const lang = document.createElement("select");
  lang.append(new Option("English", "en"), new Option("Danish", "da"));
  lang.value = deps.language();
  lang.addEventListener("change", () => deps.setLanguage(lang.value));
  row("Language", lang, "Also spelling, hyphenation and words such as Figure");

  // ---- Facts about the file ----
  right.append(Object.assign(document.createElement("h2"), { textContent: "About the file" }));
  const dl = document.createElement("dl");
  dl.className = "info-dl";
  const fact = (k: string, v: string | HTMLElement) => {
    dl.append(Object.assign(document.createElement("dt"), { textContent: k }));
    const dd = document.createElement("dd");
    dd.append(v);
    dl.append(dd);
  };
  fact("Pages", deps.pages() || "—");
  fact("Words", deps.words().toLocaleString(deps.language() === "da" ? "da-DK" : "en-GB"));
  fact("Created", when(info.created, deps.language()));
  fact("Last saved", when(facts?.modified ?? "", deps.language()));
  fact("Size", facts ? size(facts.size) : "—");
  if (facts) {
    const where = document.createElement("span");
    where.className = "info-path";
    where.textContent = facts.folder;
    where.title = facts.path;
    const show = button("Show in folder", () => deps.showInFolder(facts.path));
    show.className = "small";
    const wrap = document.createElement("span");
    wrap.append(where, " ", show);
    fact("Where", wrap);
  }
  const people = new Set<string>([deps.myName(), ...changeAuthors(deps.editor), ...comments.commentAuthors()].filter(Boolean));
  fact("Edited by", [...people].join(", ") || "—");
  if (facts?.shared) fact("Editing together", "Yes, through a shared folder");
  right.append(dl);

  // ---- Inspect before sharing ----
  right.append(Object.assign(document.createElement("h2"), { textContent: "Inspect before sharing" }));
  const changes = listChanges(deps.editor.state.doc).length;
  const nComments = comments.commentCount();
  right.append(
    Object.assign(document.createElement("p"), {
      className: "bs-lead",
      textContent: `This document has ${nComments} comment${nComments === 1 ? "" : "s"} and ${changes} tracked change${changes === 1 ? "" : "s"}. Before sending it out, you can remove what others should not see.`,
    }),
  );
  const inspect = button("Inspect document…", () => inspectDialog(deps, () => void showInfo(page, deps)), true);
  right.append(inspect);
}

/** Inspect before sharing: choose what to remove, then remove it (Undo brings text changes back). */
function inspectDialog(deps: InfoDeps, done: () => void) {
  const { editor } = deps;
  const changes = listChanges(editor.state.doc).length;
  const nComments = comments.commentCount();
  const d = dialog("Inspect before sharing", {
    note: "Changes to the text can be undone with Ctrl+Z. Removed comments are gone.",
  });
  const removeComments = check(`Remove all comments (${nComments})`, nComments > 0);
  removeComments.input.disabled = nComments === 0;
  d.body.append(section("Comments"), removeComments.label);
  d.body.append(section(`Tracked changes (${changes})`));
  const settle = document.createElement("select");
  settle.append(new Option("Leave them as they are", "keep"), new Option("Accept all changes", "accept"), new Option("Reject all changes", "reject"));
  settle.value = changes ? "accept" : "keep";
  settle.disabled = changes === 0;
  const l = document.createElement("label");
  l.className = "lf";
  l.append(Object.assign(document.createElement("span"), { textContent: "Tracked changes" }), settle);
  d.body.append(l);
  d.body.append(section("Names"));
  const blankNames = check("Replace the names on comments and changes with “Author”", false);
  const blankInfo = check("Clear the authors in the document's properties", false);
  d.body.append(blankNames.label, blankInfo.label);
  const go = () => {
    const done_: string[] = [];
    if (settle.value === "accept" && editor.commands.acceptAllChanges()) done_.push("accepted all changes");
    if (settle.value === "reject" && editor.commands.rejectAllChanges()) done_.push("rejected all changes");
    if (blankNames.input.checked) {
      const tr = editor.state.tr.setMeta(NO_TRACK, true);
      editor.state.doc.descendants((node, pos) => {
        for (const m of node.marks) {
          if ((m.type.name === "insertion" || m.type.name === "deletion") && m.attrs.author !== "Author") {
            tr.removeMark(pos, pos + node.nodeSize, m);
            tr.addMark(pos, pos + node.nodeSize, m.type.create({ ...m.attrs, author: "Author" }));
          }
        }
      });
      if (tr.docChanged) editor.view.dispatch(tr);
      if (!removeComments.input.checked) comments.blankCommentAuthors();
      done_.push("blanked names");
    }
    if (removeComments.input.checked && nComments) {
      const n = comments.removeAllComments();
      done_.push(`removed ${n} comment${n === 1 ? "" : "s"}`);
    }
    if (blankInfo.input.checked) {
      const now = getLayout();
      if (now) void saveLayout({ ...now, info: { ...now.info, authors: [] } });
      done_.push("cleared the authors");
    }
    d.close();
    deps.status(done_.length ? `Inspect: ${done_.join(", ")}.` : "Nothing was changed.");
    done();
  };
  d.buttons.append(button("Cancel", d.close), button("Remove", go, true));
}
