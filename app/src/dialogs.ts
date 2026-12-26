// Modal dialogs: Insert Citation (search the reference library, pick one or
// more, add a page number) and Insert Cross-reference (pick a heading,
// figure or table).

import type { Editor } from "@tiptap/core";
import { NodeSelection } from "@tiptap/pm/state";
import { ensureLabel, targetName, targets, type BibEntry, type CitationAttrs, type Target } from "./references";

export function modal(title: string, onClose: () => void) {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", title);
  const head = document.createElement("div");
  head.className = "modal-head";
  const h = document.createElement("strong");
  h.textContent = title;
  const close = document.createElement("button");
  close.className = "small";
  close.textContent = "×";
  close.title = "Close (Esc)";
  head.append(h, close);
  box.append(head);
  backdrop.append(box);
  const done = () => {
    backdrop.remove();
    onClose();
  };
  close.onclick = done;
  backdrop.addEventListener("mousedown", (e) => {
    if (e.target === backdrop) done();
  });
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      done();
    }
  });
  document.body.append(backdrop);
  // Esc reaches the window also when nothing in it can be typed in or picked.
  box.tabIndex = -1;
  box.focus();
  return { box, done };
}

/**
 * Insert Citation. With `existing` (a citation chip's position), edits that
 * citation instead of adding a new one.
 */
export function citationDialog(editor: Editor, entries: BibEntry[], existing?: { pos: number; attrs: CitationAttrs }) {
  const { box, done } = modal(existing ? "Edit citation" : "Insert citation", () => editor.commands.focus());

  if (!entries.length) {
    const p = document.createElement("p");
    p.className = "modal-note";
    p.innerHTML =
      "This document has no references yet. In the <b>References</b> tab, choose <b>Manage references</b> to add them by DOI, from a file or by hand, " +
      "or <b>Link library</b> to use the .bib file that Zotero keeps updated (Zotero: <i>File → Export Library…</i>, format <i>Better BibTeX</i>, tick <i>Keep updated</i>).";
    box.append(p);
    return;
  }

  const chosen: string[] = existing ? [...existing.attrs.keys] : [];
  const search = Object.assign(document.createElement("input"), {
    placeholder: "Search author, year or title",
    className: "modal-search",
  });
  const chips = document.createElement("div");
  chips.className = "chosen";
  const list = document.createElement("div");
  list.className = "ref-list";
  const page = Object.assign(document.createElement("input"), {
    placeholder: "e.g. p. 12",
    value: existing?.attrs.supplement ?? "",
    className: "small-input",
  });
  const form = document.createElement("select");
  for (const [v, label] of [
    ["normal", "Normal: [1] or (Smith 2020)"],
    ["prose", "In text: Smith (2020)"],
    ["year", "Year only: (2020)"],
  ]) {
    form.append(new Option(label, v, false, v === (existing?.attrs.form ?? "normal")));
  }
  const options = document.createElement("div");
  options.className = "modal-row";
  const pageLabel = document.createElement("label");
  pageLabel.append("Page or note ", page);
  const formLabel = document.createElement("label");
  formLabel.append("Form ", form);
  options.append(pageLabel, formLabel);

  const insert = Object.assign(document.createElement("button"), {
    className: "primary",
    textContent: existing ? "Update" : "Insert",
  });
  const footer = document.createElement("div");
  footer.className = "modal-foot";
  const hint = document.createElement("span");
  hint.className = "modal-note";
  hint.textContent = "Click to add; Enter adds the first match. Several references become one citation.";
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  cancel.onclick = done;
  buttons.append(cancel, insert);
  footer.append(hint, buttons);
  box.append(search, chips, list, options, footer);

  const byKey = new Map(entries.map((e) => [e.key, e]));
  let shown: BibEntry[] = [];

  const drawChosen = () => {
    chips.replaceChildren(
      ...chosen.map((k) => {
        const e = byKey.get(k);
        const c = document.createElement("span");
        c.className = "chip";
        c.textContent = e ? `${e.authors} ${e.year ?? ""}` : k;
        const x = document.createElement("button");
        x.className = "chip-x";
        x.textContent = "×";
        x.title = "Remove";
        x.onclick = () => {
          chosen.splice(chosen.indexOf(k), 1);
          drawChosen();
          drawList();
        };
        c.append(x);
        return c;
      }),
    );
    insert.disabled = chosen.length === 0;
  };

  const drawList = () => {
    const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    shown = entries
      .filter((e) => {
        const hay = `${e.authors} ${e.year ?? ""} ${e.title} ${e.container} ${e.key}`.toLowerCase();
        return words.every((w) => hay.includes(w));
      })
      .slice(0, 200);
    list.replaceChildren(
      ...shown.map((e) => {
        const row = document.createElement("div");
        row.className = "ref-row" + (chosen.includes(e.key) ? " picked" : "");
        const top = document.createElement("div");
        top.innerHTML = "<b></b> <span></span>";
        top.querySelector("b")!.textContent = `${e.authors || "Unknown"} ${e.year ?? "n.d."}`;
        top.querySelector("span")!.textContent = e.container;
        const title = document.createElement("div");
        title.className = "ref-title";
        title.textContent = e.title;
        row.append(top, title);
        row.onclick = () => toggle(e.key);
        return row;
      }),
    );
    if (!shown.length) list.textContent = "No matches.";
  };

  const toggle = (key: string) => {
    const i = chosen.indexOf(key);
    if (i >= 0) chosen.splice(i, 1);
    else chosen.push(key);
    drawChosen();
    drawList();
    search.focus();
  };

  const apply = () => {
    if (!chosen.length) return;
    const attrs: CitationAttrs = { keys: chosen, supplement: page.value.trim(), form: form.value };
    if (existing) {
      editor.view.dispatch(editor.state.tr.setNodeMarkup(existing.pos, undefined, attrs));
    } else {
      editor.chain().focus().insertCitation(attrs).run();
    }
    done();
  };

  search.addEventListener("input", drawList);
  search.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (search.value.trim() && shown[0] && !chosen.includes(shown[0].key)) {
        toggle(shown[0].key);
        search.value = "";
        drawList();
      } else apply();
    }
  });
  insert.onclick = apply;
  drawChosen();
  drawList();
  search.focus();
}

/** Opens the citation dialog to edit the citation chip at `pos`. */
export function editCitationAt(editor: Editor, entries: BibEntry[], pos: number) {
  const node = editor.state.doc.nodeAt(pos);
  if (node?.type.name !== "citation") return;
  editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, pos)));
  citationDialog(editor, entries, { pos, attrs: node.attrs as CitationAttrs });
}

/** Insert Cross-reference: pick a heading, figure or table. */
export function crossRefDialog(editor: Editor) {
  const { box, done } = modal("Insert cross-reference", () => editor.commands.focus());
  // Copied figures can share a label; only the first keeps it.
  const seen = new Set<string>();
  // The reference list's title can't be referred to.
  const all = targets(editor.state.doc).filter((t) => editor.state.doc.nodeAt(t.pos)?.type.name !== "bibliography").map((t) => {
    if (t.label && seen.has(t.label)) return { ...t, label: null };
    if (t.label) seen.add(t.label);
    return t;
  });

  const tabs = document.createElement("div");
  tabs.className = "modal-tabs";
  const list = document.createElement("div");
  list.className = "ref-list";
  box.append(tabs, list);

  const kinds: [Target["kind"], string][] = [
    ["figure", "Figures"],
    ["table", "Tables"],
    ["heading", "Headings"],
    ["equation", "Equations"],
    ["box", "Boxes"],
  ];
  let kind: Target["kind"] = all.some((t) => t.kind === "figure") ? "figure" : all.some((t) => t.kind === "table") ? "table" : "heading";

  const pick = (t: Target, panel = "") => {
    const label = ensureLabel(editor, t);
    done();
    editor.chain().focus().insertCrossRef(label, panel).run();
  };

  const draw = () => {
    tabs.replaceChildren(
      ...kinds.map(([k, label]) => {
        const b = document.createElement("button");
        b.className = "small" + (k === kind ? " active" : "");
        b.textContent = `${label} (${all.filter((t) => t.kind === k).length})`;
        b.onclick = () => {
          kind = k;
          draw();
        };
        return b;
      }),
    );
    const items = all.filter((t) => t.kind === kind);
    const row = (t: Target, panel: string, text: string) => {
      const r = document.createElement("div");
      r.className = "ref-row" + (panel ? " ref-panel" : "");
      r.tabIndex = 0;
      const b = document.createElement("b");
      b.textContent = targetName(t) + panel;
      const span = document.createElement("span");
      span.textContent = `  ${text}`;
      r.append(b, span);
      r.onclick = () => pick(t, panel);
      r.onkeydown = (e) => {
        if (e.key === "Enter") pick(t, panel);
      };
      return r;
    };
    // A figure made of panels: the whole figure, then each panel (Figure 2B).
    list.replaceChildren(...items.flatMap((t) => [row(t, "", t.text), ...(t.panels ?? []).map((p) => row(t, p, `panel ${p}`))]));
    if (!items.length) {
      list.textContent =
        kind === "table" ? "No tables with a caption yet. Only captioned tables are numbered." : `No ${kind}s yet.`;
    }
    (list.firstElementChild as HTMLElement | null)?.focus();
  };
  draw();
}
