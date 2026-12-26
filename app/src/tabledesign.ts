// Table → Design…: everything about how a table looks, in one dialog.
// Left: a gallery of ready-made looks (and looks you saved). Middle: the
// table typeset by Typst exactly as it will be in the PDF, scaled to fit.
// Right: every setting — lines, text, cells, columns, page and notes.

import type { Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { columnsAt } from "./columns";
import { currentColumnPixels, findTableFigure, isDark } from "./tables";
import { getFonts } from "./layout";
import { OTHER, TABLE_WIDTHS, fillWidths, sizeDialog } from "./sizes";
import { askText } from "./ui";

type Look = Record<string, string>;

/** Settings a saved look carries: how a table looks, not what it holds. */
const LOOK_KEYS = [
  "style", "headerFill", "stripeFill", "borderColor", "fontSize", "padding", "width", "captionPosition",
  "topRule", "headRule", "bottomRule", "rowLines", "colLines", "frame",
  "font", "headerSize", "headerBold", "headerItalic", "headerAlign", "firstColBold", "numbers", "hyphenate", "valign",
];
/** Settings of this one table. */
const TABLE_KEYS = ["placement", "repeatHeader", "breakable", "landscape", "notes", "colWidths", "shrink"];

/** A look with nothing set: what a new table gets. */
const PLAIN: Look = Object.fromEntries(LOOK_KEYS.map((k) => [k, ""]));
Object.assign(PLAIN, { style: "booktabs", fontSize: "normal", padding: "normal", width: "natural", captionPosition: "above" });

const PRESETS: [string, Look][] = [
  ["Academic", {}],
  ["Academic, compact", { fontSize: "9", padding: "compact", width: "full", numbers: "right" }],
  ["Academic, bold header", { headerBold: "yes", headRule: "0.8", width: "full", numbers: "right" }],
  ["Light grid", { style: "grid", headerFill: "#f2f2f2", borderColor: "#c8c8c8", width: "full" }],
  ["Grid", { style: "grid" }],
  ["Open grid", { style: "grid", frame: "0", topRule: "0.8", bottomRule: "0.8", headRule: "0.8", colLines: "0.4", rowLines: "0" }],
  ["Row lines", { rowLines: "0.4", borderColor: "#808080", width: "full", numbers: "right" }],
  ["Banded blue", { style: "striped", headerFill: "#bbdefb", stripeFill: "#e3f2fd", borderColor: "#1f3a5f", padding: "roomy", width: "full" }],
  ["Dark header", { style: "striped", headerFill: "#1f3a5f", stripeFill: "#f2f2f2", borderColor: "#1f3a5f", padding: "roomy", width: "full", headerBold: "yes" }],
  ["Report", { headerFill: "#ece6e0", borderColor: "#4e433b", fontSize: "10", padding: "roomy", width: "full", captionPosition: "below" }],
  ["Green", { style: "striped", headerFill: "#2e5e3e", stripeFill: "#e8f5e9", borderColor: "#2e5e3e", width: "full" }],
  ["Minimal", { topRule: "0", bottomRule: "0", headRule: "0.5", borderColor: "#999999", headerItalic: "yes", width: "full" }],
].map(([n, l]) => [n as string, { ...PLAIN, ...(l as Look) }]);

const SAVED_KEY = "scrift-table-looks";
function savedLooks(): [string, Look][] {
  try {
    const v = JSON.parse(localStorage.getItem(SAVED_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => Array.isArray(x) && typeof x[0] === "string" && x[1] && typeof x[1] === "object") : [];
  } catch {
    return [];
  }
}
function storeLooks(list: [string, Look][]) {
  try {
    localStorage.setItem(SAVED_KEY, JSON.stringify(list));
  } catch {
    /* not kept */
  }
}

const hex = (v: string | undefined) => (v && /^#[0-9a-f]{6}$/i.test(v) ? v : "");
/** Points from a line setting, or the style's own. */
function lineOf(look: Look, key: string): number {
  const v = parseFloat(look[key]);
  if (Number.isFinite(v)) return v;
  const grid = look.style === "grid";
  return ({ topRule: grid ? 0.5 : 0.8, headRule: 0.5, bottomRule: grid ? 0.5 : 0.8, rowLines: grid ? 0.5 : 0, colLines: grid ? 0.5 : 0, frame: grid ? 0.5 : 0 } as Record<string, number>)[key] ?? 0;
}

/** A small HTML picture of a look, for the gallery. */
function tilePicture(look: Look) {
  const ink = hex(look.borderColor) || "#000";
  const table = document.createElement("table");
  table.className = "td-preview";
  const px = (pt: number) => (pt > 0 ? `${Math.max(1, Math.round(pt * 1.5))}px solid ${ink}` : "");
  const rows = 4;
  const cols = 3;
  for (let i = 0; i < rows; i++) {
    const tr = document.createElement("tr");
    for (let j = 0; j < cols; j++) {
      const td = document.createElement(i === 0 ? "th" : "td");
      const fill = i === 0 ? hex(look.headerFill) : look.style === "striped" && i % 2 === 0 ? hex(look.stripeFill) || "#f0f0f0" : "";
      if (fill) td.style.background = fill;
      // A short bar stands for text.
      const bar = document.createElement("i");
      bar.style.background = fill && isDark(fill) ? "#fff" : i === 0 ? "#555" : "#999";
      if (i === 0 && look.headerBold === "yes") bar.style.height = "3px";
      td.append(bar);
      const b: string[] = [];
      if (i === 0) b.push(px(lineOf(look, "topRule")) && `border-top:${px(lineOf(look, "topRule"))}`);
      if (i === 0) b.push(px(lineOf(look, "headRule")) && `border-bottom:${px(lineOf(look, "headRule"))}`);
      else if (i === rows - 1) b.push(px(lineOf(look, "bottomRule")) && `border-bottom:${px(lineOf(look, "bottomRule"))}`);
      else b.push(px(lineOf(look, "rowLines")) && `border-bottom:${px(lineOf(look, "rowLines"))}`);
      if (j > 0) b.push(px(lineOf(look, "colLines")) && `border-left:${px(lineOf(look, "colLines"))}`);
      if (j === 0) b.push(px(lineOf(look, "frame")) && `border-left:${px(lineOf(look, "frame"))}`);
      if (j === cols - 1) b.push(px(lineOf(look, "frame")) && `border-right:${px(lineOf(look, "frame"))}`);
      td.style.cssText += ";" + b.filter(Boolean).join(";");
      tr.append(td);
    }
    table.append(tr);
  }
  return table;
}

type ColMode = "keep" | "auto" | "equal" | "custom";

export function tableDesignDialog(editor: Editor) {
  const found = findTableFigure(editor.state);
  if (!found) return;
  const figureJson = found.node.toJSON() as { attrs: Look; content: unknown[] };
  const look: Look = {};
  for (const k of [...LOOK_KEYS, ...TABLE_KEYS]) look[k] = String(found.node.attrs[k] ?? "");
  for (const k of Object.keys(PLAIN)) if (!look[k]) look[k] = PLAIN[k];
  const px = currentColumnPixels(editor.state) ?? [];
  const ncols = px.length || 1;
  const headers = columnLabels(found.node, ncols);

  // Column widths: as set here before (if still valid), else as dragged, else automatic.
  const stored = look.colWidths.split("|");
  const storedSpecs = stored[0] ? stored[0].split(",") : [];
  const storedPx = (stored[1] ?? "").split(",").map(Number);
  const storedValid = storedSpecs.length === ncols && storedPx.length === ncols && storedPx.every((v, i) => Math.abs(v - (px[i] ?? 0)) < 1.5);
  const dragged = px.length > 0 && px.every((w) => w > 0);
  let colMode: ColMode = storedValid ? "custom" : dragged ? "keep" : "auto";
  let specs: string[] = storedValid ? storedSpecs : Array(ncols).fill("auto");

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop tdz-backdrop";
  const box = document.createElement("div");
  box.className = "modal table-designer";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Table design");
  backdrop.append(box);
  let closed = false;
  const close = () => {
    closed = true;
    if (pictureUrl) URL.revokeObjectURL(pictureUrl);
    backdrop.remove();
    window.removeEventListener("resize", fit);
  };
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const head = document.createElement("div");
  head.className = "modal-head";
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close (Esc)" });
  x.onclick = close;
  head.append(Object.assign(document.createElement("strong"), { textContent: "Table design" }), x);

  const main = document.createElement("div");
  main.className = "tdz-main";
  const gallery = document.createElement("div");
  gallery.className = "tdz-gallery";
  const middle = document.createElement("div");
  middle.className = "tdz-middle";
  const settings = document.createElement("div");
  settings.className = "tdz-settings";
  main.append(gallery, middle, settings);

  // ---- Preview: the real typeset table, fitted to the space ----
  const bar = document.createElement("div");
  bar.className = "tdz-bar";
  const state = Object.assign(document.createElement("span"), { className: "tdz-state" });
  let zoom: "fit" | number = "fit";
  const zoomBtns = (["fit", 1, 1.5] as const).map((z) => {
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: z === "fit" ? "Fit" : `${z * 100}%` });
    b.title = z === "fit" ? "Show the whole table" : "Show the table at this size (scroll to see all of it)";
    b.onclick = () => {
      zoom = z;
      fit();
    };
    return b;
  });
  bar.append(state, ...zoomBtns);
  const stage = document.createElement("div");
  stage.className = "tdz-stage";
  middle.append(bar, stage);

  // The typeset table, shown as a picture (like the pages of the preview).
  const picture = document.createElement("img");
  picture.alt = "The table as it will look in the PDF";
  picture.onload = () => fit();
  let pictureUrl = "";

  /** Sizes the picture: the whole table fits (Fit), or a set zoom. */
  function fit() {
    zoomBtns.forEach((b, i) => b.classList.toggle("on", (["fit", 1, 1.5] as const)[i] === zoom));
    const natural = { w: picture.naturalWidth, h: picture.naturalHeight };
    if (!natural.w || !natural.h) return;
    let scale: number;
    if (zoom === "fit") {
      const room = { w: stage.clientWidth - 24, h: stage.clientHeight - 24 };
      scale = Math.min(room.w / natural.w, room.h / natural.h, 1.6);
    } else scale = zoom;
    picture.style.width = `${Math.max(40, natural.w * scale)}px`;
    picture.style.height = `${Math.max(20, natural.h * scale)}px`;
    stage.classList.toggle("scroll", zoom !== "fit");
  }

  /** The table as the preview should typeset it. */
  function previewFigure() {
    const attrs: Look = { ...figureJson.attrs, ...look };
    const fig = JSON.parse(JSON.stringify({ ...figureJson, attrs })) as typeof figureJson;
    const cells = (f: (cell: { attrs?: Record<string, unknown> }) => void) => {
      const table = (fig.content as { type: string; content?: { content?: { attrs?: Record<string, unknown> }[] }[] }[]).find((n) => n.type === "table");
      table?.content?.forEach((row) => row.content?.forEach(f));
    };
    const sig = px.map((w) => Math.round(w)).join(",");
    if (colMode === "auto") {
      cells((c) => c.attrs && (c.attrs.colwidth = null));
      fig.attrs.colWidths = "";
    } else if (colMode === "equal") fig.attrs.colWidths = `${Array(ncols).fill("1fr").join(",")}|${sig}`;
    else if (colMode === "custom") fig.attrs.colWidths = `${specs.join(",")}|${sig}`;
    else fig.attrs.colWidths = "";
    return fig;
  }

  let seq = 0;
  let timer: number | undefined;
  function schedulePreview() {
    window.clearTimeout(timer);
    state.textContent = "Typesetting…";
    timer = window.setTimeout(async () => {
      const mine = ++seq;
      try {
        const svg = await invoke<string>("table_preview", { figure: previewFigure(), columns: columnsAt(editor, found!.pos) });
        if (closed || mine !== seq) return;
        if (pictureUrl) URL.revokeObjectURL(pictureUrl);
        pictureUrl = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
        picture.src = pictureUrl;
        if (!picture.isConnected) stage.replaceChildren(picture);
        state.textContent = "As in the PDF";
      } catch (e) {
        if (closed || mine !== seq) return;
        state.textContent = `Could not typeset the table: ${e}`;
      }
    }, 180);
  }

  // ---- Gallery ----
  const tile = (name: string, l: Look, saved?: number) => {
    const b = document.createElement("button");
    b.className = "tdz-tile";
    b.title = `Use the look "${name}"`;
    const pic = document.createElement("div");
    pic.className = "tdz-pic";
    pic.append(tilePicture({ ...PLAIN, ...l }));
    b.append(pic, Object.assign(document.createElement("span"), { textContent: name }));
    b.onclick = () => {
      for (const k of LOOK_KEYS) look[k] = l[k] ?? PLAIN[k] ?? "";
      update();
    };
    if (saved !== undefined) {
      const del = Object.assign(document.createElement("i"), { className: "tdz-del", textContent: "×", title: "Remove this saved look" });
      del.onclick = (e) => {
        e.stopPropagation();
        const list = savedLooks();
        list.splice(saved, 1);
        storeLooks(list);
        drawGallery();
      };
      b.append(del);
    }
    return b;
  };
  const drawGallery = () => {
    gallery.replaceChildren();
    gallery.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: "Looks" }));
    const grid = document.createElement("div");
    grid.className = "tdz-tiles";
    PRESETS.forEach(([n, l]) => grid.append(tile(n, l)));
    gallery.append(grid);
    const saved = savedLooks();
    if (saved.length) {
      gallery.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: "Your looks" }));
      const mine = document.createElement("div");
      mine.className = "tdz-tiles";
      saved.forEach(([n, l], i) => mine.append(tile(n, l, i)));
      gallery.append(mine);
    }
  };

  // ---- Settings ----
  const drawSettings = () => {
    const scroll = settings.scrollTop;
    settings.replaceChildren();
    let grid: HTMLElement;
    const section = (title: string) => {
      settings.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: title }));
      grid = document.createElement("div");
      grid.className = "se-grid";
      settings.append(grid);
    };
    const row = (label: string, ...inputs: (Node | string)[]) => {
      grid.append(Object.assign(document.createElement("span"), { className: "se-label", textContent: label }));
      const cell = document.createElement("div");
      cell.className = "se-cell";
      cell.append(...inputs);
      grid.append(cell);
    };
    const select = (key: string, options: [string, string][], title = "") => {
      const sel = document.createElement("select");
      sel.title = title;
      for (const [v, t] of options) sel.append(new Option(t, v));
      if (![...sel.options].some((o) => o.value === look[key])) sel.append(new Option(look[key], look[key]));
      sel.value = look[key];
      sel.onchange = () => {
        look[key] = sel.value;
        update();
      };
      return sel;
    };
    const check = (key: string, text: string, onByDefault = false) => {
      const label = document.createElement("label");
      label.className = "tdz-check";
      const on = onByDefault ? look[key] !== "no" : look[key] === "yes";
      const input = Object.assign(document.createElement("input"), { type: "checkbox", checked: on });
      input.onchange = () => {
        look[key] = onByDefault ? (input.checked ? "" : "no") : input.checked ? "yes" : "";
        update();
      };
      label.append(input, text);
      return label;
    };
    const color = (key: string, none: string) => {
      const wrap = document.createElement("span");
      wrap.className = "se-unit";
      const input = Object.assign(document.createElement("input"), { type: "color", value: hex(look[key]) || "#ffffff" });
      input.onchange = () => {
        look[key] = input.value;
        update();
      };
      const off = Object.assign(document.createElement("button"), { className: "small" + (hex(look[key]) ? "" : " on"), textContent: none });
      off.onclick = () => {
        look[key] = "";
        update();
      };
      wrap.append(input, off);
      return wrap;
    };
    const lineSel = (key: string) => {
      const d = lineOf({ ...look, [key]: "" }, key);
      return select(key, [
        ["", d ? `As style (${d} pt)` : "As style (none)"],
        ["0", "None"],
        ["0.3", "Hairline 0.3 pt"],
        ["0.5", "Thin 0.5 pt"],
        ["0.8", "Medium 0.8 pt"],
        ["1.2", "Thick 1.2 pt"],
        ["2", "Heavy 2 pt"],
      ]);
    };
    const sizes = (as: string): [string, string][] => [["", as], ...["7", "8", "9", "10", "11", "12", "14"].map((v): [string, string] => [v, `${v} pt`])];

    section("Look");
    row("Lines", select("style", [["booktabs", "Three lines (academic)"], ["striped", "Three lines, striped rows"], ["grid", "Grid"]]));
    row("Line colour", color("borderColor", "Black"));
    row("Header row", color("headerFill", "No colour"));
    if (look.style === "striped") row("Stripes", color("stripeFill", "Light grey"));

    section("Lines");
    row("Above the table", lineSel("topRule"));
    row("Under the header", lineSel("headRule"));
    row("Under the table", lineSel("bottomRule"));
    row("Between rows", lineSel("rowLines"));
    row("Between columns", lineSel("colLines"));
    row("Left and right sides", lineSel("frame"));
    grid!.append(Object.assign(document.createElement("p"), { className: "modal-note tdz-span", textContent: "A line under one row: put the cursor in the row, then Table tab → Line below." }));

    section("Text");
    const fontInput = Object.assign(document.createElement("input"), { value: look.font, placeholder: "As the document" });
    fontInput.setAttribute("list", "tdz-fonts");
    const list = document.createElement("datalist");
    list.id = "tdz-fonts";
    for (const f of getFonts()) list.append(new Option(f));
    fontInput.onchange = () => {
      look.font = fontInput.value.trim();
      update();
    };
    row("Font", fontInput, list);
    const size = select("fontSize", [["normal", "As style"], ["small", "Smaller"], ...sizes("As style").slice(1)]);
    row("Size", size);
    row("Header size", select("headerSize", sizes("As the table")));
    row("Header", check("headerBold", "Bold"), check("headerItalic", "Italic"), select("headerAlign", [["", "Left"], ["center", "Centred"], ["right", "Right"]], "Alignment of header cells without their own"));
    row("First column", check("firstColBold", "Bold"));
    row("Numbers", select("numbers", [["", "As each cell"], ["right", "Right-aligned"], ["center", "Centred"]], "Cells holding a number (also 0.84 (0.40–1.78), < 0.001, –) are aligned like this, unless set per cell"));
    row("Long words", check("hyphenate", "Split with a hyphen at the line end"));
    row("Too wide", check("shrink", "Make the text smaller to fit the page", true));

    section("Cells");
    const custom = /^[\d.]+,[\d.]+$/.test(look.padding);
    const pad = select("padding", [["compact", "Compact"], ["normal", "Normal"], ["roomy", "Roomy"], ["tall", "Tall"], [custom ? look.padding : "4,6", "Custom"]]);
    row("Space in cells", pad);
    if (custom) {
      const [y, xx] = look.padding.split(",");
      const num = (v: string, title: string, set: (n: string) => void) => {
        const i = Object.assign(document.createElement("input"), { type: "number", min: "0", max: "30", step: "0.5", value: v, title });
        i.style.width = "58px";
        i.onchange = () => {
          set(String(Math.min(30, Math.max(0, Number(i.value) || 0))));
          update();
        };
        return i;
      };
      row(
        "",
        "above/below",
        num(y, "Space above and below the text, in points", (n) => (look.padding = `${n},${xx}`)),
        "sides",
        num(xx, "Space left and right of the text, in points", (n) => (look.padding = `${y},${n}`)),
        "pt",
      );
    }
    row("Text in cells", select("valign", [["", "Middle"], ["top", "Top"], ["bottom", "Bottom"]], "Vertical position of text in taller cells"));

    section("Columns");
    const width = document.createElement("select");
    fillWidths(width, TABLE_WIDTHS, look.width);
    width.onchange = () => {
      const set = (w: string) => {
        look.width = w.replace("%", "");
        update();
      };
      if (width.value !== OTHER) return set(width.value);
      fillWidths(width, TABLE_WIDTHS, look.width);
      sizeDialog("Table size", look.width, "A table wider than the text is made to fit.", set);
    };
    row("Table width", width);
    const modeSel = document.createElement("select");
    const modes: [ColMode, string][] = [["auto", "Each as wide as its text"], ["equal", "All the same width"], ["custom", "Set each column"]];
    if (dragged) modes.unshift(["keep", "As dragged in the editor"]);
    for (const [v, t] of modes) modeSel.append(new Option(t, v));
    modeSel.value = colMode;
    modeSel.onchange = () => {
      colMode = modeSel.value as ColMode;
      update();
    };
    row("Column widths", modeSel);
    if (colMode === "custom") {
      const cols = document.createElement("div");
      cols.className = "tdz-cols";
      specs.forEach((spec, i) => {
        const label = Object.assign(document.createElement("span"), { className: "tdz-col-name", textContent: headers[i] || `Column ${i + 1}`, title: headers[i] || "" });
        const input = Object.assign(document.createElement("input"), { value: spec === "auto" ? "" : spec, placeholder: "auto" });
        input.title = "auto, a width in cm (3cm), a share of the table (20%) or a part of the room left (1fr, 2fr)";
        input.onchange = () => {
          specs[i] = normalizeSpec(input.value);
          input.value = specs[i] === "auto" ? "" : specs[i];
          update();
        };
        cols.append(label, input);
      });
      grid!.append(cols);
      grid!.append(Object.assign(document.createElement("p"), { className: "modal-note tdz-span", textContent: "auto, 3cm, 20% or 1fr. Dragging a column edge in the editor later goes back to the dragged widths." }));
    }

    section("Caption and page");
    row("Caption", select("captionPosition", [["above", "Above the table"], ["below", "Below the table"]]));
    row("Place", select("placement", [["here", "In the text"], ["top", "Top of a page"], ["bottom", "Bottom of a page"]]));
    row("", check("breakable", "May continue on the next page"));
    row("", check("repeatHeader", "Repeat the header on each page", true));
    row("", check("landscape", "On its own page, turned sideways"));

    section("Notes under the table");
    const notes = Object.assign(document.createElement("textarea"), {
      className: "tdz-notes",
      value: look.notes,
      placeholder: "Abbreviations, sources, significance (* p < 0.05)…",
      rows: 3,
    });
    notes.oninput = () => {
      look.notes = notes.value;
      schedulePreview();
    };
    settings.append(notes);
    settings.scrollTop = scroll;
  };

  function update() {
    drawSettings();
    schedulePreview();
  }

  // ---- Buttons ----
  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const saveBtn = Object.assign(document.createElement("button"), { textContent: "Save this look", title: "Keep this look to use on other tables" });
  saveBtn.onclick = async () => {
    const name = await askText("Save this look", "My table look");
    if (!name) return;
    const list = savedLooks().filter(([n]) => n !== name);
    const keep: Look = {};
    for (const k of LOOK_KEYS) keep[k] = look[k];
    list.push([name.slice(0, 40), keep]);
    storeLooks(list);
    drawGallery();
  };
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  cancel.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: "Apply" });
  ok.onclick = () => {
    close();
    const attrs: Look = {};
    for (const k of [...LOOK_KEYS, ...TABLE_KEYS]) attrs[k] = look[k];
    const chain = editor.chain().focus();
    if (colMode === "auto") {
      chain.setEqualColumns(false);
      attrs.colWidths = "";
    } else if (colMode === "equal") {
      chain.setEqualColumns(true);
      attrs.colWidths = "";
    } else if (colMode === "custom") {
      // The editor shows roughly these widths; the PDF uses them exactly.
      const pixels = specs.map(specPixels);
      chain.setColumnPixels(pixels);
      attrs.colWidths = `${specs.join(",")}|${pixels.join(",")}`;
    } else attrs.colWidths = "";
    chain.setTableFigureAttrs(attrs).run();
  };
  buttons.append(cancel, ok);
  foot.append(saveBtn, buttons);
  box.append(head, main, foot);
  document.body.append(backdrop);
  window.addEventListener("resize", fit);
  drawGallery();
  update();
  ok.focus();
}

/** A column width as typed ("3 cm", "20 %", "2fr", "") in the stored form. */
function normalizeSpec(v: string): string {
  const t = v.trim().toLowerCase().replace(/\s+/g, "").replace(",", ".");
  const m = /^(\d+(?:\.\d+)?)(cm|%|fr)?$/.exec(t);
  if (!m) return "auto";
  const n = Number(m[1]);
  if (!(n > 0)) return "auto";
  return `${n}${m[2] ?? "cm"}`;
}

/** About the width a column setting gets on the editor page (0: as its text). */
function specPixels(spec: string): number {
  const n = parseFloat(spec);
  if (spec.endsWith("cm")) return Math.round(n * 37.8);
  if (spec.endsWith("%")) return Math.round((n / 100) * 620);
  return 0;
}

/** A short name for each column: the text of its header cell. */
function columnLabels(figure: import("@tiptap/pm/model").Node, ncols: number): string[] {
  const out: string[] = Array(ncols).fill("");
  figure.forEach((child) => {
    if (child.type.name !== "table") return;
    // The last header row names the columns best (the first may be merged).
    let header: import("@tiptap/pm/model").Node | null = null;
    child.forEach((row) => {
      let isHeader = true;
      row.forEach((c) => (isHeader &&= c.type.name === "tableHeader"));
      if (isHeader) header = row;
    });
    const row = (header ?? child.firstChild) as import("@tiptap/pm/model").Node | null;
    let col = 0;
    row?.forEach((cell) => {
      const span = Number(cell.attrs.colspan) || 1;
      const name = cell.textContent.trim().slice(0, 28);
      // A merged header names each of its columns: "Cases, part 2".
      for (let i = 0; i < span && col < ncols; i++) out[col++] = span > 1 && name ? `${name}, part ${i + 1}` : name;
    });
  });
  return out;
}
