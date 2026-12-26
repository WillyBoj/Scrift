// Tables: a table together with its caption and layout settings
// (style, caption position, placement on the page, text size, width).
// Node names match what the Rust converter (core/src/convert.rs) reads.

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { Table, TableCell, TableHeader, TableRow } from "@tiptap/extension-table";
import { Plugin, PluginKey, TextSelection, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { openQuickTool, quickButton } from "./quick";
import { TableMap, selectedRect } from "@tiptap/pm/tables";
import { placeBelow } from "./below";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    tableFigure: {
      insertTableFigure: (opts: { rows: number; cols: number }) => ReturnType;
      setTableFigureAttr: (name: string, value: string) => ReturnType;
      /** Several settings at once (one undo step). */
      setTableFigureAttrs: (attrs: Record<string, string>) => ReturnType;
      deleteTableFigure: () => ReturnType;
      /** Fills the selected cells, or the whole row or column of the cursor (null: no fill). */
      setCellFill: (color: string | null, scope: "cell" | "row" | "column") => ReturnType;
      /** Sets the cursor's column to `percent` of the table width (the others share the rest). */
      setColumnPercent: (percent: number) => ReturnType;
      /** All columns equally wide, or (`null`) as wide as their contents. */
      setEqualColumns: (equal: boolean) => ReturnType;
      /** Editor widths of every column in pixels (0: as wide as the contents). */
      setColumnPixels: (widths: number[]) => ReturnType;
      /** A line under the cursor's rows (or none), as thick as `width` points. */
      setRowLine: (width: string) => ReturnType;
    };
  }
}

/** Horizontal alignment and fill colour of a cell, shown in the editor and used in the PDF. */
const alignAttr = {
  align: {
    default: null,
    parseHTML: (el: HTMLElement) => el.style.textAlign || null,
    renderHTML: () => ({}),
  },
  background: {
    default: null,
    parseHTML: (el: HTMLElement) => el.getAttribute("data-fill"),
    renderHTML: () => ({}),
  },
  // Renders both, so the inline styles combine.
  cellStyle: {
    default: null,
    parseHTML: () => null,
    renderHTML: (attrs: Record<string, unknown>) => {
      const style: string[] = [];
      const out: Record<string, string> = {};
      if (attrs.align) style.push(`text-align: ${attrs.align}`);
      if (typeof attrs.background === "string" && /^#[0-9a-f]{6}$/i.test(attrs.background)) {
        style.push(`background-color: ${attrs.background}`);
        out["data-fill"] = attrs.background;
        // Dark fills get white text, as in the PDF.
        if (isDark(attrs.background)) style.push("color: #fff");
      }
      return style.length ? { ...out, style: style.join("; ") } : {};
    },
  },
};

/** Whether text on this colour should be white. */
export function isDark(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  return 0.299 * r + 0.587 * g + 0.114 * b < 128;
}

export const ScriftTableCell = TableCell.extend({
  addAttributes() {
    return { ...this.parent?.(), ...alignAttr };
  },
});

export const ScriftTableHeader = TableHeader.extend({
  addAttributes() {
    return { ...this.parent?.(), ...alignAttr };
  },
});

/** The grid itself; it only lives inside a table figure. */
export const ScriftTable = Table.extend({ group: "tableContent" }).configure({
  resizable: true,
  allowTableNodeSelection: true,
});

/** A row; it may carry a line under it (Table tab → Line below). */
export const ScriftTableRow = TableRow.extend({
  addAttributes() {
    return {
      ...this.parent?.(),
      lineBelow: {
        default: "",
        parseHTML: (el: HTMLElement) => el.getAttribute("data-line-below") ?? "",
        renderHTML: (attrs: Record<string, unknown>) => (attrs.lineBelow ? { "data-line-below": attrs.lineBelow } : {}),
      },
    };
  },
});

export const TableCaption = Node.create({
  name: "tableCaption",
  content: "inline*",
  parseHTML: () => [{ tag: "div.table-caption" }],
  renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { class: "table-caption" }), 0],
});

/** Finds the table figure around the cursor: its position and node. */
export function findTableFigure(state: EditorState) {
  const { $from } = state.selection;
  for (let depth = $from.depth; depth > 0; depth--) {
    const node = $from.node(depth);
    if (node.type.name === "tableFigure") return { pos: $from.before(depth), node };
  }
  // A whole table figure can also be selected as a node.
  const sel = state.selection as { node?: { type: { name: string } } };
  if (sel.node?.type.name === "tableFigure") return { pos: state.selection.from, node: sel.node as never };
  return null;
}

/**
 * The quick "Table design" button on each table: a widget at the start of
 * the table figure (not part of the document). Pressing it puts the cursor
 * in the table and opens the designer for it.
 */
function tableQuickButtons() {
  const build = (doc: EditorState["doc"]) => {
    const widgets: Decoration[] = [];
    doc.descendants((node, pos) => {
      if (node.type.name !== "tableFigure") return true;
      // One small toolbar row at the top of the table's card, in the
      // card's own flow, so the buttons never sit on its border.
      widgets.push(
        Decoration.widget(
          pos + 1,
          (view, getPos) => {
            const bar = document.createElement("div");
            bar.className = "table-tools";
            bar.contentEditable = "false";
            bar.append(
              // Save table as: a Word file or a PDF of this table.
              quickButton(
                "Save table as",
                "Save this table with its caption and notes as a Word file or a PDF",
                () => {
                  const at = getPos();
                  if (at === undefined) return;
                  const $at = view.state.doc.resolve(at);
                  for (let d = $at.depth; d > 0; d--) {
                    if ($at.node(d).type.name === "tableFigure") return openQuickTool({ tool: "saveTable", pos: $at.before(d) });
                  }
                },
              ),
              quickButton(
                "Table design",
                "Open the table designer for this table",
                () => {
                  const at = getPos();
                  if (at === undefined) return;
                  const $at = view.state.doc.resolve(at);
                  let figurePos = -1;
                  for (let d = $at.depth; d > 0; d--) if ($at.node(d).type.name === "tableFigure") figurePos = $at.before(d);
                  const figure = figurePos >= 0 ? view.state.doc.nodeAt(figurePos) : null;
                  if (!figure) return;
                  // The cursor goes into the first cell, unless it is in this table already.
                  const { from } = view.state.selection;
                  if (from <= figurePos || from >= figurePos + figure.nodeSize) {
                    let cell = -1;
                    figure.descendants((n, p) => {
                      if (cell < 0 && n.isTextblock) cell = figurePos + 1 + p + 1;
                      return cell < 0;
                    });
                    if (cell >= 0) view.dispatch(view.state.tr.setSelection(TextSelection.create(view.state.doc, cell)));
                  }
                  openQuickTool({ tool: "tableDesign" });
                },
              ),
            );
            return bar;
          },
          { side: -1, ignoreSelection: true, stopEvent: () => true, key: "table-tools" },
        ),
      );
      return false;
    });
    return DecorationSet.create(doc, widgets);
  };
  const key = new PluginKey<DecorationSet>("tableQuickButtons");
  return new Plugin<DecorationSet>({
    key,
    state: {
      init: (_, state) => build(state.doc),
      apply: (tr, old) => (tr.docChanged ? build(tr.doc) : old),
    },
    props: { decorations: (state) => key.getState(state) },
  });
}

export const TableFigure = Node.create({
  name: "tableFigure",
  group: "block",
  // Table first, so a table pasted from Excel or Word fits straight in.
  content: "table tableCaption",
  isolating: true,
  draggable: true,
  addAttributes() {
    const attr = (name: string, fallback: string) => ({
      default: fallback,
      parseHTML: (el: HTMLElement) => el.getAttribute(`data-${name}`) ?? fallback,
      renderHTML: (attrs: Record<string, unknown>) => ({ [`data-${name}`]: attrs[name] }),
    });
    return {
      style: attr("style", "booktabs"),
      captionPosition: attr("captionPosition", "above"),
      placement: attr("placement", "here"),
      fontSize: attr("fontSize", "normal"),
      width: attr("width", "natural"),
      label: attr("label", ""),
      // Colours ("" = none / the style's own), and the space inside cells.
      headerFill: attr("headerFill", ""),
      stripeFill: attr("stripeFill", ""),
      borderColor: attr("borderColor", ""),
      padding: attr("padding", "normal"),
      // Table → Design…: lines (points, "" = the style's own), text,
      // cells, columns and page. "" always means "as the style does it".
      topRule: attr("topRule", ""),
      headRule: attr("headRule", ""),
      bottomRule: attr("bottomRule", ""),
      rowLines: attr("rowLines", ""),
      colLines: attr("colLines", ""),
      frame: attr("frame", ""),
      font: attr("font", ""),
      headerSize: attr("headerSize", ""),
      headerBold: attr("headerBold", ""),
      headerItalic: attr("headerItalic", ""),
      headerAlign: attr("headerAlign", ""),
      firstColBold: attr("firstColBold", ""),
      numbers: attr("numbers", ""),
      hyphenate: attr("hyphenate", ""),
      valign: attr("valign", ""),
      colWidths: attr("colWidths", ""),
      repeatHeader: attr("repeatHeader", ""),
      breakable: attr("breakable", ""),
      landscape: attr("landscape", ""),
      notes: attr("notes", ""),
      shrink: attr("shrink", ""),
    };
  },
  addProseMirrorPlugins: () => [tableQuickButtons()],
  parseHTML: () => [{ tag: "div.table-figure" }],
  renderHTML: ({ node, HTMLAttributes }) => {
    // The table's own colours, as CSS variables for the editor's page.
    const hex = (v: unknown) => (typeof v === "string" && /^#[0-9a-f]{6}$/i.test(v) ? v : "");
    const vars = [
      hex(node.attrs.headerFill) && `--tbl-header: ${node.attrs.headerFill}; --tbl-header-text: ${isDark(node.attrs.headerFill) ? "#fff" : "inherit"}`,
      hex(node.attrs.stripeFill) && `--tbl-stripe: ${node.attrs.stripeFill}`,
      hex(node.attrs.borderColor) && `--tbl-line: ${node.attrs.borderColor}`,
      tableTextSize(node.attrs.fontSize) && `--tbl-size: ${tableTextSize(node.attrs.fontSize)}`,
      tableTextSize(node.attrs.headerSize) && `--tbl-head-size: ${tableTextSize(node.attrs.headerSize)}`,
      typeof node.attrs.font === "string" && /^[\w ,.'-]{1,80}$/.test(node.attrs.font) && `--tbl-font: "${node.attrs.font}"`,
    ].filter(Boolean);
    const style = vars.length ? { style: vars.join("; ") } : {};
    return ["div", mergeAttributes(HTMLAttributes, { class: "table-figure" }, style), 0];
  },
  addCommands() {
    return {
      insertTableFigure:
        ({ rows, cols }) =>
        ({ chain }) => {
          const cell = (type: string) => ({ type, content: [{ type: "paragraph" }] });
          const row = (type: string) => ({ type: "tableRow", content: Array.from({ length: cols }, () => cell(type)) });
          const table = {
            type: "table",
            content: [row("tableHeader"), ...Array.from({ length: Math.max(rows - 1, 1) }, () => row("tableCell"))],
          };
          const label = `tab:t${Date.now().toString(36)}`;
          return chain()
            .command(placeBelow)
            .insertContent([
              { type: this.name, attrs: { label }, content: [table, { type: "tableCaption" }] },
              { type: "paragraph" },
            ])
            // Put the cursor in the first cell, ready to type.
            .command(({ tr }) => {
              tr.doc.descendants((node, pos) => {
                if (node.type.name === this.name && node.attrs.label === label) {
                  // figure > table > row > cell > paragraph > text
                  tr.setSelection(TextSelection.create(tr.doc, pos + 5));
                }
                return node.type.name !== "table";
              });
              return true;
            })
            .run();
        },
      setTableFigureAttr:
        (name, value) =>
        ({ state, tr, dispatch }) => {
          const found = findTableFigure(state);
          if (!found) return false;
          if (dispatch) tr.setNodeMarkup(found.pos, undefined, { ...found.node.attrs, [name]: value });
          return true;
        },
      setTableFigureAttrs:
        (attrs) =>
        ({ state, tr, dispatch }) => {
          const found = findTableFigure(state);
          if (!found) return false;
          if (dispatch) tr.setNodeMarkup(found.pos, undefined, { ...found.node.attrs, ...attrs });
          return true;
        },
      setCellFill:
        (color, scope) =>
        ({ state, tr, dispatch }) => {
          let rect;
          try {
            rect = selectedRect(state);
          } catch {
            return false;
          }
          const { map, tableStart } = rect;
          const area =
            scope === "row"
              ? { left: 0, right: map.width, top: rect.top, bottom: rect.bottom }
              : scope === "column"
                ? { left: rect.left, right: rect.right, top: 0, bottom: map.height }
                : rect;
          if (dispatch) {
            for (const rel of map.cellsInRect(area)) {
              const pos = tableStart + rel;
              const cell = tr.doc.nodeAt(pos);
              if (cell) tr.setNodeMarkup(pos, undefined, { ...cell.attrs, background: color });
            }
          }
          return true;
        },
      setColumnPixels:
        (px) =>
        ({ state, tr, dispatch }) => {
          let rect;
          try {
            rect = selectedRect(state);
          } catch {
            return false;
          }
          if (px.length !== rect.map.width) return false;
          if (dispatch) writeWidths(tr, rect.tableStart, rect.table, rect.map, px);
          return true;
        },
      setRowLine:
        (width) =>
        ({ state, tr, dispatch }) => {
          let rect;
          try {
            rect = selectedRect(state);
          } catch {
            return false;
          }
          if (dispatch) {
            let pos = rect.tableStart;
            rect.table.forEach((row, _offset, i) => {
              if (i >= rect.top && i < rect.bottom) tr.setNodeMarkup(pos, undefined, { ...row.attrs, lineBelow: width });
              pos += row.nodeSize;
            });
          }
          return true;
        },
      setColumnPercent:
        (percent) =>
        ({ state, tr, dispatch }) => {
          let rect;
          try {
            rect = selectedRect(state);
          } catch {
            return false;
          }
          const widths = columnWidths(rect.table, rect.map);
          const total = Math.max(widths.reduce((a, b) => a + b, 0), 480);
          const col = rect.left;
          const p = Math.min(95, Math.max(5, percent)) / 100;
          const othersNow = widths.reduce((a, w, i) => (i === col ? a : a + w), 0) || 1;
          const next = widths.map((w, i) => (i === col ? total * p : (w / othersNow) * total * (1 - p)));
          if (dispatch) writeWidths(tr, rect.tableStart, rect.table, rect.map, next);
          return true;
        },
      setEqualColumns:
        (equal) =>
        ({ state, tr, dispatch }) => {
          let rect;
          try {
            rect = selectedRect(state);
          } catch {
            return false;
          }
          const widths = columnWidths(rect.table, rect.map);
          const total = Math.max(widths.reduce((a, b) => a + b, 0), 480);
          if (dispatch) writeWidths(tr, rect.tableStart, rect.table, rect.map, equal ? widths.map(() => total / widths.length) : null);
          return true;
        },
      deleteTableFigure:
        () =>
        ({ state, tr, dispatch }) => {
          const found = findTableFigure(state);
          if (!found) return false;
          if (dispatch) tr.delete(found.pos, found.pos + found.node.nodeSize);
          return true;
        },
    };
  },
});

export const tableExtensions = [
  TableFigure,
  TableCaption,
  ScriftTable,
  ScriftTableRow,
  ScriftTableHeader,
  ScriftTableCell,
];

/** The current table figure's settings, for the Table ribbon tab. */
export function tableFigureAttrs(editor: Editor): Record<string, string> | null {
  const found = findTableFigure(editor.state);
  return found ? (found.node.attrs as Record<string, string>) : null;
}

type PMNode = import("@tiptap/pm/model").Node;

/** A table text size setting ("9", "small") as a CSS size for the editor page. */
function tableTextSize(v: unknown): string {
  if (v === "small") return "0.8em";
  const n = Number(v);
  return typeof v === "string" && v !== "" && n >= 4 && n <= 30 ? `${n}pt` : "";
}

/** The cursor's row's line setting, for the ribbon. */
export function rowLine(state: EditorState): string {
  try {
    const rect = selectedRect(state);
    return String(rect.table.child(rect.top).attrs.lineBelow ?? "");
  } catch {
    return "";
  }
}

/** Each column's width in editor pixels where set (0: not set), for Table → Design…. */
export function currentColumnPixels(state: EditorState): number[] | null {
  try {
    const rect = selectedRect(state);
    const widths: number[] = Array(rect.map.width).fill(0);
    for (let i = 0; i < rect.map.map.length; i++) {
      const col = i % rect.map.width;
      if (widths[col]) continue;
      const pos = rect.map.map[i];
      const cell = rect.table.nodeAt(pos);
      const cr = rect.map.findCell(pos);
      const cw = cell?.attrs.colwidth as number[] | null;
      if (cw && cw[col - cr.left]) widths[col] = cw[col - cr.left];
    }
    return widths;
  } catch {
    return null;
  }
}

/** Each column's width in editor pixels (dragged widths, else an equal share). */
function columnWidths(table: PMNode, map: TableMap): number[] {
  const widths: (number | null)[] = Array(map.width).fill(null);
  for (let i = 0; i < map.map.length; i++) {
    const col = i % map.width;
    if (widths[col] != null) continue;
    const pos = map.map[i];
    const cell = table.nodeAt(pos);
    const rect = map.findCell(pos);
    const cw = cell?.attrs.colwidth as number[] | null;
    if (cw && cw[col - rect.left]) widths[col] = cw[col - rect.left];
  }
  const known = widths.filter((w): w is number => w != null);
  const fallback = known.length ? known.reduce((a, b) => a + b, 0) / known.length : 120;
  return widths.map((w) => w ?? fallback);
}

/** Writes column widths into every cell (`null` clears them: widths follow the contents). */
function writeWidths(tr: import("@tiptap/pm/state").Transaction, tableStart: number, table: PMNode, map: TableMap, widths: number[] | null) {
  const seen = new Set<number>();
  for (const pos of map.map) {
    if (seen.has(pos)) continue;
    seen.add(pos);
    const cell = table.nodeAt(pos);
    if (!cell) continue;
    const rect = map.findCell(pos);
    const part = widths ? widths.slice(rect.left, rect.right).map((w) => Math.round(w)) : null;
    const colwidth = part && part.some((w) => w > 0) ? part : null;
    tr.setNodeMarkup(tableStart + pos, undefined, { ...cell.attrs, colwidth });
  }
}
