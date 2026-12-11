// Comments on text, as in Word: select text, add a comment (Ctrl+Alt+M),
// reply, resolve. The commented text carries a mark with the comment's id;
// the comments themselves live in comments.json inside the document. They
// are never printed in the PDF; the Word copy gets real Word comments.

import { mod } from "./platform";
import { Mark, mergeAttributes, type Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";

export type Reply = { author: string; created: string; text: string };
export type Comment = { id: string; author: string; created: string; text: string; resolved: boolean; replies: Reply[] };

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    comment: {
      setComment: (id: string) => ReturnType;
    };
  }
}

/** The highlight on commented text. Several comments may overlap. */
export const CommentMark = Mark.create({
  name: "comment",
  inclusive: false,
  excludes: "",
  addAttributes() {
    return {
      id: {
        default: null,
        parseHTML: (el) => el.getAttribute("data-comment"),
        renderHTML: (attrs) => ({ "data-comment": attrs.id }),
      },
    };
  },
  parseHTML: () => [{ tag: "span[data-comment]" }],
  renderHTML: ({ HTMLAttributes }) => ["span", mergeAttributes(HTMLAttributes, { class: "comment-mark" }), 0],
  addCommands() {
    return {
      setComment:
        (id) =>
        ({ commands }) =>
          commands.setMark(this.name, { id }),
    };
  },
});

let comments: Comment[] = [];
let editorRef: Editor;
let pane: HTMLElement;
let list: HTMLElement;
let author = "Me";
let showResolved = false;
let editingId: string | null = null;
let activeId: string | null = null;
let onChange: () => void = () => {};

function save() {
  void invoke("set_comments", { comments }).then(onChange);
}

const fmtTime = (iso: string) => {
  const d = new Date(iso);
  return isNaN(+d) ? "" : d.toLocaleString([], { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });
};

const initials = (name: string) =>
  name
    .split(/[\s._-]+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]!.toUpperCase())
    .join("") || "?";

/** Where each comment's text starts, in document order. */
function anchors(): Map<string, { from: number; to: number }> {
  const out = new Map<string, { from: number; to: number }>();
  editorRef.state.doc.descendants((node, pos) => {
    for (const m of node.marks) {
      if (m.type.name !== "comment" || !m.attrs.id) continue;
      const a = out.get(m.attrs.id);
      if (a) a.to = Math.max(a.to, pos + node.nodeSize);
      else out.set(m.attrs.id, { from: pos, to: pos + node.nodeSize });
    }
  });
  return out;
}

export function setupComments(editor: Editor, paneEl: HTMLElement, hooks: { changed: () => void }) {
  editorRef = editor;
  pane = paneEl;
  onChange = hooks.changed;
  pane.innerHTML = `<div class="pane-head"><span class="pane-title">Comments</span>
    <label class="cm-resolved" title="Show comments marked as resolved"><input type="checkbox"> Resolved</label>
    <button class="small icon-x" title="Hide comments (Review → Show comments shows them again)" aria-label="Hide comments">×</button></div>
    <div class="cm-list"></div>`;
  list = pane.querySelector(".cm-list")!;
  pane.querySelector<HTMLInputElement>(".cm-resolved input")!.addEventListener("change", (e) => {
    showResolved = (e.target as HTMLInputElement).checked;
    render();
  });
  pane.querySelector(".icon-x")!.addEventListener("click", () => showPane(false));
  void invoke<string>("user_name").then((n) => {
    try {
      author = localStorage.getItem("scrift-author") || n;
    } catch {
      author = n;
    }
  });
}

export async function loadComments() {
  comments = await invoke<Comment[]>("get_comments").catch(() => []);
  render();
  if (anchors().size) showPane(true);
}

export function clearComments() {
  comments = [];
  list?.replaceChildren();
}

let userHidden = false;
export function showPane(show: boolean, byUser = false) {
  if (byUser) userHidden = !show;
  if (show && userHidden && !byUser) return;
  pane.hidden = !show;
  document.querySelector('[data-cmd="toggleComments"]')?.classList.toggle("active", show);
}

export function togglePane() {
  showPane(pane.hidden, true);
  if (!pane.hidden) render();
}

/** Ctrl+Alt+M: a comment on the selection (or on the word at the cursor). */
export function newComment() {
  const ed = editorRef;
  let { from, to, empty } = ed.state.selection;
  if (empty) {
    // Comment on the word under the cursor, as Word does.
    const $p = ed.state.selection.$from;
    const text = $p.parent.textContent;
    const off = $p.parentOffset;
    let a = off;
    let b = off;
    while (a > 0 && /\w/.test(text[a - 1]!)) a--;
    while (b < text.length && /\w/.test(text[b]!)) b++;
    if (a === b) return void flash("Select the text you want to comment on.");
    from = $p.start() + a;
    to = $p.start() + b;
  }
  const id = `c${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
  comments.push({ id, author, created: new Date().toISOString(), text: "", resolved: false, replies: [] });
  ed.chain().setTextSelection({ from, to }).setComment(id).setTextSelection(to).run();
  editingId = id;
  activeId = id;
  showPane(true, true);
  render();
}

function flash(text: string) {
  document.dispatchEvent(new CustomEvent("scrift:status", { detail: text }));
}

/** Highlights the comment the cursor is in. */
export function cursorMoved() {
  if (!pane || pane.hidden) return;
  const marks = editorRef.state.selection.$from.marks();
  const m = marks.find((x) => x.type.name === "comment");
  const id = m?.attrs.id ?? null;
  if (id !== activeId) {
    activeId = id;
    markActive();
  }
}

function markActive() {
  list.querySelectorAll<HTMLElement>(".cm-card").forEach((c) => c.classList.toggle("active", c.dataset.id === activeId));
  editorRef.view.dom.querySelectorAll<HTMLElement>(".comment-mark").forEach((el) => el.classList.toggle("active", el.dataset.comment === activeId));
  list.querySelector<HTMLElement>(`.cm-card[data-id="${activeId}"]`)?.scrollIntoView({ block: "nearest" });
}

let renderTimer: number | undefined;
/** Redraws after edits (comments may have moved or lost their text). */
export function documentChanged() {
  window.clearTimeout(renderTimer);
  renderTimer = window.setTimeout(() => {
    if (!pane.hidden || anchors().size) render();
  }, 300);
}

/** Names of the people who wrote comments or replies (File → Info). */
export function commentAuthors(): string[] {
  const names = new Set<string>();
  for (const c of comments) {
    if (c.author) names.add(c.author);
    for (const r of c.replies) if (r.author) names.add(r.author);
  }
  return [...names];
}

/** How many comments the document has (resolved ones too). */
export function commentCount() {
  return anchors().size;
}

/** Inspect before sharing: every comment, with its marks in the text. */
export function removeAllComments() {
  const { tr } = editorRef.state;
  const type = editorRef.schema.marks.comment!;
  tr.removeMark(0, editorRef.state.doc.content.size, type);
  if (tr.docChanged) editorRef.view.dispatch(tr);
  const n = comments.length;
  comments = [];
  save();
  render();
  return n;
}

/** Inspect before sharing: comments stay, their authors' names go. */
export function blankCommentAuthors(name = "Author") {
  for (const c of comments) {
    c.author = name;
    for (const r of c.replies) r.author = name;
  }
  save();
  render();
}

function removeComment(id: string) {
  const { tr } = editorRef.state;
  const type = editorRef.schema.marks.comment!;
  editorRef.state.doc.descendants((node, pos) => {
    node.marks.filter((m) => m.type === type && m.attrs.id === id).forEach((m) => tr.removeMark(pos, pos + node.nodeSize, m));
  });
  editorRef.view.dispatch(tr);
  comments = comments.filter((c) => c.id !== id);
  save();
  render();
}

function render() {
  if (!list) return;
  const where = anchors();
  const shown = comments
    .filter((c) => where.has(c.id) && (showResolved || !c.resolved || c.id === editingId))
    .sort((a, b) => where.get(a.id)!.from - where.get(b.id)!.from);
  // Resolved comments are hidden; their text loses its highlight.
  editorRef.view.dom.querySelectorAll<HTMLElement>(".comment-mark").forEach((el) => {
    const c = comments.find((x) => x.id === el.dataset.comment);
    el.classList.toggle("resolved", !c || c.resolved);
  });
  const open = [...where.keys()].filter((id) => comments.some((c) => c.id === id && !c.resolved)).length;
  const btn = document.querySelector('[data-cmd="toggleComments"]');
  if (btn) btn.setAttribute("data-count", String(open));
  if (!shown.length) {
    list.innerHTML = `<p class="nav-empty">${comments.some((c) => c.resolved && where.has(c.id)) ? "All comments are resolved." : "No comments. Select text and press Ctrl+Alt+M (Review → New comment)."}</p>`;
    return;
  }
  list.replaceChildren(...shown.map(card));
  markActive();
}

function card(c: Comment): HTMLElement {
  const el = document.createElement("div");
  el.className = "cm-card" + (c.resolved ? " resolved" : "");
  el.dataset.id = c.id;
  const head = document.createElement("div");
  head.className = "cm-head";
  head.innerHTML = `<span class="cm-avatar"></span><span class="cm-who"><b></b><span></span></span>`;
  head.querySelector(".cm-avatar")!.textContent = initials(c.author);
  head.querySelector("b")!.textContent = c.author;
  head.querySelector(".cm-who span")!.textContent = fmtTime(c.created);
  el.append(head);

  const editing = editingId === c.id;
  if (editing) {
    const area = Object.assign(document.createElement("textarea"), { className: "cm-input", value: c.text, placeholder: "Write a comment…", rows: 3 });
    const row = document.createElement("div");
    row.className = "cm-actions";
    const cancel = Object.assign(document.createElement("button"), { className: "small", textContent: "Cancel" });
    const post = Object.assign(document.createElement("button"), { className: "small primary", textContent: "Post" });
    const finish = (keep: boolean) => {
      editingId = null;
      if (keep && area.value.trim()) {
        c.text = area.value.trim();
        save();
        render();
      } else if (!c.text) {
        removeComment(c.id); // a new comment left empty
      } else {
        render();
      }
      editorRef.commands.focus();
    };
    cancel.onclick = () => finish(false);
    post.onclick = () => finish(true);
    area.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && (mod(e) || !e.shiftKey)) {
        e.preventDefault();
        finish(true);
      }
      if (e.key === "Escape") finish(false);
    });
    row.append(cancel, post);
    el.append(area, row);
    queueMicrotask(() => area.focus());
  } else {
    const body = Object.assign(document.createElement("div"), { className: "cm-text", textContent: c.text, title: c.author === author ? "Double-click to edit" : "" });
    if (c.author === author) {
      body.ondblclick = () => {
        editingId = c.id;
        render();
      };
    }
    el.append(body);
  }

  for (const r of c.replies) {
    const rep = document.createElement("div");
    rep.className = "cm-reply";
    rep.innerHTML = `<div class="cm-head"><span class="cm-avatar small"></span><span class="cm-who"><b></b><span></span></span></div><div class="cm-text"></div>`;
    rep.querySelector(".cm-avatar")!.textContent = initials(r.author);
    rep.querySelector("b")!.textContent = r.author;
    rep.querySelector(".cm-who span")!.textContent = fmtTime(r.created);
    rep.querySelector(".cm-text")!.textContent = r.text;
    el.append(rep);
  }

  if (!editing) {
    const reply = Object.assign(document.createElement("input"), { className: "cm-reply-input", placeholder: c.resolved ? "Reopen to reply" : "Reply…", disabled: c.resolved });
    reply.addEventListener("keydown", (e) => {
      if (e.key === "Enter" && reply.value.trim()) {
        c.replies.push({ author, created: new Date().toISOString(), text: reply.value.trim() });
        save();
        render();
      }
    });
    const actions = document.createElement("div");
    actions.className = "cm-actions";
    const resolve = Object.assign(document.createElement("button"), { className: "small", textContent: c.resolved ? "Reopen" : "Resolve", title: c.resolved ? "Show this comment again" : "Mark as done and hide it" });
    resolve.onclick = (e) => {
      e.stopPropagation();
      c.resolved = !c.resolved;
      save();
      render();
    };
    const del = Object.assign(document.createElement("button"), { className: "small", textContent: "Delete", title: "Delete this comment and its replies" });
    del.onclick = (e) => {
      e.stopPropagation();
      removeComment(c.id);
    };
    actions.append(resolve, del);
    el.append(reply, actions);
  }

  // Clicking a card selects its text in the document.
  el.addEventListener("mousedown", (e) => {
    if ((e.target as HTMLElement).closest("button, input, textarea")) return;
    const a = anchors().get(c.id);
    if (!a) return;
    activeId = c.id;
    markActive();
    editorRef.chain().setTextSelection(a).scrollIntoView().run();
    const dom = editorRef.view.domAtPos(a.from).node as HTMLElement;
    (dom.nodeType === 1 ? dom : dom.parentElement)?.scrollIntoView({ block: "center", behavior: "smooth" });
  });
  return el;
}
