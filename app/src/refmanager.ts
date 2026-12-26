// The reference manager (References → Manage references): every source
// in the document's library, which are cited and how often, with adding
// (by DOI, PubMed ID or ISBN, from a .bib/.ris file, or by hand), editing,
// duplicates and removing unused ones. References from the linked Zotero
// library are read-only here: Zotero stays their master, unless one is
// detached to edit it in Scrift.

import type { Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { open as openDialog, save as saveDialog } from "@tauri-apps/plugin-dialog";
import { helpDialog } from "./help";

export type Ref = {
  key: string;
  kind: string;
  title: string;
  authors: string[];
  editors: string[];
  year: string;
  container: string;
  volume: string;
  issue: string;
  pages: string;
  publisher: string;
  place: string;
  edition: string;
  doi: string;
  pmid: string;
  isbn: string;
  url: string;
  note: string;
};
type Entry = { source: "own" | "zotero"; reference: Ref };

const KINDS: [string, string][] = [
  ["article", "Journal article"],
  ["book", "Book"],
  ["chapter", "Book chapter"],
  ["report", "Report"],
  ["thesis", "Thesis"],
  ["web", "Web page"],
  ["misc", "Other"],
];

const blank = (): Ref => ({
  key: "",
  kind: "article",
  title: "",
  authors: [],
  editors: [],
  year: "",
  container: "",
  volume: "",
  issue: "",
  pages: "",
  publisher: "",
  place: "",
  edition: "",
  doi: "",
  pmid: "",
  isbn: "",
  url: "",
  note: "",
});

const short = (r: Ref) => {
  const last = (a: string) => a.split(",")[0]!.trim();
  const n = r.authors.length;
  const who = n === 0 ? "No author" : n === 1 ? last(r.authors[0]!) : n === 2 ? `${last(r.authors[0]!)} & ${last(r.authors[1]!)}` : `${last(r.authors[0]!)} et al.`;
  return `${who} ${r.year || "n.d."}`;
};

/** Citation counts and positions per key, in document order. */
function citations(editor: Editor) {
  const out = new Map<string, number[]>();
  editor.state.doc.descendants((node, pos) => {
    if (node.type.name !== "citation") return;
    for (const k of node.attrs.keys as string[]) {
      const list = out.get(k) ?? [];
      list.push(pos);
      out.set(k, list);
    }
  });
  return out;
}

/** Changes citation keys in the document (after a key rename or a merge). */
function rekey(editor: Editor, from: Set<string>, to: string) {
  const tr = editor.state.tr;
  editor.state.doc.descendants((node, pos) => {
    if (node.type.name !== "citation") return;
    const keys = node.attrs.keys as string[];
    if (!keys.some((k) => from.has(k))) return;
    const next = [...new Set(keys.map((k) => (from.has(k) ? to : k)))];
    tr.setNodeMarkup(pos, undefined, { ...node.attrs, keys: next });
  });
  if (tr.docChanged) editor.view.dispatch(tr);
}

/** Groups of references that look like the same work. */
function duplicates(entries: Entry[]): Entry[][] {
  const groups = new Map<string, Entry[]>();
  const norm = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  for (const e of entries) {
    const r = e.reference;
    const id = r.doi ? `d:${r.doi.toLowerCase()}` : `t:${norm(r.title)}:${r.year}`;
    if (!r.doi && !norm(r.title)) continue;
    groups.set(id, [...(groups.get(id) ?? []), e]);
  }
  // Also join a DOI group with a no-DOI entry of the same title and year.
  return [...groups.values()].filter((g) => g.length > 1);
}

export function referenceManager(editor: Editor, hooks: { changed: () => Promise<void> | void; status: (s: string, error?: boolean) => void }) {
  let entries: Entry[] = [];
  let tab: "cited" | "all" | "dups" = "cited";
  let query = "";
  let selected: string | null = null;
  let draft: Ref | null = null; // a reference being added
  let draftOriginal: string | null = null;

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal refman";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Reference library");
  box.innerHTML = `
    <div class="modal-head"><strong>Reference library</strong>
      <div class="row-tight">
        <button class="small rm-add-id" title="Look up an article by its DOI or PubMed ID">Add by DOI / PubMed ID</button>
        <button class="small rm-add-isbn" title="Look up a book by its ISBN (in Open Library, or else Google Books)">Add by ISBN</button>
        <button class="small rm-add-file" title="Add the references in a .bib or .ris file (from EndNote, Mendeley or a journal), or Word's Sources.xml">Add from file</button>
        <button class="small rm-add-hand">Add by hand</button>
        <button class="small icon-x rm-close" title="Close (Esc)">×</button>
      </div>
    </div>
    <div class="rm-bar">
      <div class="modal-tabs rm-tabs"></div>
      <input class="modal-search rm-search" placeholder="Search author, title, year, journal…" />
      <button class="small rm-export" title="Save every reference in the library as BibTeX (.bib), RIS (.ris, for EndNote and Mendeley) or Word's source list (.xml)">Export…</button>
      <button class="small rm-unused" title="Remove the references you added that are not cited anywhere">Remove unused</button>
    </div>
    <div class="rm-body"><div class="rm-list ref-list"></div><div class="rm-detail"></div></div>
    <p class="modal-note rm-note">Add from file takes .bib, .ris and Word's Sources.xml. <button class="link-btn rm-formats">More about adding references</button></p>`;
  backdrop.append(box);
  document.body.append(backdrop);
  const listEl = box.querySelector<HTMLElement>(".rm-list")!;
  const detail = box.querySelector<HTMLElement>(".rm-detail")!;
  const tabs = box.querySelector<HTMLElement>(".rm-tabs")!;
  const note = box.querySelector<HTMLElement>(".rm-note")!;
  const search = box.querySelector<HTMLInputElement>(".rm-search")!;

  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape" && !document.querySelector(".help-dialog")) close();
  };
  const close = () => {
    window.removeEventListener("keydown", onKey, true);
    backdrop.remove();
    editor.commands.focus();
  };
  window.addEventListener("keydown", onKey, true);
  box.querySelector<HTMLButtonElement>(".rm-close")!.onclick = close;
  box.querySelector<HTMLButtonElement>(".rm-formats")!.onclick = () => helpDialog(hooks.status, "add-references-without-zotero");
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  search.addEventListener("input", () => {
    query = search.value.toLowerCase();
    drawList();
  });

  const reload = async (select?: string) => {
    entries = await invoke<Entry[]>("library_entries").catch((e) => {
      hooks.status(String(e), true);
      return [];
    });
    if (select !== undefined) selected = select;
    draw();
  };

  const after = async (select?: string, message?: string) => {
    await reload(select);
    await hooks.changed();
    if (message) note.textContent = message;
  };

  // ---- Adding ----
  box.querySelector<HTMLButtonElement>(".rm-add-hand")!.onclick = () => {
    draft = blank();
    draftOriginal = null;
    selected = null;
    drawDetail();
  };
  /** A box to paste an identifier in, looked up online. */
  const lookupBox = (heading: string, hint: string, placeholder: string) => {
    selected = null;
    draft = null;
    detail.innerHTML = `<div class="rm-lookup"><b></b><p class="modal-note"></p>
      <div class="row-tight"><input class="rm-id" /><button class="primary rm-go">Look up</button></div>
      <p class="rm-msg"></p></div>`;
    detail.querySelector("b")!.textContent = heading;
    detail.querySelector("p")!.textContent = hint;
    const input = detail.querySelector<HTMLInputElement>(".rm-id")!;
    input.placeholder = placeholder;
    const msg = detail.querySelector<HTMLElement>(".rm-msg")!;
    const go = async () => {
      if (!input.value.trim()) return;
      msg.className = "rm-msg";
      msg.textContent = "Looking up…";
      try {
        const r = await invoke<Ref>("lookup_reference", { input: input.value });
        const digits = (s: string) => s.replace(/[^0-9X]/gi, "").toUpperCase();
        const dupe = entries.find(
          (e) =>
            (r.doi && e.reference.doi.toLowerCase() === r.doi.toLowerCase()) ||
            (r.pmid && e.reference.pmid === r.pmid) ||
            (r.isbn && digits(e.reference.isbn ?? "") === digits(r.isbn)),
        );
        if (dupe) {
          selected = dupe.reference.key;
          draw();
          note.textContent = "That reference is already in the library.";
          return;
        }
        draft = { ...blank(), ...r };
        draftOriginal = null;
        drawDetail();
        note.textContent = "Check the details, then Save.";
      } catch (e) {
        msg.className = "rm-msg error";
        msg.textContent = String(e);
      }
    };
    detail.querySelector<HTMLButtonElement>(".rm-go")!.onclick = go;
    input.addEventListener("keydown", (e) => e.key === "Enter" && void go());
    input.focus();
  };
  box.querySelector<HTMLButtonElement>(".rm-add-id")!.onclick = () =>
    lookupBox("Add by DOI or PubMed ID", "Paste a DOI (10.1016/…, or a doi.org link) or a PubMed ID. Scrift looks it up online.", "10.1001/jama.2020.1585  or  31978945");
  box.querySelector<HTMLButtonElement>(".rm-add-isbn")!.onclick = () =>
    lookupBox(
      "Add a book by ISBN",
      "Type or paste the ISBN from the back of the book or its copyright page (10 or 13 digits, hyphens are fine). Scrift looks it up in Open Library, or else in Google Books.",
      "978-0-7817-5564-1",
    );
  box.querySelector<HTMLButtonElement>(".rm-add-file")!.onclick = async () => {
    const path = await openDialog({ multiple: false, title: "Add references from a file", filters: [{ name: "References", extensions: ["bib", "ris", "xml", "txt"] }] });
    if (typeof path !== "string") return;
    try {
      const s = await invoke<{ added: number; skipped: number }>("import_reference_file", { path });
      tab = "all";
      await after(undefined, `${s.added} reference${s.added === 1 ? "" : "s"} added${s.skipped ? `; ${s.skipped} already in the library were skipped` : ""}.`);
    } catch (e) {
      note.textContent = String(e);
    }
  };

  box.querySelector<HTMLButtonElement>(".rm-export")!.onclick = async () => {
    const path = await saveDialog({
      title: "Export the references",
      defaultPath: "references.bib",
      filters: [
        { name: "BibTeX (Zotero, LaTeX, Typst)", extensions: ["bib"] },
        { name: "RIS (EndNote, Mendeley, Zotero)", extensions: ["ris"] },
        { name: "Word source list", extensions: ["xml"] },
      ],
    });
    if (typeof path !== "string") return;
    const file = /\.(bib|ris|xml)$/i.test(path) ? path : `${path}.bib`;
    try {
      const n = await invoke<number>("export_references", { path: file });
      const where = file.split(/[\\/]/).pop();
      note.textContent = `${n} reference${n === 1 ? "" : "s"} saved to ${where}.${
        /\.xml$/i.test(file) ? " In Word: References → Manage Sources → Browse, open the file and copy the sources across." : ""
      }`;
    } catch (e) {
      note.textContent = String(e);
    }
  };

  box.querySelector<HTMLButtonElement>(".rm-unused")!.onclick = async () => {
    const cited = citations(editor);
    const unused = entries.filter((e) => e.source === "own" && !cited.has(e.reference.key));
    const zotero = entries.filter((e) => e.source === "zotero" && !cited.has(e.reference.key)).length;
    if (!unused.length) {
      note.textContent = zotero ? `All references you added are cited. ${zotero} uncited ones come from Zotero; remove them there.` : "Every reference is cited.";
      return;
    }
    detail.innerHTML = `<div class="rm-lookup"><b>Remove ${unused.length} unused reference${unused.length === 1 ? "" : "s"}?</b>
      <p class="modal-note">These were added in Scrift and are not cited anywhere in the document.${zotero ? ` ${zotero} uncited references from Zotero are left alone.` : ""}</p>
      <ul class="rm-unused-list"></ul><div class="row-tight"><button class="rm-cancel">Cancel</button><button class="primary rm-confirm">Remove</button></div></div>`;
    const ul = detail.querySelector("ul")!;
    unused.slice(0, 30).forEach((e) => ul.append(Object.assign(document.createElement("li"), { textContent: `${short(e.reference)} · ${e.reference.title}` })));
    if (unused.length > 30) ul.append(Object.assign(document.createElement("li"), { textContent: `… and ${unused.length - 30} more` }));
    detail.querySelector<HTMLButtonElement>(".rm-cancel")!.onclick = () => drawDetail();
    detail.querySelector<HTMLButtonElement>(".rm-confirm")!.onclick = async () => {
      const n = await invoke<number>("delete_references", { keys: unused.map((e) => e.reference.key) });
      selected = null;
      await after(undefined, `${n} unused reference${n === 1 ? "" : "s"} removed.`);
    };
  };

  // ---- Drawing ----
  function draw() {
    const cited = citations(editor);
    const dups = duplicates(entries);
    const counts = { cited: entries.filter((e) => cited.has(e.reference.key)).length, all: entries.length, dups: dups.length };
    tabs.replaceChildren(
      ...(
        [
          ["cited", `In this document (${counts.cited})`],
          ["all", `All (${counts.all})`],
          ["dups", `Possible duplicates (${counts.dups})`],
        ] as const
      ).map(([k, label]) => {
        const b = Object.assign(document.createElement("button"), { className: "small" + (tab === k ? " active" : ""), textContent: label });
        b.onclick = () => {
          tab = k;
          draw();
        };
        return b;
      }),
    );
    drawList();
    drawDetail();
  }

  function row(e: Entry, cited: Map<string, number[]>) {
    const r = e.reference;
    const div = document.createElement("div");
    div.className = "ref-row rm-row" + (r.key === selected ? " picked" : "");
    div.tabIndex = 0;
    const n = cited.get(r.key)?.length ?? 0;
    div.innerHTML = `<div class="rm-row-top"><b></b><span class="rm-badges"></span></div><div class="ref-title"></div><span class="rm-container"></span>`;
    div.querySelector("b")!.textContent = short(r);
    div.querySelector(".ref-title")!.textContent = r.title || "(no title)";
    div.querySelector(".rm-container")!.textContent = [r.container, r.volume && `${r.volume}${r.issue ? `(${r.issue})` : ""}`].filter(Boolean).join(" ");
    const badges = div.querySelector(".rm-badges")!;
    if (n) badges.append(Object.assign(document.createElement("span"), { className: "rm-badge cited", textContent: `cited ×${n}` }));
    if (e.source === "zotero") badges.append(Object.assign(document.createElement("span"), { className: "rm-badge zotero", textContent: "Zotero" }));
    div.onclick = () => {
      selected = r.key;
      draft = null;
      drawList();
      drawDetail();
    };
    div.onkeydown = (ev) => ev.key === "Enter" && div.click();
    return div;
  }

  function drawList() {
    const cited = citations(editor);
    const match = (e: Entry) => {
      if (!query) return true;
      const r = e.reference;
      return [r.title, r.authors.join(" "), r.year, r.container, r.key, r.doi, r.isbn ?? ""].join(" ").toLowerCase().includes(query);
    };
    if (tab === "dups") {
      const groups = duplicates(entries);
      if (!groups.length) {
        listEl.innerHTML = `<p class="nav-empty rm-empty">No duplicates found (same DOI, or same title and year).</p>`;
        return;
      }
      listEl.replaceChildren(
        ...groups.map((g) => {
          const wrap = document.createElement("div");
          wrap.className = "rm-group";
          g.forEach((e) => {
            const r = row(e, cited);
            const keep = Object.assign(document.createElement("button"), { className: "small", textContent: "Keep this one", title: "Citations of the others are moved to this one; the others you added are removed" });
            keep.onclick = async (ev) => {
              ev.stopPropagation();
              const others = g.filter((x) => x !== e);
              rekey(editor, new Set(others.map((x) => x.reference.key)), e.reference.key);
              const own = others.filter((x) => x.source === "own").map((x) => x.reference.key);
              if (own.length) await invoke("delete_references", { keys: own });
              const z = others.length - own.length;
              await after(e.reference.key, `Merged. ${z ? `${z} copy in Zotero is no longer cited; remove it in Zotero.` : ""}`);
            };
            r.append(keep);
            wrap.append(r);
          });
          return wrap;
        }),
      );
      return;
    }
    const shown = entries.filter((e) => (tab === "all" || cited.has(e.reference.key)) && match(e));
    // In this document: in the order first cited, as a numbered list reads.
    if (tab === "cited") shown.sort((a, b) => cited.get(a.reference.key)![0]! - cited.get(b.reference.key)![0]!);
    if (!shown.length) {
      listEl.innerHTML = `<p class="nav-empty rm-empty">${query ? "Nothing matches the search." : tab === "cited" ? "Nothing is cited yet. Insert citations with References → Insert citation (Ctrl+Shift+C)." : "The library is empty. Link your Zotero library or add references above."}</p>`;
      return;
    }
    listEl.replaceChildren(...shown.map((e) => row(e, cited)));
  }

  function drawDetail() {
    const entry = entries.find((e) => e.reference.key === selected);
    if (!draft && !entry) {
      detail.innerHTML = `<p class="nav-empty rm-empty">Select a reference to see or edit it.</p>`;
      return;
    }
    const readOnly = !draft && entry!.source === "zotero";
    const r: Ref = draft ?? structuredClone(entry!.reference);
    const original = draft ? draftOriginal : entry!.reference.key;
    const form = document.createElement("div");
    form.className = "rm-form";
    const field = (label: string, value: string, set: (v: string) => void, opts: { wide?: boolean; placeholder?: string; area?: boolean } = {}) => {
      const l = document.createElement("label");
      l.className = "rm-field" + (opts.wide ? " wide" : "");
      const span = Object.assign(document.createElement("span"), { textContent: label });
      const input = opts.area ? document.createElement("textarea") : document.createElement("input");
      input.value = value;
      input.placeholder = opts.placeholder ?? "";
      input.readOnly = readOnly;
      if (opts.area) (input as HTMLTextAreaElement).rows = 3;
      input.addEventListener("input", () => set(input.value));
      l.append(span, input);
      return l;
    };
    const kind = document.createElement("label");
    kind.className = "rm-field";
    kind.innerHTML = "<span>Type</span>";
    const sel = document.createElement("select");
    KINDS.forEach(([v, t]) => sel.append(new Option(t, v)));
    sel.value = r.kind || "article";
    sel.disabled = readOnly;
    sel.onchange = () => {
      r.kind = sel.value;
      relabel();
    };
    kind.append(sel);
    const containerField = field("Journal", r.container, (v) => (r.container = v));
    const publisherField = field("Publisher", r.publisher, (v) => (r.publisher = v));
    const editionField = field("Edition", r.edition, (v) => (r.edition = v), { placeholder: "2" });
    const placeField = field("Place", r.place, (v) => (r.place = v), { placeholder: "City of the publisher" });
    const isbnField = field("ISBN", r.isbn ?? "", (v) => (r.isbn = v));
    const relabel = () => {
      containerField.querySelector("span")!.textContent = r.kind === "chapter" ? "Book title" : r.kind === "web" ? "Website" : "Journal";
      publisherField.querySelector("span")!.textContent = r.kind === "thesis" ? "University" : r.kind === "report" ? "Institution" : "Publisher";
      // Books have an edition, a place and an ISBN; articles hide them unless filled in.
      const bookish = ["book", "chapter", "report", "thesis"].includes(r.kind);
      editionField.hidden = !bookish && !r.edition;
      placeField.hidden = !bookish && !r.place;
      isbnField.hidden = !bookish && !r.isbn;
    };
    relabel();
    form.append(
      kind,
      field("Key", r.key, (v) => (r.key = v), { placeholder: "made automatically" }),
      field("Title", r.title, (v) => (r.title = v), { wide: true, area: true }),
      field("Authors (one per line: Last, First)", r.authors.join("\n"), (v) => (r.authors = v.split(/[;\n]/).map((x) => x.trim()).filter(Boolean)), { wide: true, area: true }),
      field("Year", r.year, (v) => (r.year = v)),
      containerField,
      field("Volume", r.volume, (v) => (r.volume = v)),
      field("Issue", r.issue, (v) => (r.issue = v)),
      field("Pages", r.pages, (v) => (r.pages = v), { placeholder: "101-110" }),
      publisherField,
      placeField,
      editionField,
      isbnField,
      field("DOI", r.doi, (v) => (r.doi = v), { placeholder: "10.xxxx/…" }),
      field("PubMed ID", r.pmid, (v) => (r.pmid = v)),
      field("Web address", r.url, (v) => (r.url = v), { wide: true }),
    );
    if (r.kind === "chapter" || r.editors.length) form.append(field("Editors (one per line)", r.editors.join("\n"), (v) => (r.editors = v.split(/[;\n]/).map((x) => x.trim()).filter(Boolean)), { wide: true, area: true }));

    const head = document.createElement("div");
    head.className = "rm-detail-head";
    const pos = citations(editor).get(r.key) ?? [];
    if (!draft) {
      const used = Object.assign(document.createElement("span"), { textContent: pos.length ? `Cited ${pos.length} time${pos.length === 1 ? "" : "s"}` : "Not cited in this document" });
      head.append(used);
      if (pos.length) {
        let i = 0;
        const go = Object.assign(document.createElement("button"), { className: "small", textContent: "Show in text", title: "Go to where it is cited (again for the next place)" });
        go.onclick = () => {
          const p = pos[i++ % pos.length]!;
          editor.chain().setNodeSelection(p).scrollIntoView().run();
          const dom = editor.view.nodeDOM(p) as HTMLElement | null;
          dom?.scrollIntoView({ block: "center", behavior: "smooth" });
          backdrop.classList.add("peek");
          window.setTimeout(() => backdrop.classList.remove("peek"), 1400);
        };
        head.append(go);
      }
    } else {
      head.append(Object.assign(document.createElement("b"), { textContent: draftOriginal ? "Edit reference" : "New reference" }));
    }

    const actions = document.createElement("div");
    actions.className = "rm-actions";
    if (readOnly) {
      const info = Object.assign(document.createElement("p"), {
        className: "modal-note",
        textContent: "From your Zotero library: change it in Zotero and the change comes in by itself. To change it here instead, detach it (Zotero changes to it then no longer come in).",
      });
      const detach = Object.assign(document.createElement("button"), { textContent: "Detach to edit" });
      detach.onclick = async () => {
        await invoke("detach_reference", { key: r.key });
        await after(r.key, "Detached: this reference can now be edited here.");
      };
      actions.append(info, detach);
    } else {
      if (!draft && entry) {
        const del = Object.assign(document.createElement("button"), { textContent: pos.length ? `Delete (cited ${pos.length}×)` : "Delete" });
        del.onclick = async () => {
          if (pos.length && !del.classList.contains("confirm")) {
            del.classList.add("confirm");
            del.textContent = "Its citations will show [?]. Delete anyway";
            return;
          }
          await invoke("delete_references", { keys: [r.key] });
          selected = null;
          await after(undefined, "Reference deleted.");
        };
        actions.append(del);
      }
      if (draft) {
        const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
        cancel.onclick = () => {
          draft = null;
          drawDetail();
        };
        actions.append(cancel);
      }
      const save = Object.assign(document.createElement("button"), { className: "primary", textContent: "Save" });
      save.onclick = async () => {
        try {
          const saved = await invoke<Ref>("save_reference", { reference: r, original });
          // A changed key: citations in the text follow it.
          if (original && saved.key !== original) rekey(editor, new Set([original]), saved.key);
          draft = null;
          tab = tab === "dups" ? "all" : citations(editor).has(saved.key) ? tab : "all";
          await after(saved.key, "Saved.");
        } catch (e) {
          note.textContent = String(e);
        }
      };
      actions.append(save);
    }
    detail.replaceChildren(head, form, actions);
  }

  void reload();
  search.focus();
}
