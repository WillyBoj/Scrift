// Table → Split: any cell into columns and rows, as in Word. A merged cell
// gets its own columns and rows back first; when that isn't enough, the
// table gets new columns or rows under the cell, and its neighbours span
// them, so nothing else in the table changes.

import type { Editor } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { TextSelection, type EditorState, type Transaction } from "@tiptap/pm/state";
import { selectedRect } from "@tiptap/pm/tables";
import { button, dialog, field, numberInput } from "./ui";

/** The most columns or rows one cell is split into. */
const MAX = 12;

/** A cell on the table's grid. New cells have no position yet. */
interface GridCell {
  row: number;
  col: number;
  rows: number;
  cols: number;
  /** Editor width of each column it covers, in pixels (0: not set). */
  widths: number[];
  pos: number | null;
  node: PMNode;
}

interface GridRow {
  /** Position and node of a row that is there already. */
  pos: number | null;
  node: PMNode;
  attrs: Record<string, unknown>;
}

/** `total` shared between `n` parts, as evenly as whole numbers allow. */
const shares = (total: number, n: number) => Array.from({ length: n }, (_, i) => Math.floor(((i + 1) * total) / n) - Math.floor((i * total) / n));

/** The last of `list` divided into `extra + 1` equal parts. */
const divideLast = (list: number[], extra: number) => {
  const part = Math.round((list[list.length - 1] || 0) / (extra + 1));
  return [...list.slice(0, -1), ...Array<number>(extra + 1).fill(part)];
};

/** The cell with the cursor, or the selected cells: how many, and how large a single one is. */
export function cellsToSplit(state: EditorState): { count: number; rows: number; cols: number } | null {
  try {
    const rect = selectedRect(state);
    const cells = rect.map.cellsInRect(rect);
    const first = rect.table.nodeAt(cells[0]);
    if (!first) return null;
    return { count: cells.length, rows: Number(first.attrs.rowspan) || 1, cols: Number(first.attrs.colspan) || 1 };
  } catch {
    return null;
  }
}

/** Splits the cell with the cursor, or each selected cell, into `cols` × `rows`. */
export function splitCells(state: EditorState, tr: Transaction, cols: number, rows: number): boolean {
  let rect;
  try {
    rect = selectedRect(state);
  } catch {
    return false;
  }
  const { map, table, tableStart } = rect;
  const grid: GridCell[] = [];
  for (const rel of new Set(map.map)) {
    const node = table.nodeAt(rel)!;
    const r = map.findCell(rel);
    const cw = node.attrs.colwidth as number[] | null;
    const span = r.right - r.left;
    grid.push({
      row: r.top,
      col: r.left,
      rows: r.bottom - r.top,
      cols: span,
      widths: Array.from({ length: span }, (_, i) => cw?.[i] || 0),
      pos: tableStart + rel,
      node,
    });
  }
  const gridRows: GridRow[] = [];
  table.forEach((node, offset) => gridRows.push({ pos: tableStart + offset, node, attrs: node.attrs }));

  // Widths from Table → Design… follow the columns they were set for.
  const $table = state.doc.resolve(tableStart);
  const figure = $table.depth > 1 && $table.node(-1).type.name === "tableFigure" ? $table.node(-1) : null;
  const [specText, signature] = String(figure?.attrs.colWidths ?? "").split("|");
  const specs = specText.split(",");
  let pixels = (signature ?? "").split(",").map(Number);
  const hasSpecs = !!signature && specs.length === map.width && pixels.length === map.width;

  const chosen = new Set(map.cellsInRect(rect).map((rel) => tableStart + rel));
  const targets = grid.filter((c) => chosen.has(c.pos!));
  /** Whether every cell that starts in a row is a header cell. */
  const isHeaderRow = (row: number) => grid.every((c) => c.row !== row || c.node.type.name === "tableHeader");
  /** An empty part of `c` in `row`: a part of a header that reaches down into body rows is a body cell. */
  const emptyPart = (c: GridCell, row: number) => {
    const body = isHeaderRow(c.row) && !isHeaderRow(row);
    const type = body ? state.schema.nodes.tableCell : c.node.type;
    return type.createAndFill({ ...c.node.attrs, colspan: 1, rowspan: 1, colwidth: null })!;
  };
  let changed = false;

  for (const target of targets) {
    // Columns.
    const last = target.col + target.cols - 1;
    const moreCols = Math.max(0, cols - target.cols);
    if (moreCols) {
      for (const c of grid) {
        if (c === target) continue;
        if (c.col > last) c.col += moreCols;
        else if (c.col + c.cols - 1 >= last) {
          const at = last - c.col + 1;
          c.widths = [...divideLast(c.widths.slice(0, at), moreCols), ...c.widths.slice(at)];
          c.cols += moreCols;
        }
      }
      target.widths = divideLast(target.widths, moreCols);
      target.cols += moreCols;
      if (hasSpecs) {
        const m = /^([\d.]+)(\D+)$/.exec(specs[last]);
        const part = m ? `${Number((Number(m[1]) / (moreCols + 1)).toFixed(3))}${m[2]}` : specs[last];
        specs.splice(last, 1, ...Array<string>(moreCols + 1).fill(part));
        pixels = [...divideLast(pixels.slice(0, last + 1), moreCols), ...pixels.slice(last + 1)];
      }
    }
    // Rows.
    const lastRow = target.row + target.rows - 1;
    const moreRows = Math.max(0, rows - target.rows);
    if (moreRows) {
      for (const c of grid) {
        if (c === target) continue;
        if (c.row > lastRow) c.row += moreRows;
        else if (c.row + c.rows - 1 >= lastRow) c.rows += moreRows;
      }
      target.rows += moreRows;
      // A line under the row stays under the last of its parts.
      const above = gridRows[lastRow];
      const added = Array.from({ length: moreRows }, (_, i) => ({ pos: null, node: above.node, attrs: { ...above.attrs, lineBelow: i === moreRows - 1 ? above.attrs.lineBelow : "" } }));
      above.attrs = { ...above.attrs, lineBelow: "" };
      gridRows.splice(lastRow + 1, 0, ...added);
    }
    // The parts: the first is the cell itself, with its text.
    const { row, col, widths } = target;
    const across = shares(target.cols, cols);
    const down = shares(target.rows, rows);
    let y = row;
    for (const h of down) {
      let x = col;
      for (const w of across) {
        const part = { row: y, col: x, rows: h, cols: w, widths: widths.slice(x - col, x - col + w) };
        if (y === row && x === col) Object.assign(target, part);
        else grid.push({ ...part, pos: null, node: emptyPart(target, y) });
        x += w;
      }
      y += h;
    }
    changed ||= cols > 1 || rows > 1;
  }
  if (!changed) return false;

  // Written from the end of the table, so earlier positions stay right.
  const attrsOf = (c: GridCell) => ({ ...c.node.attrs, colspan: c.cols, rowspan: c.rows, colwidth: c.widths.some((w) => w > 0) ? c.widths : null });
  let rowEnd = tableStart + table.content.size;
  for (let r = gridRows.length - 1; r >= 0; r--) {
    const { pos, node, attrs } = gridRows[r];
    const cells = grid.filter((c) => c.row === r).sort((a, b) => a.col - b.col);
    if (pos === null) {
      tr.insert(rowEnd, node.type.create(attrs, cells.map((c) => c.node.type.create(attrsOf(c), c.node.content))));
      continue;
    }
    let at = pos + node.nodeSize - 1;
    for (const c of cells.reverse()) {
      const next = attrsOf(c);
      if (c.pos === null) tr.insert(at, c.node.type.create(next, c.node.content));
      else {
        if (JSON.stringify(next) !== JSON.stringify(c.node.attrs)) tr.setNodeMarkup(c.pos, undefined, next);
        at = c.pos;
      }
    }
    if (attrs !== node.attrs) tr.setNodeMarkup(pos, undefined, attrs);
    rowEnd = pos;
  }
  if (figure && hasSpecs) tr.setNodeMarkup($table.before(-1), undefined, { ...figure.attrs, colWidths: `${specs.join(",")}|${pixels.join(",")}` });
  // The cursor goes to the start of the first part.
  tr.setSelection(TextSelection.near(tr.doc.resolve(tr.mapping.map(targets[0].pos!) + 1)));
  return true;
}

/** Table → Split: asks how many columns and rows. */
export function splitCellDialog(editor: Editor) {
  const now = cellsToSplit(editor.state);
  if (!now) return;
  const merged = now.count === 1 && (now.cols > 1 || now.rows > 1);
  const dlg = dialog(now.count > 1 ? `Split ${now.count} cells` : "Split cell", {
    className: "split-dialog",
    note: merged ? "This cell was merged. These numbers undo the merge." : "The text stays in the first part.",
  });
  const cols = numberInput(merged ? now.cols : 2, 1, MAX, 1);
  const rows = numberInput(merged ? now.rows : 1, 1, MAX, 1);
  dlg.body.append(field("Columns", cols), field("Rows", rows));
  const count = (input: HTMLInputElement) => Math.min(MAX, Math.max(1, Math.round(Number(input.value)) || 1));
  const apply = () => {
    const [c, r] = [count(cols), count(rows)];
    dlg.close();
    editor
      .chain()
      .focus()
      .command(({ state, tr }) => splitCells(state, tr, c, r))
      .run();
  };
  dlg.buttons.append(button("Cancel", dlg.close), button("Split", apply, true));
  dlg.box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      e.preventDefault();
      apply();
    }
  });
  cols.focus();
  cols.select();
}
