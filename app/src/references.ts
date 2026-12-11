// Citations, cross-references, tables of contents and the bibliography.
//
// Citations and cross-references are small inline "chips" in the editor.
// The real formatting (numbers, author–year, "Figure 2") is done by Typst
// in the preview; the chips show a close approximation so the text reads
// naturally while writing, and update as things move.

import { Extension, Node, mergeAttributes, type Editor } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { openQuickTool, quickButton } from "./quick";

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
let numbers = new Map<string, string>();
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

const words = () =>
  language === "da"
    ? { figure: "Figur", table: "Tabel", section: "Afsnit", contents: "Indhold", figures: "Figurer", tables: "Tabeller", refs: "Litteratur" }
    : { figure: "Figure", table: "Table", section: "Section", contents: "Contents", figures: "List of Figures", tables: "List of Tables", refs: "References" };

/** Something a cross-reference can point to, in document order. */
export type Target = {
  label: string | null;
  pos: number;
  kind: "heading" | "figure" | "table" | "equation" | "box";
  number: string;
  text: string;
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
 * PDF template does, so chips and dialogs agree with the preview.
 */
export function targets(doc: PMNode): Target[] {
  const out: Target[] = [];
  const counters = [0, 0, 0, 0, 0, 0];
  let fig = 0;
  let tab = 0;
  let eq = 0;
  let box = 0;
  doc.descendants((node, pos) => {
    const name = node.type.name;
    if (name === "heading") {
      const level = node.attrs.level as number;
      counters[level - 1]++;
      for (let i = level; i < counters.length; i++) counters[i] = 0;
      const number = headingNumber(counters, level);
      out.push({ label: node.attrs.label, pos, kind: "heading", number, text: node.textContent });
      return false;
    }
    // The reference list's title is a Heading 1 in the PDF.
    if (name === "bibliography") {
      const title = headingScheme.refsTitle || (language === "da" ? "Litteratur" : "References");
      let number = "";
      if (headingScheme.refsNumbered) {
        counters[0]++;
        for (let i = 1; i < counters.length; i++) counters[i] = 0;
        number = headingNumber(counters, 1);
      }
      out.push({ label: null, pos, kind: "heading", number, text: title });
      return false;
    }
    if (name === "mathBlock") {
      if (node.attrs.numbered !== false && node.attrs.valid !== false && node.attrs.math?.trim()) {
        eq++;
        out.push({ label: node.attrs.label || null, pos, kind: "equation", number: `(${eq})`, text: node.attrs.math });
      }
      return false;
    }
    if (name === "figure") {
      fig++;
      const p = panelsOf(node.attrs);
      out.push({
        label: node.attrs.label || null,
        pos,
        kind: "figure",
        number: String(fig),
        text: node.textContent || (p ? `${p.panels.length} panels` : node.attrs.drawing ? "Drawing" : node.attrs.src),
        panels: p && p.labels.position !== "none" ? p.panels.map((_, i) => panelLetter(i, p.labels.case === "lower")) : undefined,
      });
      return false;
    }
    if (name === "textBox") {
      const caption = String(node.attrs.caption ?? "").trim();
      if (caption) {
        box++;
        out.push({ label: node.attrs.label || null, pos, kind: "box", number: String(box), text: caption });
      }
      return true;
    }
    if (name === "tableFigure") {
      let caption = "";
      node.forEach((c) => {
        if (c.type.name === "tableCaption") caption = c.textContent;
      });
      if (caption.trim()) {
        tab++;
        out.push({ label: node.attrs.label || null, pos, kind: "table", number: String(tab), text: caption });
      }
      return false;
    }
    return true;
  });
  return out;
}

/** "Figure 2", "Table 1", "Section 2.1" for a target; a heading without a
 * number is referred to by its text, as in the PDF. */
export function targetName(t: Pick<Target, "kind" | "number"> & { text?: string }) {
  const w = words();
  if (t.kind === "heading" && !t.number) return `“${(t.text ?? "").trim()}”`;
  const word = { figure: w.figure, table: w.table, equation: language === "da" ? "Ligning" : "Equation", heading: w.section, box: language === "da" ? "Boks" : "Box" }[t.kind];
  return `${word} ${t.number}`;
}

/** Recomputes numbering after an edit and tells the chips to redraw. */
export function updateNumbering(editor: Editor) {
  const next = new Map<string, string>();
  for (const t of targets(editor.state.doc)) {
    if (t.label && !next.has(t.label)) next.set(t.label, targetName(t));
  }
  const changed = next.size !== numbers.size || [...next].some(([k, v]) => numbers.get(k) !== v);
  numbers = next;
  if (changed) document.dispatchEvent(new Event("scrift:numbers"));
}

/** What a cross-reference chip shows: "Figure 2", or "Figure 2B" for a panel. */
function refText(attrs: Record<string, unknown>) {
  const name = numbers.get(String(attrs.target));
  if (!name) return "??";
  const panel = typeof attrs.panel === "string" && /^[A-Za-z]{1,3}$/.test(attrs.panel) ? attrs.panel : "";
  return name + panel;
}

/** "Figure 2" etc. for a cross-reference label, as shown in the text. */
export function refName(label: string) {
  return numbers.get(label) ?? "??";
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
      keys: { default: [] },
      supplement: { default: "" },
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
  renderText: ({ node }) => refText(node.attrs),
  addNodeView() {
    return ({ node }) => {
      let current = node;
      const view = chipView(
        "crossref",
        () => refText(current.attrs),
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

/**
 * Labels on headings, so they can be cross-referenced. Not copied when a
 * heading is split, so two headings never share one.
 */
export const HeadingLabels = Extension.create({
  name: "headingLabels",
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
        const draw = () => {
          head.replaceChildren(title());
          if (name === "tableOfContents") {
            const sel = document.createElement("select");
            sel.title = "How many heading levels to list";
            for (const d of [1, 2, 3, 4]) sel.append(new Option(`${d} level${d > 1 ? "s" : ""}`, String(d), false, d === current.attrs.depth));
            sel.addEventListener("mousedown", (e) => e.stopPropagation());
            sel.addEventListener("change", () => {
              const pos = typeof getPos === "function" ? getPos() : undefined;
              if (pos !== undefined) editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, { depth: Number(sel.value) }));
            });
            head.append(sel);
          }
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
          stopEvent: (e) => e.target instanceof HTMLSelectElement || e.target instanceof HTMLButtonElement,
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
        row.dataset.level = String(kind === "heading" ? t.number.split(".").length : 1);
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
          chain().insertContent([{ type }, { type: "paragraph" }]).run(),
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
