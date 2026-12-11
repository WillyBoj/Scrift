// Hyperlinks (Insert → Link, Ctrl+K): on chosen words, to a web page, an
// e-mail address, or a heading, figure, table or box in the document.
// Clicking a link shows a small bar with Open, Edit and Remove. Links to
// places in the document are stored as "#label" and become links in the
// PDF and bookmarks links in the Word copy.

import type { Editor } from "@tiptap/core";
import { TextSelection } from "@tiptap/pm/state";
import { invoke } from "@tauri-apps/api/core";
import { ensureLabel, targetName, targets, type Target } from "./references";
import { button, dialog, field, textInput } from "./ui";

type Status = (text: string, error?: boolean) => void;

/** The link's range around the cursor, if the cursor is in a link. */
function linkRange(editor: Editor) {
  const { state } = editor;
  const type = state.schema.marks.link;
  const { $from, empty, from, to } = state.selection;
  if (!empty) {
    let href: string | null = null;
    state.doc.nodesBetween(from, to, (n) => {
      const m = n.marks.find((x) => x.type === type);
      if (m && href === null) href = m.attrs.href;
    });
    return href === null ? null : { from, to, href: href as string };
  }
  const mark = type.isInSet($from.marks()) ?? ($from.nodeBefore ? type.isInSet($from.nodeBefore.marks) : undefined);
  if (!mark) return null;
  // Walk out from the cursor over text with the same link.
  const parent = $from.parent;
  const start = $from.start();
  let a = $from.parentOffset;
  let b = $from.parentOffset;
  const has = (pos: number) => {
    const child = parent.childAfter(pos);
    return !!child.node && mark.isInSet(child.node.marks);
  };
  while (a > 0 && (() => {
    const c = parent.childBefore(a);
    return !!c.node && mark.isInSet(c.node.marks);
  })()) a = parent.childBefore(a).offset;
  while (b < parent.content.size && has(b)) {
    const c = parent.childAfter(b);
    b = c.offset + (c.node?.nodeSize ?? 1);
  }
  return { from: start + a, to: start + b, href: String(mark.attrs.href ?? "") };
}

/** A typed address made complete: "www.x.dk" → "https://www.x.dk", "a@b.dk" → "mailto:a@b.dk". */
export function normalizeAddress(text: string) {
  const t = text.trim();
  if (!t) return "";
  if (t.startsWith("#")) return t;
  if (/^(https?:\/\/|mailto:)/i.test(t)) return t;
  if (/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(t)) return `mailto:${t}`;
  return `https://${t}`;
}

/** Insert → Link, or Edit on the link bar. */
export function linkDialog(editor: Editor, setStatus: Status) {
  const existing = linkRange(editor);
  const { state } = editor;
  const sel = existing ?? { from: state.selection.from, to: state.selection.to, href: "" };
  const shown = state.doc.textBetween(sel.from, sel.to, " ");
  const internal = sel.href.startsWith("#");

  const d = dialog(existing ? "Edit link" : "Insert link", {
    note: "Ctrl+K. Links work in the PDF and the Word copy.",
    onClose: () => editor.commands.focus(),
  });
  d.box.classList.add("link-dialog");
  const text = textInput(shown, "The words that are the link");
  d.body.append(field("Text to show", text));

  const tabs = document.createElement("div");
  tabs.className = "modal-tabs";
  const webTab = button("Web page or e-mail", () => setMode("web"));
  const placeTab = button("Place in this document", () => setMode("place"));
  webTab.classList.add("small");
  placeTab.classList.add("small");
  tabs.append(webTab, placeTab);
  d.body.append(tabs);

  const address = textInput(internal ? "" : sel.href, "https://… or name@example.com");
  const webRow = field("Address", address);
  const list = document.createElement("div");
  list.className = "ref-list link-places";
  d.body.append(webRow, list);

  // Places: headings, figures, tables and boxes, in document order.
  const places = targets(editor.state.doc).filter((t) => t.kind !== "equation" && editor.state.doc.nodeAt(t.pos)?.type.name !== "bibliography");
  let chosen: Target | null = internal ? (places.find((t) => t.label === sel.href.slice(1)) ?? null) : null;
  const drawPlaces = () => {
    list.replaceChildren(
      ...places.map((t) => {
        const row = document.createElement("div");
        row.className = "ref-row" + (t === chosen ? " selected" : "");
        row.tabIndex = 0;
        if (t.kind === "heading") row.style.paddingLeft = `${(t.number ? t.number.split(".").length - 1 : 0) * 1.2 + 0.5}em`;
        const b = Object.assign(document.createElement("b"), { textContent: t.kind === "heading" ? (t.number ? `${t.number}  ` : "") : `${targetName(t)}  ` });
        row.append(b, document.createTextNode(t.text));
        const pick = () => {
          chosen = t;
          if (!text.value.trim()) text.value = t.kind === "heading" ? t.text : targetName(t);
          drawPlaces();
        };
        row.onclick = pick;
        row.ondblclick = () => {
          pick();
          apply();
        };
        row.onkeydown = (e) => e.key === "Enter" && (pick(), apply());
        return row;
      }),
    );
    if (!places.length) list.textContent = "No headings, figures, tables or boxes yet.";
  };

  let mode: "web" | "place" = internal ? "place" : "web";
  function setMode(m: "web" | "place") {
    mode = m;
    webTab.classList.toggle("active", m === "web");
    placeTab.classList.toggle("active", m === "place");
    webRow.hidden = m !== "web";
    list.hidden = m !== "place";
    if (m === "place") drawPlaces();
    (m === "web" ? address : text).focus();
  }

  function apply() {
    let href = "";
    if (mode === "web") {
      href = normalizeAddress(address.value);
      if (!href || href.startsWith("#")) {
        setStatus("Type a web or e-mail address for the link.", true);
        address.focus();
        return;
      }
    } else {
      if (!chosen) {
        setStatus("Choose a place in the document for the link.", true);
        return;
      }
      href = `#${ensureLabel(editor, chosen)}`;
    }
    const words = text.value.trim() || (mode === "web" ? address.value.trim() : chosen ? targetName(chosen) : "");
    d.close();
    const { from, to } = sel;
    const chain = editor.chain().focus();
    if (words !== shown || from === to) {
      // New or changed words: write them with the link on them.
      chain
        .command(({ tr }) => {
          const marks = from === to ? editor.state.storedMarks ?? editor.state.selection.$from.marks() : [];
          tr.replaceRangeWith(from, to, editor.schema.text(words, marks.filter((m) => m.type.name !== "link")));
          tr.addMark(from, from + words.length, editor.schema.marks.link.create({ href }));
          tr.setSelection(TextSelection.create(tr.doc, from + words.length));
          return true;
        })
        .run();
    } else {
      chain.setTextSelection({ from, to }).setLink({ href }).setTextSelection(to).run();
    }
  }

  const remove = button("Remove link", () => {
    d.close();
    editor.chain().focus().setTextSelection({ from: sel.from, to: sel.to }).unsetLink().run();
  });
  remove.hidden = !existing;
  d.buttons.append(remove, button("Cancel", d.close), button(existing ? "Save" : "Insert", apply, true));
  d.box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement) && !(e.target as HTMLElement).closest(".ref-row")) {
      e.preventDefault();
      apply();
    }
  });
  setMode(mode);
  if (!text.value) text.focus();
  else if (mode === "web") address.focus();
}

/** Goes to the place a "#label" link points to. */
function goToLabel(editor: Editor, label: string) {
  let at = -1;
  editor.state.doc.descendants((n, pos) => {
    if (at < 0 && n.attrs?.label === label) at = pos;
    return at < 0;
  });
  if (at < 0) return false;
  const inside = Math.min(at + 1, editor.state.doc.content.size);
  editor.chain().focus().setTextSelection(inside).scrollIntoView().run();
  return true;
}

/**
 * The link bar: shown under a link while the cursor is in it, with the
 * address, Open, Edit and Remove.
 */
export function setupLinkBar(editor: Editor, setStatus: Status) {
  const bar = document.createElement("div");
  bar.className = "link-bar";
  bar.hidden = true;
  const where = document.createElement("span");
  where.className = "link-where";
  const open = button("Open", () => void openLink());
  const edit = button("Edit", () => linkDialog(editor, setStatus));
  const remove = button("Remove", () => {
    const r = linkRange(editor);
    if (r) editor.chain().focus().setTextSelection({ from: r.from, to: r.to }).unsetLink().setTextSelection(r.to).run();
  });
  for (const b of [open, edit, remove]) {
    b.className = "small";
    b.addEventListener("mousedown", (e) => e.preventDefault());
  }
  open.title = "Open the link (Ctrl+click)";
  bar.append(where, open, edit, remove);
  document.body.append(bar);

  const describe = (href: string) => {
    if (!href.startsWith("#")) return href.replace(/^mailto:/, "");
    const t = targets(editor.state.doc).find((x) => x.label === href.slice(1));
    return t ? `Goes to ${t.kind === "heading" ? `“${t.text}”` : targetName(t)}` : "Goes to something that has been deleted";
  };

  async function openLink() {
    const r = linkRange(editor);
    if (!r) return;
    if (r.href.startsWith("#")) {
      if (!goToLabel(editor, r.href.slice(1))) setStatus("What this link pointed to has been deleted.", true);
      return;
    }
    try {
      await invoke("open_link", { url: r.href });
    } catch (e) {
      setStatus(String(e), true);
    }
  }

  const place = () => {
    const r = editor.isEditable && editor.state.selection.empty ? linkRange(editor) : null;
    if (!r || !editor.view.hasFocus()) {
      bar.hidden = true;
      return;
    }
    where.textContent = describe(r.href);
    where.title = r.href;
    const c = editor.view.coordsAtPos(r.from);
    bar.hidden = false;
    const w = bar.offsetWidth;
    bar.style.left = `${Math.max(8, Math.min(c.left, window.innerWidth - w - 8))}px`;
    bar.style.top = `${c.bottom + 6}px`;
  };
  editor.on("selectionUpdate", place);
  editor.on("transaction", place);
  editor.on("blur", () => window.setTimeout(() => !bar.contains(document.activeElement) && (bar.hidden = true), 150));
  editor.view.dom.addEventListener("scroll", place, { passive: true });
  document.querySelector(".editor-pane")?.addEventListener("scroll", () => (bar.hidden = true), { passive: true });

  // Ctrl+click opens a link, as in Word.
  editor.view.dom.addEventListener("click", (e) => {
    if (!(e.ctrlKey || e.metaKey)) return;
    if (!(e.target as HTMLElement).closest("a[href]")) return;
    e.preventDefault();
    void openLink();
  });
}
