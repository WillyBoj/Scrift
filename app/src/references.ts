// Citations, cross-references, tables of contents and the bibliography.
//
// Citations and cross-references are small inline "chips" in the editor.
// The real formatting (numbers, author–year, "Figure 2") is done by Typst
// in the preview; the chips show a close approximation so the text reads
// naturally while writing, and update as things move.

import { Extension, Node, mergeAttributes, type Editor } from "@tiptap/core";
import { Fragment, Slice, type Node as PMNode } from "@tiptap/pm/model";
import { Plugin } from "@tiptap/pm/state";
import { blockLanguage, ownLanguage } from "./language";
import { openQuickTool, quickButton } from "./quick";
import { inMenu, select, textAttribute } from "./ui";
import { placeBelow } from "./below";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    references: {
      insertCitation: (attrs: CitationAttrs) => ReturnType;
      insertCrossRef: (target: string, panel?: string) => ReturnType;
      insertOutline: (type: "tableOfContents" | "listOfFigures" | "listOfTables" | "bibliography") => ReturnType;
    };
  }
}

export type CitationAttrs = { keys: string[]; supplement: string; form: string };
export type BibEntry = { key: string; authors: string; year: number | null; title: string; container: string };

// ---- Shared state set by the app ----

let entries = new Map<string, BibEntry>();
let language = "en";
/** What cross-references point to, by label. */
let numbers = new Map<string, Target>();
/** Heading numbering from the Layout tab, so the editor matches the PDF. */
let headingScheme = { numbering: "1.1", depth: 3, refsNumbered: true, refsTitle: "" };

/** The heading numbering pattern, and whether the reference list's title is a numbered Heading 1 (title "" = by language). */
export function setHeadingNumbering(numbering: string, depth: number, refsNumbered = true, refsTitle = "") {
  const next = { numbering, depth, refsNumbered, refsTitle };
  if (JSON.stringify(next) === JSON.stringify(headingScheme)) return;
  headingScheme = next;
  document.dispatchEvent(new Event("scrift:layout"));
}

function roman(n: number) {
  const table: [number, string][] = [[1000, "M"], [900, "CM"], [500, "D"], [400, "CD"], [100, "C"], [90, "XC"], [50, "L"], [40, "XL"], [10, "X"], [9, "IX"], [5, "V"], [4, "IV"], [1, "I"]];
  let out = "";
  for (const [v, r] of table) while (n >= v) (out += r), (n -= v);
  return out;
}

function letters(n: number) {
  let out = "";
  while (n > 0) {
    out = String.fromCharCode(65 + ((n - 1) % 26)) + out;
    n = Math.floor((n - 1) / 26);
  }
  return out;
}

/**
 * A heading's number as Typst prints it with the document's numbering
 * pattern ("1.1", "1.1.", "I.A.1", "A.1"), or "" when it has none.
 */
function headingNumber(counters: number[], level: number) {
  const { numbering, depth } = headingScheme;
  if (numbering === "none" || level > depth) return "";
  const trailing = numbering.endsWith(".");
  const symbols = numbering.replace(/\.$/, "").split(".");
  const parts = counters.slice(0, level).map((n, i) => {
    const sym = symbols[Math.min(i, symbols.length - 1)];
    const v = n || 1;
    return sym === "I" ? roman(v) : sym === "A" ? letters(v) : String(v);
  });
  return parts.join(".") + (trailing ? "." : "");
}

export function setReferenceEntries(list: BibEntry[]) {
  entries = new Map(list.map((e) => [e.key, e]));
  document.dispatchEvent(new Event("scrift:refs"));
}

export function setReferenceLanguage(lang: string) {
  language = lang;
  document.dispatchEvent(new Event("scrift:refs"));
}

const words = (lang = language) =>
  lang === "da"
    ? { figure: "Figur", table: "Tabel", section: "Afsnit", equation: "Ligning", box: "Boks", appendix: "Bilag", contents: "Indhold", figures: "Figurer", tables: "Tabeller", refs: "Litteratur" }
    : { figure: "Figure", table: "Table", section: "Section", equation: "Equation", box: "Box", appendix: "Appendix", contents: "Contents", figures: "List of Figures", tables: "List of Tables", refs: "References" };

/** Something a cross-reference can point to, in document order. */
export type Target = {
  label: string | null;
  pos: number;
  kind: "heading" | "figure" | "table" | "equation" | "box";
  /** As printed: "2.1", "S1", "(3)", "Appendix A."; "" for a heading without one. */
  number: string;
  text: string;
  /** After a "Supplement starts here" or "Appendices start here" mark (parts.ts). */
  part: "" | "supplement" | "appendix";
  /** A heading's level; 1 for the rest. */
  level: number;
  /** The language it is in. */
  lang: string;
  /** A figure made of panels: their letters (A, B, …), for "Figure 2B". */
  panels?: string[];
};

/** The letter of panel `i` (0 → A), as the PDF writes it. */
export function panelLetter(i: number, lower = false) {
  let n = i;
  let s = "";
  for (;;) {
    s = String.fromCharCode(65 + (n % 26)) + s;
    if (n < 26) break;
    n = Math.floor(n / 26) - 1;
  }
  return lower ? s.toLowerCase() : s;
}

/** The panels of a figure made in the figure panel composer, if any. */
export function panelsOf(attrs: Record<string, unknown>): Panels | null {
  const raw = attrs.panels;
  if (typeof raw !== "string" || !raw.trim()) return null;
  try {
    const p = JSON.parse(raw) as Panels;
    return Array.isArray(p.panels) && p.panels.length ? p : null;
  } catch {
    return null;
  }
}

export type Panel = { src: string; drawing?: string; caption?: string; span?: number };
export type Panels = {
  columns: number;
  gap: "tight" | "normal" | "wide";
  labels: { position: "inside" | "outside" | "none"; bold: boolean; case: "upper" | "lower" };
  panels: Panel[];
};

/**
 * Numbers headings (1, 1.1, …), figures and captioned tables exactly as the
 * PDF does, so chips and dialogs agree with the preview. The same rules are
 * in core/src/numbering.rs.
 */
export function targets(doc: PMNode): Target[] {
  const out: Target[] = [];
  let part: Target["part"] = "";
  let counters = [0, 0, 0, 0, 0, 0];
  let counts = { figure: 0, table: 0, equation: 0, box: 0 };
  const start = (p: Target["part"]) => {
    part = p;
    counters = [0, 0, 0, 0, 0, 0];
    counts = { figure: 0, table: 0, equation: 0, box: 0 };
  };
  /** "", "S" or the appendix's letter, before the number of a figure or table. */
  const prefix = () => (part === "supplement" ? "S" : part === "appendix" ? letters(counters[0] || 1) : "");
  const next = (kind: keyof typeof counts) => `${prefix()}${++counts[kind]}`;
  const nextHeading = (level: number, lang: string) => {
    counters[level - 1]++;
    for (let i = level; i < counters.length; i++) counters[i] = 0;
    if (part === "appendix" && level === 1) {
      counts = { figure: 0, table: 0, equation: 0, box: 0 };
      return `${words(lang).appendix} ${prefix()}.`;
    }
    const plain = headingNumber(counters, level);
    if (!part || !plain) return plain;
    const first = part === "supplement" ? `S${counters[0] || 1}` : prefix();
    return [first, ...counters.slice(1, level).map((n) => String(n || 1))].join(".") + (headingScheme.numbering.endsWith(".") ? "." : "");
  };
  const add = (node: PMNode, pos: number, kind: Target["kind"], number: string, text: string, lang: string, more: Partial<Target> = {}) =>
    out.push({ label: node.attrs.label || null, pos, kind, number, text, part, level: 1, lang, ...more });

  doc.descendants((node, pos, parent) => {
    const name = node.type.name;
    if (name === "partStart") {
      if (parent === doc) start(node.attrs.kind === "appendix" ? "appendix" : "supplement");
      return false;
    }
    if (name === "heading") {
      const level = node.attrs.level as number;
      const lang = ownLanguage(node) ?? language;
      add(node, pos, "heading", nextHeading(level, lang), node.textContent, lang, { level });
      return false;
    }
    // The reference list's title is a Heading 1 in the PDF.
    if (name === "bibliography") {
      const title = headingScheme.refsTitle || words().refs;
      add(node, pos, "heading", headingScheme.refsNumbered && !part ? nextHeading(1, language) : "", title, language, { label: null });
      return false;
    }
    if (name === "mathBlock") {
      if (node.attrs.numbered !== false && node.attrs.valid !== false && node.attrs.math?.trim()) {
        add(node, pos, "equation", `(${next("equation")})`, node.attrs.math, language);
      }
      return false;
    }
    if (name === "figure") {
      const p = panelsOf(node.attrs);
      const text = node.textContent || (p ? `${p.panels.length} panels` : node.attrs.drawing ? "Drawing" : String(node.attrs.src ?? "").replace(/^assets\//, ""));
      const panels = p && p.labels.position !== "none" ? p.panels.map((_, i) => panelLetter(i, p.labels.case === "lower")) : undefined;
      add(node, pos, "figure", next("figure"), text, ownLanguage(node) ?? language, { panels });
      return false;
    }
    if (name === "textBox") {
      const caption = String(node.attrs.caption ?? "").trim();
      if (caption) add(node, pos, "box", next("box"), caption, blockLanguage(node) ?? language);
      return true;
    }
    if (name === "tableFigure") {
      let caption = "";
      node.forEach((c) => {
        if (c.type.name === "tableCaption") caption = c.textContent;
      });
      if (caption.trim()) add(node, pos, "table", next("table"), caption, blockLanguage(node) ?? language);
      return false;
    }
    return true;
  });
  return out;
}

/** "Figure 2", "Table S1", "Section 2.1", "Appendix A" for a target, as text
 * in `lang` refers to it (its own language if left out); a heading without
 * a number is referred to by its text, as in the PDF. */
export function targetName(t: Target, lang = t.lang) {
  const w = words(lang);
  if (t.kind === "heading" && !t.number) return `“${t.text.trim()}”`;
  const word = t.kind !== "heading" ? w[t.kind] : t.part === "appendix" ? w.appendix : w.section;
  // An appendix's number is printed with its word ("Appendix A.").
  return `${word} ${t.number.replace(/\.$/, "").split(" ").pop()}`;
}

let shown = "";

/** Recomputes numbering after an edit and tells the chips to redraw. */
export function updateNumbering(editor: Editor) {
  const next = new Map<string, Target>();
  for (const t of targets(editor.state.doc)) {
    if (t.label && !next.has(t.label)) next.set(t.label, t);
  }
  // Also when the text around a reference changes language.
  let around = "";
  editor.state.doc.descendants((n, _pos, parent) => {
    if (n.type.name === "crossRef") around += ownLanguage(parent) ?? "-";
  });
  const now = [...next].map(([k, t]) => `${k}\u0001${targetName(t)}`).join("\u0002") + around;
  numbers = next;
  if (now === shown) return;
  shown = now;
  document.dispatchEvent(new Event("scrift:numbers"));
}

/** What a cross-reference chip shows: "Figure 2", or "Figure 2B" for a panel. */
function refText(attrs: Record<string, unknown>, around?: PMNode | null) {
  const target = numbers.get(String(attrs.target));
  if (!target) return "??";
  const name = targetName(target, ownLanguage(around) ?? language);
  const panel = typeof attrs.panel === "string" && /^[A-Za-z]{1,3}$/.test(attrs.panel) ? attrs.panel : "";
  return name + panel;
}

/** "Figure 2" etc. for a cross-reference label, as shown in the text. */
export function refName(label: string) {
  const t = numbers.get(label);
  return t ? targetName(t, language) : "??";
}

/** Text of a citation chip, e.g. "Smith et al. 2020; Rothman 2008, p. 12". */
function citationText(attrs: CitationAttrs) {
  const parts = attrs.keys.map((k) => {
    const e = entries.get(k);
    if (!e) return `?${k}`;
    return [e.authors || e.title.slice(0, 30), e.year ?? ""].filter(Boolean).join(" ");
  });
  const s = attrs.supplement?.trim();
  return parts.join("; ") + (s ? `, ${s}` : "");
}

function chipView(className: string, text: () => string, title: () => string, event: string, missing: () => boolean) {
  const dom = document.createElement("span");
  dom.className = className;
  dom.contentEditable = "false";
  const draw = () => {
    dom.textContent = text();
    dom.title = title();
    dom.classList.toggle("missing", missing());
  };
  draw();
  document.addEventListener(event, draw);
  return { dom, draw, destroy: () => document.removeEventListener(event, draw) };
}

/** A citation of one or more references, with optional page or note. */
export const Citation = Node.create({
  name: "citation",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return {
      // Read back as a list and as text when a citation is copied or moved.
      keys: {
        default: [],
        parseHTML: (el) => (el.getAttribute("data-citation") ?? "").split(",").filter(Boolean),
        renderHTML: () => ({}),
      },
      supplement: textAttribute("supplement"),
      form: { default: "normal" },
    };
  },
  parseHTML: () => [{ tag: "span[data-citation]" }],
  renderHTML: ({ node, HTMLAttributes }) => [
    "span",
    mergeAttributes(HTMLAttributes, { "data-citation": (node.attrs.keys as string[]).join(","), class: "citation" }),
    citationText(node.attrs as CitationAttrs),
  ],
  renderText: ({ node }) => `(${citationText(node.attrs as CitationAttrs)})`,
  addNodeView() {
    return ({ node }) => {
      let current = node;
      const view = chipView(
        "citation",
        () => citationText(current.attrs as CitationAttrs),
        () =>
          (current.attrs.keys as string[])
            .map((k) => {
              const e = entries.get(k);
              return e ? `${e.authors} (${e.year ?? "n.d."}). ${e.title}` : `${k}: not in the reference library`;
            })
            .join("\n") + "\nDouble-click (or select and press Enter) to edit",
        "scrift:refs",
        () => (current.attrs.keys as string[]).some((k) => !entries.has(k)),
      );
      return {
        dom: view.dom,
        update: (updated) => {
          if (updated.type.name !== "citation") return false;
          current = updated;
          view.draw();
          return true;
        },
        destroy: view.destroy,
      };
    };
  },
  addCommands() {
    return {
      insertCitation:
        (attrs) =>
        ({ chain }) =>
          chain().insertContent({ type: this.name, attrs }).run(),
    };
  },
});

/** A reference to a heading, figure or table: "Figure 2", kept up to date. */
export const CrossRef = Node.create({
  name: "crossRef",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    // `panel`: a panel of a figure made of panels, as its letter ("B").
    return { target: { default: "" }, panel: { default: "" } };
  },
  parseHTML: () => [{ tag: "span[data-crossref]" }],
  renderHTML: ({ node, HTMLAttributes }) => [
    "span",
    mergeAttributes(HTMLAttributes, { "data-crossref": node.attrs.target, class: "crossref" }),
    refText(node.attrs),
  ],
  renderText: ({ node, parent }) => refText(node.attrs, parent),
  addNodeView() {
    return ({ node, getPos, editor }) => {
      let current = node;
      const around = () => {
        const pos = getPos();
        return pos === undefined || pos > editor.state.doc.content.size ? null : editor.state.doc.resolve(pos).parent;
      };
      const view = chipView(
        "crossref",
        () => refText(current.attrs, around()),
        () =>
          numbers.has(current.attrs.target)
            ? "Cross-reference: updates when things move"
            : "What this referred to has been deleted",
        "scrift:numbers",
        () => !numbers.has(current.attrs.target),
      );
      const redraw = () => view.draw();
      document.addEventListener("scrift:refs", redraw);
      return {
        dom: view.dom,
        update: (updated) => {
          if (updated.type.name !== "crossRef") return false;
          current = updated;
          view.draw();
          return true;
        },
        destroy: () => {
          view.destroy();
          document.removeEventListener("scrift:refs", redraw);
        },
      };
    };
  },
  addCommands() {
    return {
      insertCrossRef:
        (target, panel = "") =>
        ({ chain }) =>
          chain().insertContent({ type: this.name, attrs: { target, panel } }).run(),
    };
  },
});

/** Every label in use, by the kinds of node that cross-references point to. */
export function labelsIn(node: PMNode | Fragment) {
  const labels = new Set<string>();
  node.descendants((n) => {
    if (typeof n.attrs.label === "string" && n.attrs.label) labels.add(n.attrs.label);
  });
  return labels;
}

/** `label`, or the label with a number after it if it is taken. */
export function freeLabel(label: string, taken: Set<string>) {
  let free = label;
  for (let i = 2; taken.has(free); i++) free = `${label}-${i}`;
  return free;
}

/**
 * A pasted copy of something that is still in the document gets a label of
 * its own, so that it can be referred to: with the same one, a reference to
 * the copy would say the number of the first. References pasted along with
 * it follow. Text that was cut keeps its labels.
 */
function relabelCopies(slice: Slice, doc: PMNode): Slice {
  const taken = labelsIn(doc);
  const renamed = new Map<string, string>();
  for (const label of labelsIn(slice.content)) {
    if (!taken.has(label)) continue;
    const free = freeLabel(label, taken);
    taken.add(free);
    renamed.set(label, free);
  }
  if (!renamed.size) return slice;
  const copy = (node: PMNode): PMNode => {
    if (node.isText) return node;
    const key = node.type.name === "crossRef" ? "target" : "label";
    const label = renamed.get(node.attrs[key]);
    const attrs = label ? { ...node.attrs, [key]: label } : node.attrs;
    return node.type.create(attrs, inside(node.content), node.marks);
  };
  const inside = (content: Fragment) => {
    const out: PMNode[] = [];
    content.forEach((n) => out.push(copy(n)));
    return Fragment.from(out);
  };
  return new Slice(inside(slice.content), slice.openStart, slice.openEnd);
}

/**
 * Labels on headings, so they can be cross-referenced. Not copied when a
 * heading is split, so two headings never share one.
 */
export const HeadingLabels = Extension.create({
  name: "headingLabels",
  addProseMirrorPlugins() {
    return [
      new Plugin({
        props: {
          // What is dragged to another place is not a copy.
          transformPasted: (slice, view) => (view.dragging ? slice : relabelCopies(slice, view.state.doc)),
        },
      }),
    ];
  },
  addGlobalAttributes() {
    return [
      {
        types: ["heading"],
        attributes: {
          label: {
            default: null,
            keepOnSplit: false,
            parseHTML: (el) => el.getAttribute("data-label"),
            renderHTML: (attrs) => (attrs.label ? { "data-label": attrs.label } : {}),
          },
          // Left out of the word count, with everything under it.
          noCount: {
            default: false,
            keepOnSplit: false,
            parseHTML: (el) => el.hasAttribute("data-nocount"),
            renderHTML: (attrs) => (attrs.noCount ? { "data-nocount": "" } : {}),
          },
          // The number of text columns of a Heading 1's section (columns.ts).
          columns: {
            default: null,
            keepOnSplit: false,
            parseHTML: (el) => Number(el.getAttribute("data-columns")) || null,
            renderHTML: (attrs) => (attrs.columns ? { "data-columns": attrs.columns } : {}),
          },
        },
      },
    ];
  },
});

/** Table of contents, list of figures/tables, and bibliography blocks. */
function outlineNode(name: string, title: () => string, body: (editor: Editor, dom: HTMLElement) => void, attrs = {}) {
  return Node.create({
    name,
    group: "block",
    atom: true,
    selectable: true,
    draggable: true,
    addAttributes: () => attrs,
    parseHTML: () => [{ tag: `div[data-${name}]` }],
    renderHTML: () => ["div", { [`data-${name}`]: "", class: "outline-block" }],
    addNodeView() {
      return ({ editor, node, getPos }) => {
        const dom = document.createElement("div");
        dom.className = "outline-block";
        dom.contentEditable = "false";
        const head = document.createElement("div");
        head.className = "outline-head";
        const list = document.createElement("div");
        list.className = "outline-list";
        dom.append(head, list);
        let current = node;
        // Made once and left in place, so a redraw doesn't close it.
        let depth: HTMLSelectElement | null = null;
        if (name === "tableOfContents") {
          const sel = select([1, 2, 3, 4].map((d) => [String(d), `${d} level${d > 1 ? "s" : ""}`]), String(current.attrs.depth));
          sel.title = "How many heading levels to list";
          sel.addEventListener("mousedown", (e) => e.stopPropagation());
          sel.addEventListener("change", () => {
            const pos = typeof getPos === "function" ? getPos() : undefined;
            if (pos !== undefined) editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, { depth: Number(sel.value) }));
          });
          depth = sel;
          head.append(sel);
        }
        const draw = () => {
          for (const el of [...head.childNodes]) if (el !== depth) el.remove();
          head.prepend(title());
          if (depth && depth.value !== String(current.attrs.depth)) depth.value = String(current.attrs.depth);
          if (name === "bibliography") {
            head.append(quickButton("Manage references", "Open the reference library: see, add and edit the references", () => openQuickTool({ tool: "manageRefs" })));
          }
          body(editor, list);
          if (name === "tableOfContents") {
            list.querySelectorAll<HTMLElement>("[data-level]").forEach((el) => {
              el.hidden = Number(el.dataset.level) > current.attrs.depth;
            });
          }
        };
        draw();
        // Lists of contents are redrawn when typing pauses.
        let timer = 0;
        const onUpdate = () => {
          window.clearTimeout(timer);
          timer = window.setTimeout(draw, 300);
        };
        editor.on("update", onUpdate);
        document.addEventListener("scrift:refs", onUpdate);
        return {
          dom,
          update: (updated) => {
            if (updated.type.name !== name) return false;
            current = updated;
            draw();
            return true;
          },
          stopEvent: (e) => inMenu(e.target) || e.target instanceof HTMLButtonElement,
          ignoreMutation: () => true,
          destroy: () => {
            editor.off("update", onUpdate);
            document.removeEventListener("scrift:refs", onUpdate);
          },
        };
      };
    },
  });
}

function listTargets(kind: Target["kind"]) {
  return (editor: Editor, list: HTMLElement) => {
    const items = targets(editor.state.doc).filter((t) => t.kind === kind);
    if (!items.length) {
      list.textContent = kind === "heading" ? "Add headings and they appear here." : `No ${kind}s yet.`;
      return;
    }
    list.replaceChildren(
      ...items.map((t) => {
        const row = document.createElement("div");
        row.className = "outline-row";
        row.dataset.level = String(t.level);
        row.style.paddingLeft = `${(Number(row.dataset.level) - 1) * 1.2}em`;
        row.textContent = kind === "heading" ? `${t.number ? `${t.number}  ` : ""}${t.text}` : `${targetName(t)}  ${t.text}`;
        return row;
      }),
    );
  };
}

export const TableOfContents = outlineNode("tableOfContents", () => `${words().contents} (updates automatically)`, listTargets("heading"), {
  depth: { default: 3 },
});
export const ListOfFigures = outlineNode("listOfFigures", () => words().figures, listTargets("figure"));
export const ListOfTables = outlineNode("listOfTables", () => words().tables, listTargets("table"));
export const BibliographyBlock = outlineNode(
  "bibliography",
  () => words().refs,
  (editor, list) => {
    const cited = new Set<string>();
    editor.state.doc.descendants((n) => {
      if (n.type.name === "citation") (n.attrs.keys as string[]).forEach((k) => cited.add(k));
    });
    list.textContent = cited.size
      ? `${cited.size} cited source${cited.size > 1 ? "s" : ""}, formatted in the preview in the chosen style.`
      : "Cited sources will be listed here.";
  },
);

export const OutlineCommands = Extension.create({
  name: "outlineCommands",
  addCommands() {
    return {
      insertOutline:
        (type) =>
        ({ chain }) =>
          chain().command(placeBelow).insertContent([{ type }, { type: "paragraph" }]).run(),
    };
  },
});

export const referenceExtensions = [
  Citation,
  CrossRef,
  HeadingLabels,
  TableOfContents,
  ListOfFigures,
  ListOfTables,
  BibliographyBlock,
  OutlineCommands,
];

/**
 * Makes sure a target has a label (headings get one the first time they
 * are referred to) and returns it.
 */
export function ensureLabel(editor: Editor, t: Target): string {
  if (t.label) return t.label;
  const slug = t.text.toLowerCase().normalize("NFKD").replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 30) || "x";
  const prefix = t.kind === "heading" ? "sec" : t.kind === "figure" ? "fig" : t.kind === "box" ? "box" : "tab";
  const label = `${prefix}:${slug}-${Date.now().toString(36).slice(-4)}`;
  const node = editor.state.doc.nodeAt(t.pos);
  if (node) editor.view.dispatch(editor.state.tr.setNodeMarkup(t.pos, undefined, { ...node.attrs, label }));
  return label;
}
