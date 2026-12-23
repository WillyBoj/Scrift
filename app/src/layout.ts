// The Layout tab: the document's design and every layout setting. Settings
// are saved in the document (settings.json inside the .scrift file) and
// turned into Typst by the engine. Picking a design replaces them all with
// that design's settings; "Undo" in the status bar brings the old ones back.

import { invoke } from "@tauri-apps/api/core";
import { setHeadingNumbering } from "./references";
import { popover } from "./format";

export type HeadingStyle = { size: number; bold: boolean; italic: boolean; smallCaps: boolean; above: number; below: number };
export type Layout = {
  design: string;
  paper: string;
  margins: string;
  bodyFont: string;
  headingFont: string;
  fontSize: number;
  lineSpacing: string;
  justify: boolean;
  paragraphs: string;
  columns: number;
  numbering: string;
  numberedDepth: number;
  headings: HeadingStyle[];
  chapterNewPage: boolean;
  titlePage: boolean;
  pageNumbers: string;
  pageNumberFormat: string;
  plainFirstPage: boolean;
  headerText: string;
  headerAlign: string;
  header: string[];
  footer: string[];
  mirrorEven: boolean;
  contents: { title: string; dots: boolean; pageNumbers: string; indent: number; boldTopLevel: boolean };
  references: { title: string; fontSize: number; spacing: string; hangingIndent: boolean };
  lists: { itemSpacing: number; around: number; indent: number; gap: number };
  styles: Styles;
  lineNumbers: LineNumbers;
  info: DocumentInfo;
  /** R blocks show their code in the PDF unless a block says otherwise. */
  rShowCode: boolean;
  /** References → Abbreviations (abbreviations.ts). */
  abbreviations: { check: boolean; entries: { short: string; long: string }[]; ignored: string[] };
};

/** Layout → Line numbers. */
export type LineNumbers = {
  on: boolean;
  every: number;
  restart: "page" | "document";
  skipFront: boolean;
  skipReferences: boolean;
  skipTables: boolean;
};

/** File → Info: the document's properties. */
export type DocumentInfo = {
  title: string;
  authors: string[];
  subject: string;
  keywords: string[];
  description: string;
  created: string;
};

/** A style's changes from the design; a missing value keeps the design's. */
export type Look = Partial<{
  font: string;
  size: number;
  color: string;
  bold: boolean;
  italic: boolean;
  smallCaps: boolean;
  align: string;
  above: number;
  below: number;
  indent: number;
  leading: number;
}>;
export type Styles = {
  body: Look;
  title: Look;
  headings: Look[];
  quote: Look;
  caption: Look;
  footnote: Look;
  references: Look;
  table: Look;
};
type Resolved = Required<Look>;

type Hooks = {
  /** Typeset again and save, after a change. */
  changed: () => Promise<void>;
  /** Layout → Columns → Choose for each section…. */
  sectionColumns: () => void;
  status: (text: string, action?: { label: string; run: () => void }) => void;
};

let layout: Layout | null = null;
let hooks: Hooks;
let fonts: string[] = [];

/** Fonts listed first, in this order, when installed. */
const FEATURED = [
  "New Computer Modern",
  "Libertinus Serif",
  "Source Serif 4",
  "Source Sans 3",
  "Times New Roman",
  "Cambria",
  "Georgia",
  "Palatino Linotype",
  "Calibri",
  "Arial",
  "Segoe UI",
];

export function setupLayout(h: Hooks) {
  hooks = h;
  document.querySelectorAll<HTMLButtonElement>("[data-design]").forEach((b) => {
    b.addEventListener("click", () => void applyDesign(b.dataset.design!));
  });
  document.querySelectorAll<HTMLSelectElement>("select[data-layout]").forEach((sel) => {
    sel.addEventListener("change", () => {
      if (!layout) return;
      const key = sel.dataset.layout as keyof Layout;
      if (key === "columns" && sel.value === "sections") {
        sel.value = String(layout.columns);
        hooks.sectionColumns();
        return;
      }
      let value: unknown = sel.value;
      if (sel.hasAttribute("data-number")) value = Number(sel.value);
      if (sel.hasAttribute("data-bool")) value = sel.value === "true";
      const next = { ...layout, [key]: value } as Layout;
      if (key === "bodyFont") next.styles = { ...next.styles, body: { ...next.styles.body, font: undefined } };
      void save(next);
    });
  });
  setupMenus();
}

/** A row of choices in a menu; the current one is marked. */
function choices<T>(pop: HTMLElement, close: () => void, head: string, items: [T, string][], current: T, pick: (v: T) => void) {
  pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: head }));
  for (const [v, label] of items) {
    const b = Object.assign(document.createElement("button"), { className: "fmt-size menu-item" + (v === current ? " on" : ""), textContent: label });
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => {
      close();
      pick(v);
    };
    pop.append(b);
  }
}

const NUMBERINGS: [string, string][] = [
  ["1.1", "1 · 1.1 · 1.1.1"],
  ["1.1.", "1. · 1.1. · 1.1.1."],
  ["I.A.1", "I · I.A · I.A.1"],
  ["A.1", "A · A.1 · A.1.1"],
  ["none", "No numbers"],
];
const PAGE_PLACES: [string, string][] = [
  ["top-left", "Top left"],
  ["top-center", "Top centre"],
  ["top-right", "Top right"],
  ["bottom-left", "Bottom left"],
  ["bottom-center", "Bottom centre"],
  ["bottom-right", "Bottom right"],
];
const PAGE_FORMATS: [string, string][] = [
  ["1", "3"],
  ["page", "Page 3"],
  ["page-of", "Page 3 of 12"],
  ["dash", "– 3 –"],
];

/** Home → Numbering and Layout → Page numbers: menus instead of loose dropdowns. */
function setupMenus() {
  const numberingBtn = document.querySelector<HTMLButtonElement>("#btn-numbering");
  numberingBtn?.addEventListener("click", () => {
    if (!layout) return;
    const l = layout;
    const { pop, close } = popover(numberingBtn, "fmt-menu");
    choices(pop, close, "Heading numbers", NUMBERINGS, l.numbering, (v) => void save({ ...l, numbering: v }));
    choices(
      pop,
      close,
      "Numbered levels",
      [
        [1, "Heading 1"],
        [2, "Heading 1–2"],
        [3, "Heading 1–3"],
        [4, "Heading 1–4"],
      ],
      l.numberedDepth,
      (v) => void save({ ...l, numberedDepth: v }),
    );
    choices(
      pop,
      close,
      "Chapters",
      [
        [false, "Run on"],
        [true, "Each Heading 1 on a new page"],
      ],
      l.chapterNewPage,
      (v) => void save({ ...l, chapterNewPage: v }),
    );
  });

  const pageBtn = document.querySelector<HTMLButtonElement>("#btn-page-numbers");
  pageBtn?.addEventListener("click", () => {
    if (!layout) return;
    const l = layout;
    const { pop, close } = popover(pageBtn, "fmt-menu page-menu");
    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "Where" }));
    const grid = document.createElement("div");
    grid.className = "page-places";
    for (const [v, label] of [...PAGE_PLACES, ["none", "None"] as [string, string]]) {
      const b = Object.assign(document.createElement("button"), { className: "page-place" + (v === l.pageNumbers ? " on" : ""), title: label });
      // A small page with the number where it goes.
      const page = document.createElement("span");
      page.className = `mini-page at-${v}`;
      if (v !== "none") page.append(Object.assign(document.createElement("i"), { textContent: "3" }));
      b.append(page, Object.assign(document.createElement("span"), { textContent: label }));
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        close();
        void save({ ...l, pageNumbers: v });
      };
      grid.append(b);
    }
    pop.append(grid);
    choices(pop, close, "Looks like", PAGE_FORMATS, l.pageNumberFormat, (v) => void save({ ...l, pageNumberFormat: v }));
    const first = Object.assign(document.createElement("button"), {
      className: "fmt-size menu-item" + (l.plainFirstPage ? " on" : ""),
      textContent: (l.plainFirstPage ? "✓ " : "") + "No number on the first page",
    });
    first.onclick = () => {
      close();
      void save({ ...l, plainFirstPage: !l.plainFirstPage });
    };
    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "First page" }), first);
  });

  // Layout → Line numbers, as in Word's Page Setup group.
  const linesBtn = document.querySelector<HTMLButtonElement>("#btn-line-numbers");
  linesBtn?.addEventListener("click", () => {
    if (!layout) return;
    const l = layout;
    const n = l.lineNumbers;
    const set = (patch: Partial<LineNumbers>) => void save({ ...l, lineNumbers: { ...n, ...patch } });
    const { pop, close } = popover(linesBtn, "fmt-menu");
    choices<string>(
      pop,
      close,
      "Line numbers",
      [
        ["none", "None"],
        ["page", "Restart each page"],
        ["document", "Continuous"],
      ],
      n.on ? n.restart : "none",
      (v) => set(v === "none" ? { on: false } : { on: true, restart: v as LineNumbers["restart"] }),
    );
    choices<number>(
      pop,
      close,
      "Count",
      [
        [1, "Every line"],
        [5, "Every fifth line"],
      ],
      n.every,
      (v) => set({ on: true, every: v }),
    );
    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "Leave out" }));
    for (const [key, label] of [
      ["skipFront", "Front page"],
      ["skipReferences", "Reference list"],
      ["skipTables", "Tables"],
    ] as const) {
      const b = Object.assign(document.createElement("button"), { className: "fmt-size menu-item" + (n[key] ? " on" : ""), textContent: (n[key] ? "✓ " : "") + label });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        close();
        set({ [key]: !n[key] });
      };
      pop.append(b);
    }
  });

  // Right-click a style in the gallery: change that style.
  const keys: Record<string, string> = { paragraph: "body", title: "title", h1: "heading1", h2: "heading2", h3: "heading3", h4: "heading4", quote: "quote" };
  document.querySelectorAll<HTMLButtonElement>("#styles-gallery [data-style]").forEach((b) => {
    b.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      e.stopPropagation();
      void styleEditorDialog(keys[b.dataset.style!] ?? "body");
    });
    b.title += " — right-click to change this style";
  });
}

/** Loads the open document's layout into the Layout tab. */
export async function loadLayout() {
  layout = await invoke<Layout>("get_layout");
  if (!fonts.length) fonts = await invoke<string[]>("list_fonts").catch(() => []);
  show();
}

/** Fonts available for the document (bundled and installed). */
export function getFonts() {
  return fonts;
}

/** The document's body font and size, as text without its own font gets. */
export function documentText() {
  const b = layout?.styles?.body ?? {};
  return { font: b.font || layout?.bodyFont || "New Computer Modern", size: b.size || layout?.fontSize || 11 };
}

/** The body text's alignment and line spacing (what Home → Paragraph shows by default). */
export function paragraphDefaults() {
  const b = layout?.styles?.body ?? {};
  const leading = b.leading ?? ({ onehalf: 1.5, double: 2 } as Record<string, number>)[layout?.lineSpacing ?? ""] ?? 1;
  return { align: b.align ?? (layout?.justify === false ? "left" : "justify"), leading };
}

/** The document's paper size: a4, us-letter or iso-b5. */
export function currentPaper() {
  return layout?.paper ?? "a4";
}

/** Changes the paper size (e.g. B5 for a printed thesis). */
export async function setPaper(paper: string) {
  if (!layout || layout.paper === paper) return;
  await save({ ...layout, paper });
}

/** The open document's layout (null while none is open). */
export function getLayout() {
  return layout;
}

/** Saves a changed layout (File → Info, Layout → Line numbers) and typesets again. */
export function saveLayout(next: Layout) {
  return save(next);
}

export function clearLayout() {
  layout = null;
}

async function save(next: Layout) {
  layout = await invoke<Layout>("set_layout", { layout: next });
  show();
  document.dispatchEvent(new Event("scrift:layout"));
  await hooks.changed();
}

async function applyDesign(design: string) {
  if (!layout) return;
  const before = layout;
  const preset = await invoke<Layout>("layout_preset", { design });
  // The header and footer, and the style editor's changes, are the
  // document's own, not part of a design.
  await save({ ...preset, headerText: before.headerText, header: before.header, footer: before.footer, mirrorEven: before.mirrorEven, styles: before.styles, lineNumbers: before.lineNumbers, info: before.info, rShowCode: before.rShowCode, abbreviations: before.abbreviations });
  const name = design[0].toUpperCase() + design.slice(1);
  hooks.status(`Design: ${name}.`, { label: "Undo", run: () => void save(before) });
}

function fontOptions(select: HTMLSelectElement, value: string, allowSame: boolean) {
  select.replaceChildren();
  if (allowSame) select.append(new Option("Same font as text", ""));
  const installed = new Set(fonts);
  const featured = FEATURED.filter((f) => installed.has(f));
  const group = (label: string, names: string[]) => {
    const g = document.createElement("optgroup");
    g.label = label;
    names.forEach((n) => {
      const o = new Option(n, n);
      o.style.fontFamily = `"${n}"`;
      g.append(o);
    });
    select.append(g);
  };
  group("Recommended", featured);
  group("All fonts", fonts.filter((f) => !featured.includes(f)));
  if (value && !installed.has(value)) select.append(new Option(`${value} (not on this PC)`, value));
  select.value = value;
}

/**
 * Mirrors the styles on the editor's page: sizes relative to the body text,
 * weight, italics, colour and alignment, so the page looks like the PDF.
 */
async function editorStyles(l: Layout) {
  const r = await invoke<Record<string, Resolved>>("resolved_styles", { layout: l }).catch(() => null);
  if (!r) return;
  const base = r.body.size || 11;
  // Drawings and other pictures of the text use the body font too.
  document.documentElement.style.setProperty("--doc-font", `"${r.body.font.replace(/"/g, "")}", Cambria, Georgia, serif`);
  document.documentElement.style.setProperty("--doc-size", String(base));
  const rule = (sel: string, st: Resolved, opts: { size?: boolean; align?: boolean } = {}) => {
    const p = [
      `font-family: "${st.font.replace(/"/g, "")}", Cambria, Georgia, serif`,
      `color: ${st.color}`,
      `font-weight: ${st.bold ? 700 : 400}`,
      `font-style: ${st.italic ? "italic" : "normal"}`,
      `font-variant: ${st.smallCaps ? "small-caps" : "normal"}`,
    ];
    if (opts.size !== false) p.push(`font-size: ${(st.size / base).toFixed(3)}em`);
    if (opts.align !== false) p.push(`text-align: ${st.align}`);
    return `${sel} { ${p.join("; ")} }`;
  };
  const css = [
    rule(".tiptap", r.body, { size: false, align: false }),
    `.tiptap p { text-align: ${r.body.align}; line-height: ${(1.6 * r.body.leading).toFixed(2)}; }`,
    rule(".tiptap h1.doc-title", r.title),
    rule(".tiptap h1:not(.doc-title)", r.heading1),
    rule(".tiptap h2", r.heading2),
    rule(".tiptap h3", r.heading3),
    rule(".tiptap h4", r.heading4),
    rule(".tiptap blockquote", r.quote, { align: false }),
    rule(".tiptap figcaption, .tiptap .caption", r.caption, { align: false }),
    rule(".tiptap table", r.table, { align: false }),
  ].join("\n");
  let el = document.querySelector<HTMLStyleElement>("#doc-styles");
  if (!el) {
    el = document.createElement("style");
    el.id = "doc-styles";
    document.head.append(el);
  }
  el.textContent = css;
}

/** Shows the current settings in the ribbon. */
function show() {
  if (!layout) return;
  const l = layout;
  void editorStyles(l);
  setHeadingNumbering(l.numbering, l.numberedDepth);
  document.querySelector("#btn-line-numbers")?.classList.toggle("active", !!l.lineNumbers?.on);
  document.querySelectorAll<HTMLButtonElement>("[data-design]").forEach((b) => b.classList.toggle("active", b.dataset.design === l.design));
  document.querySelectorAll<HTMLSelectElement>("select[data-layout]").forEach((sel) => {
    const key = sel.dataset.layout as keyof Layout;
    const value = key === "bodyFont" ? l.styles?.body?.font || l.bodyFont : String(l[key]);
    if (sel.hasAttribute("data-font")) {
      fontOptions(sel, value, key === "headingFont");
      return;
    }
    if (![...sel.options].some((o) => o.value === value)) sel.append(new Option(value, value));
    sel.value = value;
  });
}

// ---- Dialogs ----

type Field =
  | { kind: "number"; key: string; label: string; min: number; max: number; step: number; unit: string }
  | { kind: "check"; key: string; label: string }
  | { kind: "select"; key: string; label: string; options: [string, string][] }
  | { kind: "text"; key: string; label: string; placeholder?: string };

/** A small form dialog. `get`/`set` read and write a copy of the layout. */
function formDialog(title: string, note: string, build: (body: HTMLElement, draft: Layout) => void) {
  if (!layout) return;
  const draft: Layout = structuredClone(layout);
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal layout-dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", title);
  backdrop.append(box);
  const close = () => backdrop.remove();
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const head = document.createElement("div");
  head.className = "modal-head";
  const strong = document.createElement("strong");
  strong.textContent = title;
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close (Esc)" });
  x.onclick = close;
  head.append(strong, x);
  const body = document.createElement("div");
  build(body, draft);
  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const p = Object.assign(document.createElement("p"), { className: "modal-note", textContent: note });
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  cancel.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: "Apply" });
  ok.onclick = () => {
    close();
    void save(draft);
  };
  buttons.append(cancel, ok);
  foot.append(p, buttons);
  box.append(head, body, foot);
  document.body.append(backdrop);
  ok.focus();
}

/** Inputs for `fields`, reading and writing `target` (an object in the draft). */
function fieldRow(fields: Field[], target: Record<string, unknown>): HTMLElement[] {
  return fields.map((f) => {
    const label = document.createElement("label");
    label.className = f.kind === "check" ? "lf lf-check" : "lf";
    const name = Object.assign(document.createElement("span"), { textContent: f.label });
    let input: HTMLInputElement | HTMLSelectElement;
    if (f.kind === "select") {
      input = document.createElement("select");
      f.options.forEach(([v, t]) => input.append(new Option(t, v)));
      input.value = String(target[f.key]);
      input.addEventListener("change", () => (target[f.key] = input.value));
    } else if (f.kind === "check") {
      input = Object.assign(document.createElement("input"), { type: "checkbox", checked: Boolean(target[f.key]) });
      input.addEventListener("change", () => (target[f.key] = (input as HTMLInputElement).checked));
      label.append(input, name);
      return label;
    } else if (f.kind === "number") {
      input = Object.assign(document.createElement("input"), { type: "number", min: String(f.min), max: String(f.max), step: String(f.step), value: String(target[f.key]) });
      input.addEventListener("input", () => {
        const n = Number(input.value);
        if (Number.isFinite(n)) target[f.key] = Math.min(f.max, Math.max(f.min, n));
      });
      const wrap = document.createElement("span");
      wrap.className = "lf-unit";
      wrap.append(input, document.createTextNode(f.unit));
      label.append(name, wrap);
      return label;
    } else {
      input = Object.assign(document.createElement("input"), { type: "text", value: String(target[f.key] ?? ""), placeholder: f.placeholder ?? "" });
      input.addEventListener("input", () => (target[f.key] = input.value));
    }
    label.append(name, input);
    return label;
  });
}

export function headingStylesDialog() {
  styleEditorDialog("heading1");
}

const STYLE_LIST: [string, string][] = [
  ["body", "Body text"],
  ["title", "Title"],
  ["heading1", "Heading 1"],
  ["heading2", "Heading 2"],
  ["heading3", "Heading 3"],
  ["heading4", "Heading 4"],
  ["quote", "Quote"],
  ["caption", "Caption"],
  ["footnote", "Footnote"],
  ["references", "Reference list"],
  ["table", "Table text"],
];

function lookOf(styles: Styles, key: string): Look {
  if (key.startsWith("heading")) {
    const i = Number(key.slice(7)) - 1;
    while (styles.headings.length < 4) styles.headings.push({});
    return styles.headings[i];
  }
  return styles[key as Exclude<keyof Styles, "headings">];
}

/**
 * The style editor: every kind of text with its font, size, colour, weight,
 * alignment and spacing. Shows the design's values; anything changed here is
 * kept when the design changes, until "Reset to design".
 */
export async function styleEditorDialog(start = "body") {
  if (!layout) return;
  const draft: Layout = structuredClone(layout);
  draft.styles ??= { body: {}, title: {}, headings: [{}, {}, {}, {}], quote: {}, caption: {}, footnote: {}, references: {}, table: {} };
  let resolved = await invoke<Record<string, Resolved>>("resolved_styles", { layout: draft });
  let current = start;

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal style-editor";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Styles");
  backdrop.append(box);
  const close = () => backdrop.remove();
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const head = document.createElement("div");
  head.className = "modal-head";
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close (Esc)" });
  x.onclick = close;
  head.append(Object.assign(document.createElement("strong"), { textContent: "Styles" }), x);

  const main = document.createElement("div");
  main.className = "se-main";
  const list = document.createElement("div");
  list.className = "se-list";
  const pane = document.createElement("div");
  pane.className = "se-pane";
  main.append(list, pane);

  const refresh = async () => {
    resolved = await invoke<Record<string, Resolved>>("resolved_styles", { layout: draft });
    render();
  };

  const render = () => {
    list.replaceChildren(
      ...STYLE_LIST.map(([key, name]) => {
        const b = Object.assign(document.createElement("button"), { className: "se-item" + (key === current ? " on" : ""), textContent: name });
        const changed = Object.values(lookOf(draft.styles, key)).some((v) => v !== undefined && v !== null);
        if (changed) b.append(Object.assign(document.createElement("i"), { title: "Changed from the design", textContent: "•" }));
        b.onclick = () => {
          current = key;
          render();
        };
        return b;
      }),
    );
    const r = resolved[current];
    const look = lookOf(draft.styles, current);
    const set = (k: keyof Look, v: unknown) => {
      (look as Record<string, unknown>)[k] = v;
      void refresh();
    };
    pane.replaceChildren();

    // Sample text in the style.
    const sample = document.createElement("div");
    sample.className = "se-sample";
    const line = document.createElement("p");
    line.textContent = STYLE_LIST.find(([k]) => k === current)![1] + " — The quick brown fox jumps over the lazy dog.";
    Object.assign(line.style, {
      fontFamily: `"${r.font}", serif`,
      fontSize: `${Math.min(r.size, 36) * 1.33}px`,
      color: r.color,
      fontWeight: r.bold ? "700" : "400",
      fontStyle: r.italic ? "italic" : "normal",
      fontVariant: r.smallCaps ? "small-caps" : "normal",
      textAlign: r.align,
      lineHeight: String(1.25 * r.leading),
    });
    sample.append(line);
    pane.append(sample);

    const grid = document.createElement("div");
    grid.className = "se-grid";
    const row = (label: string, ...inputs: (Node | string)[]) => {
      grid.append(Object.assign(document.createElement("span"), { className: "se-label", textContent: label }));
      const cell = document.createElement("div");
      cell.className = "se-cell";
      cell.append(...inputs);
      grid.append(cell);
    };

    // Font
    const font = document.createElement("select");
    const names = fonts.includes(r.font) ? fonts : [r.font, ...fonts];
    names.forEach((n) => {
      const o = new Option(n, n);
      o.style.fontFamily = `"${n}"`;
      font.append(o);
    });
    font.value = r.font;
    font.onchange = () => set("font", font.value);
    if (current.startsWith("heading") || current === "title") {
      // One font for the title and every heading level at once.
      const all = Object.assign(document.createElement("button"), { className: "small", textContent: "Use for all headings" });
      all.title = "The title and Heading 1–4 all get this font";
      all.onclick = () => {
        draft.headingFont = font.value;
        for (const h of draft.styles.headings) delete h.font;
        delete draft.styles.title.font;
        void refresh();
      };
      row("Font", font, all);
    } else {
      row("Font", font);
    }

    // Size and colour
    const size = Object.assign(document.createElement("input"), { type: "number", min: "4", max: "96", step: "0.5", value: String(r.size), className: "se-num" });
    size.onchange = () => size.value.trim() !== "" && Number.isFinite(Number(size.value)) && set("size", Math.min(96, Math.max(4, Number(size.value))));
    const color = Object.assign(document.createElement("input"), { type: "color", value: r.color, title: "Text colour" });
    color.onchange = () => set("color", color.value);
    row("Size", size, document.createTextNode("pt"), color);

    // Bold, italic, small caps
    const toggle = (k: "bold" | "italic" | "smallCaps", label: string, cls: string) => {
      const b = Object.assign(document.createElement("button"), { className: `sb se-toggle ${cls}` + (r[k] ? " active" : ""), textContent: label, title: k === "smallCaps" ? "Small caps" : label });
      b.onclick = () => set(k, !r[k]);
      return b;
    };
    row("Style", toggle("bold", "B", "se-b"), toggle("italic", "I", "se-i"), toggle("smallCaps", "Sᴍᴀʟʟ ᴄᴀᴘs", "se-sc"));

    // Alignment
    const align = document.createElement("select");
    for (const [v, t] of [["left", "Left"], ["center", "Centred"], ["right", "Right"], ["justify", "Justified"]]) align.append(new Option(t, v));
    align.value = r.align;
    align.onchange = () => set("align", align.value);
    row("Alignment", align);

    const num = (k: keyof Look, value: number, max: number, step: number, unit: string) => {
      const input = Object.assign(document.createElement("input"), { type: "number", min: "0", max: String(max), step: String(step), value: String(value), className: "se-num" });
      input.onchange = () => input.value.trim() !== "" && Number.isFinite(Number(input.value)) && set(k, Math.min(max, Math.max(0, Number(input.value))));
      const wrap = document.createElement("span");
      wrap.className = "se-unit";
      wrap.append(input, unit);
      return wrap;
    };
    if (["title", "heading1", "heading2", "heading3", "heading4", "quote"].includes(current)) {
      row("Space", document.createTextNode("above"), num("above", r.above, 200, 1, "pt"), document.createTextNode("below"), num("below", r.below, 200, 1, "pt"));
    }
    if (current === "body") row("Space between paragraphs", num("below", r.below, 200, 1, "pt"));
    if (current === "references") row("Space between entries", num("below", r.below, 200, 1, "pt"));
    if (current === "body") row("First-line indent", num("indent", r.indent, 5, 0.1, "cm (0 = none)"));
    if (["body", "quote", "footnote", "references"].includes(current)) {
      const lead = document.createElement("select");
      for (const v of [1, 1.15, 1.5, 2, 2.5, 3]) lead.append(new Option(v === 1 ? "Single" : v === 2 ? "Double" : String(v), String(v)));
      if (![...lead.options].some((o) => Number(o.value) === r.leading)) lead.append(new Option(String(r.leading), String(r.leading)));
      lead.value = String([1, 1.15, 1.5, 2, 2.5, 3].find((v) => v === r.leading) ?? r.leading);
      lead.onchange = () => set("leading", Number(lead.value));
      row("Line spacing", lead);
    }
    pane.append(grid);

    const reset = Object.assign(document.createElement("button"), { className: "small", textContent: "Reset to design" });
    reset.title = "Use the design's values for this style again";
    reset.onclick = () => {
      for (const k of Object.keys(look)) delete (look as Record<string, unknown>)[k];
      void refresh();
    };
    pane.append(reset);
  };

  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const note = Object.assign(document.createElement("p"), {
    className: "modal-note",
    textContent: "Changes apply to all text of that kind. Text you format on the Home tab keeps its own settings.",
  });
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  cancel.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: "Apply" });
  ok.onclick = () => {
    close();
    // The body font chosen here is the document's font (also on the ribbon).
    if (draft.styles.body.font) {
      draft.bodyFont = draft.styles.body.font;
      delete draft.styles.body.font;
    }
    void save(draft);
  };
  buttons.append(cancel, ok);
  foot.append(note, buttons);
  box.append(head, main, foot);
  document.body.append(backdrop);
  render();
  ok.focus();
}

const FIELDS: [string, string][] = [
  ["{page}", "Page number"],
  ["{pages}", "Number of pages"],
  ["{title}", "Document title"],
  ["{authors}", "Authors (File → Info)"],
  ["{section}", "Current chapter (Heading 1)"],
  ["{date}", "Today's date"],
];

export function headerFooterDialog() {
  formDialog(
    "Header & footer",
    "Fields: {page} {pages} {title} {section} {date}. The page number from the Layout tab is added where it says.",
    (body, d) => {
      body.className = "hf-dialog";
      d.header = [...(d.header ?? []), "", "", ""].slice(0, 3);
      d.footer = [...(d.footer ?? []), "", "", ""].slice(0, 3);
      // Older documents: their single header text in its place.
      if (d.headerText?.trim()) {
        const i = d.headerAlign === "left" ? 0 : d.headerAlign === "center" ? 1 : 2;
        if (!d.header[i]) d.header[i] = d.headerText.trim();
        d.headerText = "";
      }
      let last: HTMLInputElement | null = null;
      const grid = document.createElement("div");
      grid.className = "hf-grid";
      for (const h of ["", "Left", "Centre", "Right"]) grid.append(Object.assign(document.createElement("span"), { className: "hg-head", textContent: h }));
      for (const [name, list] of [["Header", d.header], ["Footer", d.footer]] as const) {
        grid.append(Object.assign(document.createElement("span"), { className: "hg-level", textContent: name }));
        list.forEach((v, i) => {
          const input = Object.assign(document.createElement("input"), { type: "text", value: v, placeholder: "—" });
          input.addEventListener("input", () => (list[i] = input.value));
          input.addEventListener("focus", () => (last = input));
          grid.append(input);
        });
      }
      // Field buttons put a field at the cursor of the last box used.
      const fields = document.createElement("div");
      fields.className = "hf-fields";
      fields.append(Object.assign(document.createElement("span"), { textContent: "Insert:" }));
      for (const [code, label] of FIELDS) {
        const b = Object.assign(document.createElement("button"), { className: "small", textContent: code, title: label });
        b.onmousedown = (e) => e.preventDefault();
        b.onclick = () => {
          const input = last ?? grid.querySelector("input")!;
          const at = input.selectionStart ?? input.value.length;
          input.setRangeText(code, at, input.selectionEnd ?? at, "end");
          input.dispatchEvent(new Event("input"));
          input.focus();
        };
        fields.append(b);
      }
      const options = document.createElement("div");
      options.className = "lf-list";
      options.append(
        ...fieldRow(
          [
            { kind: "check", key: "plainFirstPage", label: "Nothing on the first page" },
            { kind: "check", key: "mirrorEven", label: "Swap left and right on even pages (printing on both sides)" },
          ],
          d as unknown as Record<string, unknown>,
        ),
      );
      body.append(grid, fields, options);
    },
  );
}

export function contentsDialog() {
  formDialog("Table of contents", "Applies to the table of contents and the lists of figures and tables.", (body, d) => {
    body.className = "lf-list";
    body.append(
      ...fieldRow(
        [
          { kind: "text", key: "title", label: "Title", placeholder: "Contents" },
          { kind: "select", key: "pageNumbers", label: "Page numbers", options: [["right", "At the right margin"], ["inline", "Next to the text"], ["none", "None"]] },
          { kind: "check", key: "dots", label: "Dots leading to the page number" },
          { kind: "number", key: "indent", label: "Indent per level", min: 0, max: 5, step: 0.5, unit: "em" },
          { kind: "check", key: "boldTopLevel", label: "Top level in bold, with space above" },
        ],
        d.contents as unknown as Record<string, unknown>,
      ),
    );
  });
}

export function listsDialog() {
  formDialog(
    "List settings",
    "For every bullet and numbered list. Lines inside an item follow the line spacing of the text (Home → line spacing, or the Body text style).",
    (body, d) => {
      body.className = "lf-list";
      d.lists ??= { itemSpacing: 0, around: 0, indent: 0, gap: 0 };
      body.append(
        ...fieldRow(
          [
            { kind: "number", key: "itemSpacing", label: "Extra space between items", min: 0, max: 30, step: 1, unit: "pt" },
            { kind: "number", key: "around", label: "Extra space before and after a list", min: 0, max: 40, step: 1, unit: "pt" },
            { kind: "number", key: "indent", label: "Indent from the margin", min: 0, max: 6, step: 0.5, unit: "em" },
            { kind: "number", key: "gap", label: "Gap after the bullet or number (0 = normal)", min: 0, max: 4, step: 0.25, unit: "em" },
          ],
          d.lists as unknown as Record<string, unknown>,
        ),
      );
    },
  );
}

export function referencesDialog() {
  formDialog(
    "Reference list",
    "How citations and entries are written comes from the citation style (References tab).",
    (body, d) => {
      body.className = "lf-list";
      body.append(
        ...fieldRow(
          [
            { kind: "text", key: "title", label: "Title", placeholder: "References" },
            { kind: "number", key: "fontSize", label: "Text size (0 = as body)", min: 0, max: 16, step: 0.5, unit: "pt" },
            { kind: "select", key: "spacing", label: "Space between entries", options: [["compact", "Compact"], ["normal", "Normal"], ["spacious", "Spacious"]] },
            { kind: "check", key: "hangingIndent", label: "Hanging indent (second line indented)" },
          ],
          d.references as unknown as Record<string, unknown>,
        ),
      );
    },
  );
}
