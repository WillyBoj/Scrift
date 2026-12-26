// "Supplement starts here" and "Appendices start here" (Insert → Pages):
// a mark between two blocks. After it, figures, tables, equations and
// headings are numbered on their own: S1, S2 … in a supplement; Appendix A,
// B … with Figure A1, Table B2 in the appendices. The numbers are made in
// references.ts for the editor, core/src/numbering.rs for the Word copy and
// core/src/convert.rs for the PDF.

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { NodeSelection } from "@tiptap/pm/state";
import { columnsSelect, columnsText, ownColumns, sameAsDocument } from "./columns";
import { quickButton } from "./quick";
import { button, check, dialog, field, select, textAttribute, textInput } from "./ui";

export type PartKind = "supplement" | "appendix";

/** The document: ordinary blocks, and marks where a new part starts (only here, never inside a box or list). */
export const ScriftDocument = Node.create({
  name: "doc",
  topNode: true,
  content: "(block | part)+",
});

const TEXTS: Record<PartKind, [string, string]> = {
  supplement: ["Supplement starts here", "From here: Figure S1, Table S1, Section S1 …"],
  appendix: ["Appendices start here", "Each Heading 1 from here: Appendix A, B …, with Table A1 …"],
};

export const PartStart = Node.create({
  name: "partStart",
  group: "part",
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return {
      kind: { default: "supplement" },
      // A heading without a number at the start; empty: none.
      title: textAttribute("data-title"),
      newPage: { default: true },
      // The number of text columns from here on; null: as the document.
      columns: { default: null },
    };
  },
  parseHTML: () => [
    {
      tag: "div[data-part-start]",
      getAttrs: (el) => {
        const d = (el as HTMLElement).dataset;
        return { kind: d.partStart === "appendix" ? "appendix" : "supplement", title: d.title ?? "", newPage: d.newPage !== "0", columns: Number(d.columns) || null };
      },
    },
  ],
  renderHTML: ({ node, HTMLAttributes }) => [
    "div",
    mergeAttributes(HTMLAttributes, {
      "data-part-start": node.attrs.kind,
      "data-title": node.attrs.title,
      "data-new-page": node.attrs.newPage ? "1" : "0",
      ...(node.attrs.columns ? { "data-columns": node.attrs.columns } : {}),
      class: "part-start",
    }),
  ],
  addNodeView() {
    return ({ node, getPos, editor }) => {
      const dom = document.createElement("div");
      dom.className = "part-start";
      const line = document.createElement("div");
      line.className = "part-line";
      const name = document.createElement("strong");
      const note = document.createElement("span");
      const edit = () => {
        const pos = getPos();
        if (pos !== undefined) partDialog(editor, { pos });
      };
      line.append(name, note, quickButton("Change", "Supplement or appendices, its title, its columns, and whether it starts on a new page", edit));
      const title = document.createElement("div");
      title.className = "part-title";
      dom.append(line, title);
      dom.addEventListener("dblclick", edit);
      const show = (n: typeof node) => {
        const [text, what] = TEXTS[n.attrs.kind as PartKind] ?? TEXTS.supplement;
        name.textContent = text;
        const columns = ownColumns(n);
        note.textContent = columns ? `${columnsText(columns)}. ${what}` : what;
        title.textContent = n.attrs.title;
        title.hidden = !n.attrs.title;
      };
      show(node);
      return {
        dom,
        update: (n) => {
          if (n.type.name !== "partStart") return false;
          show(n);
          return true;
        },
        stopEvent: (e) => e.target instanceof HTMLButtonElement,
        ignoreMutation: () => true,
      };
    };
  },
});

function defaultTitle(kind: PartKind, lang: string) {
  if (kind === "appendix") return "";
  return lang === "da" ? "Supplerende materiale" : "Supplementary material";
}

/** Adds a mark before the block with the cursor, or changes the one at `pos`. */
export function partDialog(editor: Editor, opts: { pos?: number; kind?: PartKind; lang?: string } = {}) {
  const old = opts.pos !== undefined ? editor.state.doc.nodeAt(opts.pos) : null;
  if (opts.pos !== undefined && old?.type.name !== "partStart") return;
  const lang = opts.lang ?? (editor.view.dom.lang || "en");
  const start = (old?.attrs.kind as PartKind | undefined) ?? opts.kind ?? "supplement";
  const d = dialog(old ? "Supplement or appendices" : "Start a supplement or appendices", {
    className: "part-dialog",
    onClose: () => editor.commands.focus(),
  });
  const kind = select(
    [
      ["supplement", "Supplement (S1, S2 …)"],
      ["appendix", "Appendices (A, B …)"],
    ],
    start,
  );
  const title = textInput(old ? old.attrs.title : defaultTitle(start, lang), "No title");
  const columns = columnsSelect(old ? ownColumns(old) : null, sameAsDocument());
  const page = check("Start on a new page", old ? old.attrs.newPage !== false : true);
  let touched = !!old && old.attrs.title !== defaultTitle(start, lang);
  const explain = () => {
    d.note.textContent =
      kind.value === "appendix"
        ? "Everything after the mark is an appendix: each Heading 1 becomes Appendix A, Appendix B and so on, with Figure A1, Table B1. Cross-references follow."
        : "Figures, tables, equations and headings after the mark are numbered S1, S2 and so on. Cross-references follow.";
  };
  title.addEventListener("input", () => (touched = true));
  kind.addEventListener("change", () => {
    if (!touched) title.value = defaultTitle(kind.value as PartKind, lang);
    explain();
  });
  explain();
  d.body.append(field("What starts here", kind), field("Title", title, "A heading without a number, such as “Supplementary material”. Leave it empty for none."), field("Columns", columns, "Text columns from here on. Another number than before starts on a new page."), page.label);

  const save = () => {
    const attrs = { kind: kind.value, title: title.value.trim(), newPage: page.input.checked, columns: columns.value ? Number(columns.value) : null };
    d.close();
    if (old) {
      const pos = opts.pos!;
      if (editor.state.doc.nodeAt(pos)?.type.name === "partStart") editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, attrs));
      return;
    }
    insertPart(editor, attrs);
  };
  if (old) {
    d.buttons.append(
      button("Remove", () => {
        d.close();
        const pos = opts.pos!;
        if (editor.state.doc.nodeAt(pos)?.type.name === "partStart") editor.view.dispatch(editor.state.tr.delete(pos, pos + 1));
      }),
    );
  }
  d.buttons.append(button("Cancel", d.close), button(old ? "Save" : "Insert", save, true));
  d.box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) {
      e.preventDefault();
      save();
    }
  });
  kind.focus();
}

/**
 * The mark goes before the cursor's block when the cursor is at the start of
 * it (as when standing at the heading of the supplement), in place of an
 * empty paragraph, and otherwise after the block.
 */
function insertPart(editor: Editor, attrs: { kind: string; title: string; newPage: boolean; columns: number | null }) {
  const { state } = editor;
  const { $from } = state.selection;
  const part = state.schema.nodes.partStart.create(attrs);
  const tr = state.tr;
  if ($from.depth === 0) {
    tr.insert($from.pos, part);
  } else {
    const block = $from.node(1);
    const before = $from.before(1);
    const atStart = $from.pos === $from.start($from.depth) && $from.depth === 1;
    // An empty paragraph after the mark stays: that is where the writing goes on.
    tr.insert(atStart ? before : before + block.nodeSize, part);
    const at = atStart ? before : before + block.nodeSize;
    if (at + 1 >= tr.doc.content.size) tr.insert(at + 1, state.schema.nodes.paragraph.create());
  }
  editor.view.dispatch(tr.scrollIntoView());
  editor.commands.focus();
}

/** The mark at a clicked element, if any. */
export function partAt(editor: Editor, el: HTMLElement): number | null {
  const dom = el.closest(".part-start");
  if (!dom) return null;
  const pos = editor.view.posAtDOM(dom, 0);
  return [pos, pos - 1].find((p) => editor.state.doc.nodeAt(p)?.type.name === "partStart") ?? null;
}

export function selectPart(editor: Editor, pos: number) {
  editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, pos)));
}
