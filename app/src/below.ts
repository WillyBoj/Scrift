// Where a new figure, table, page break or other block goes when the cursor
// can't have one: in a caption or in code, or with a whole block selected.
// Inserted there it would take the place of the figure (just after one is
// inserted, the cursor is in its caption), so the cursor moves below first.

import type { Transaction } from "@tiptap/pm/state";
import { NodeSelection, TextSelection } from "@tiptap/pm/state";

const OWN_TEXT = ["figure", "tableCaption", "rCode", "typstBlock", "latexCode"];
const WHOLE = ["tableFigure", "rBlock"];

/** For a chain of commands, before `insertContent` with a block. */
export function placeBelow({ tr }: { tr: Transaction }) {
  const { selection } = tr;
  let after = -1;
  if (selection instanceof NodeSelection) {
    if (selection.node.isBlock) after = selection.to;
  } else if (OWN_TEXT.includes(selection.$from.parent.type.name)) {
    const { $from } = selection;
    const depth = WHOLE.includes($from.node($from.depth - 1).type.name) ? $from.depth - 1 : $from.depth;
    after = $from.after(depth);
  }
  if (after < 0) return true;
  const next = tr.doc.nodeAt(after);
  if (next?.type.name !== "paragraph" || next.content.size) tr.insert(after, tr.doc.type.schema.nodes.paragraph.create());
  tr.setSelection(TextSelection.create(tr.doc, after + 1));
  return true;
}
