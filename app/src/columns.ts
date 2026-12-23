// Layout → Columns → "Choose for each section…": the number of text columns
// of each section. A Heading 1 can say how many columns its section has, and
// a supplement or appendix mark how many everything after it has. A section
// that says nothing follows its supplement or appendices, or else the
// document. core/src/columns.rs does the same for the PDF and the Word copy;
// keep the two in step.

import type { Editor } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { getLayout } from "./layout";
import { targets } from "./references";
import { button, dialog, field, select } from "./ui";

/** A heading's or mark's own number of columns; null: as what is around it. */
export function ownColumns(node: PMNode): number | null {
  const n = Number(node.attrs.columns);
  return n === 1 || n === 2 || n === 3 ? n : null;
}

export const columnsText = (n: number) => `${n} column${n > 1 ? "s" : ""}`;

/** The choices for a section; `around` is what it follows when nothing is chosen. */
export function columnsSelect(own: number | null, around: string) {
  return select([["", around], ...[1, 2, 3].map((n) => [String(n), columnsText(n)] as [string, string])], own ? String(own) : "");
}

/** "Same as the document (2 columns)" */
export const sameAsDocument = () => `Same as the document (${columnsText(getLayout()?.columns ?? 1)})`;

/** The number of columns of the text at `pos`. */
export function columnsAt(editor: Editor, pos: number): number {
  const { doc } = editor.state;
  const last = doc.resolve(Math.min(pos, doc.content.size)).index(0);
  const whole = getLayout()?.columns ?? 1;
  let part = whole;
  let now = whole;
  for (let i = 0; i <= last && i < doc.childCount; i++) {
    const b = doc.child(i);
    if (b.type.name === "partStart") now = part = ownColumns(b) ?? whole;
    else if (b.type.name === "heading" && b.attrs.level === 1) now = ownColumns(b) ?? part;
    else if (b.type.name === "bibliography") now = part;
  }
  return now;
}

/** Each section with its number of columns. */
export function sectionColumnsDialog(editor: Editor) {
  const layout = getLayout();
  if (!layout) return;
  type Row = { pos: number; own: number | null; control: HTMLSelectElement };
  const rows: Row[] = [];
  // A co-author may write while the dialog is open.
  const follow = ({ transaction }: { transaction: { mapping: { map: (pos: number) => number } } }) => {
    for (const r of rows) r.pos = transaction.mapping.map(r.pos);
  };
  const d = dialog("Columns in each section", {
    className: "columns-dialog",
    note: "A section with another number of columns than the one before it starts on a new page.",
    onClose: () => {
      editor.off("transaction", follow);
      editor.commands.focus();
    },
  });
  editor.on("transaction", follow);

  const numbers = new Map(targets(editor.state.doc).filter((t) => t.kind === "heading").map((t) => [t.pos, t.number]));
  let mark: { control: HTMLSelectElement; name: string } | null = null;
  const updates: (() => void)[] = [];
  editor.state.doc.forEach((node, pos) => {
    const own = ownColumns(node);
    if (node.type.name === "partStart") {
      const appendix = node.attrs.kind === "appendix";
      const control = columnsSelect(own, sameAsDocument());
      mark = { control, name: appendix ? "the appendices" : "the supplement" };
      rows.push({ pos, own, control });
      const row = field(appendix ? "All appendices" : "Whole supplement", control);
      row.classList.add("columns-part");
      d.body.append(row);
    } else if (node.type.name === "heading" && node.attrs.level === 1) {
      const control = columnsSelect(own, sameAsDocument());
      rows.push({ pos, own, control });
      const text = node.textContent.trim() || "(empty heading)";
      const name = [numbers.get(pos), text].filter(Boolean).join("  ");
      const row = field(name, control, name);
      if (mark) {
        const { control: above, name: what } = mark;
        row.classList.add("columns-in-part");
        // Follows the choice made for the whole supplement or appendices.
        updates.push(() => {
          const n = Number(above.value) || layout.columns;
          control.options[0].textContent = `Same as ${what} (${columnsText(n)})`;
        });
        above.addEventListener("change", updates[updates.length - 1]);
      }
      d.body.append(row);
    }
  });
  updates.forEach((u) => u());

  if (!rows.length) {
    d.body.append(
      Object.assign(document.createElement("p"), {
        className: "modal-note",
        textContent: "There are no sections yet. Give each section a Heading 1, or mark where the appendices start with Insert → Supplement, and they are listed here.",
      }),
    );
    d.note.textContent = "";
    d.buttons.append(button("Close", d.close, true));
    return;
  }

  const save = () => {
    const { tr, doc } = editor.state;
    for (const { pos, own, control } of rows) {
      const next = control.value ? Number(control.value) : null;
      const name = doc.nodeAt(pos)?.type.name;
      if (next !== own && (name === "heading" || name === "partStart")) tr.setNodeAttribute(pos, "columns", next);
    }
    d.close();
    if (tr.docChanged) editor.view.dispatch(tr);
  };
  d.buttons.append(button("Cancel", d.close), button("Save", save, true));
  rows[0].control.focus();
}
