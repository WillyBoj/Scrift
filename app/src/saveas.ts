// Save figure as / Save table as: one figure or table as its own file,
// named after its number (Figure 2, Table 1). Figures: PDF and SVG stay
// vector; PNG and TIFF at 300, 600 or 1200 dpi. Tables: a Word file with
// the table, its title and notes, or a PDF of the table as typeset.

import type { Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { save } from "@tauri-apps/plugin-dialog";
import { columnsAt } from "./columns";
import { targetName, targets } from "./references";
import { button, dialog, field, select } from "./ui";

type Status = (text: string, error?: boolean) => void;

const FIGURE_FORMATS: [string, string][] = [
  ["pdf", "PDF (vector, for print and journals)"],
  ["svg", "SVG (vector, for the web and editing)"],
  ["png", "PNG (picture)"],
  ["tiff", "TIFF (picture, as many journals ask)"],
];
const DPI: [string, string][] = [
  ["300", "300 dpi (photos, colour)"],
  ["600", "600 dpi (combination art)"],
  ["1200", "1200 dpi (line art)"],
];

/** Remembered between saves while the app is open. */
let lastFormat = "pdf";
let lastDpi = "600";
let lastTableFormat = "docx";

/** The folder the document is in, to suggest saving next to it. */
async function folderOf(file: string) {
  const at = Math.max(file.lastIndexOf("/"), file.lastIndexOf("\\"));
  return at > 0 ? file.slice(0, at + 1) : "";
}

function nameFor(editor: Editor, pos: number, fallback: string) {
  const t = targets(editor.state.doc).find((x) => x.pos === pos);
  return t ? targetName(t) : fallback;
}

/** Save figure as, for the figure at `pos`. */
export function saveFigureDialog(editor: Editor, pos: number, opts: { file: string; status: Status }) {
  const node = editor.state.doc.nodeAt(pos);
  if (!node || node.type.name !== "figure") return;
  const name = nameFor(editor, pos, "Figure");
  const d = dialog(`Save ${name} as`, {
    note: "The figure is saved without its caption, in the document's fonts.",
    onClose: () => editor.commands.focus(),
  });
  const format = select(FIGURE_FORMATS, lastFormat);
  const dpi = select(DPI, lastDpi);
  const dpiRow = field("Resolution", dpi, "Pictures are drawn at this resolution; PDF and SVG stay sharp at any size");
  const showDpi = () => (dpiRow.hidden = format.value !== "png" && format.value !== "tiff");
  format.onchange = showDpi;
  showDpi();
  d.body.append(field("File type", format), dpiRow);
  const go = async () => {
    lastFormat = format.value;
    lastDpi = dpi.value;
    const ext = format.value === "tiff" ? "tif" : format.value;
    const path = await save({
      title: `Save ${name} as`,
      defaultPath: `${await folderOf(opts.file)}${name}.${ext}`,
      filters: [{ name: format.value.toUpperCase(), extensions: format.value === "tiff" ? ["tif", "tiff"] : [ext] }],
    });
    if (!path) return;
    d.close();
    opts.status(`Saving ${name}…`);
    try {
      const figure = editor.state.doc.nodeAt(pos)?.toJSON();
      const out = await invoke<string>("save_figure_as", { figure, path, format: format.value, dpi: Number(dpi.value), columns: columnsAt(editor, pos) });
      opts.status(`${name} saved as ${out}`);
    } catch (e) {
      opts.status(String(e), true);
    }
  };
  d.buttons.append(button("Cancel", d.close), button("Save…", () => void go(), true));
}

/** Save table as, for the table figure at `pos`. */
export function saveTableDialog(editor: Editor, pos: number, opts: { file: string; status: Status }) {
  const node = editor.state.doc.nodeAt(pos);
  if (!node || node.type.name !== "tableFigure") return;
  const name = nameFor(editor, pos, "Table");
  const d = dialog(`Save ${name} as`, {
    note: "With the table's caption and notes.",
    onClose: () => editor.commands.focus(),
  });
  const format = select(
    [
      ["docx", "Word (.docx), to edit or send"],
      ["pdf", "PDF, as typeset"],
    ],
    lastTableFormat,
  );
  d.body.append(field("File type", format));
  const go = async () => {
    lastTableFormat = format.value;
    const path = await save({
      title: `Save ${name} as`,
      defaultPath: `${await folderOf(opts.file)}${name}.${format.value}`,
      filters: [{ name: format.value === "docx" ? "Word" : "PDF", extensions: [format.value] }],
    });
    if (!path) return;
    d.close();
    try {
      const figure = editor.state.doc.nodeAt(pos)?.toJSON();
      const out = await invoke<string>("save_table_as", { figure, path, format: format.value, columns: columnsAt(editor, pos) });
      opts.status(`${name} saved as ${out}`);
    } catch (e) {
      opts.status(String(e), true);
    }
  };
  d.buttons.append(button("Cancel", d.close), button("Save…", () => void go(), true));
}
