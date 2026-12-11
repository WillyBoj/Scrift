// Figure panels (Insert → Figure panels): several pictures, PDF and SVG
// figures or drawings put into one numbered figure, as journals want for
// multi-part figures. Panels sit in a grid, are labelled A, B, C in the
// document's font, can each have a sub-caption, and can be referred to
// on their own (Figure 2B). The result is one figure with one caption; it
// opens again here for changes, and follows the image library when a
// panel's file is updated. Typeset by core/src/convert.rs (panels_body).

import type { Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { loadThumbnail } from "./extensions";
import type { AssetInfo } from "./library";
import { panelLetter, panelsOf, type Panel, type Panels } from "./references";
import { button, check, dialog, field, select, textInput } from "./ui";
import { drawingPicture, parseDrawing } from "./drawing";

type Status = (text: string, error?: boolean) => void;

const DEFAULT: Panels = { columns: 2, gap: "normal", labels: { position: "inside", bold: true, case: "upper" }, panels: [] };

/** A drawing already in the document, offered as a panel. */
type DrawingChoice = { name: string; drawing: string };

function documentDrawings(editor: Editor): DrawingChoice[] {
  const out: DrawingChoice[] = [];
  let n = 0;
  editor.state.doc.descendants((node) => {
    if (node.type.name !== "figure") return true;
    n++;
    if (node.attrs.drawing) out.push({ name: `Drawing in Figure ${n}${node.textContent ? `: ${node.textContent.slice(0, 40)}` : ""}`, drawing: node.attrs.drawing });
    return false;
  });
  return out;
}

/**
 * Opens the composer: for a new figure, or (with `pos`) for the figure
 * made of panels at `pos`.
 */
export async function panelComposer(editor: Editor, opts: { status: Status; pos?: number }) {
  const existing = opts.pos !== undefined ? editor.state.doc.nodeAt(opts.pos) : null;
  const state: Panels = structuredClone(existing ? (panelsOf(existing.attrs) ?? DEFAULT) : DEFAULT);
  let assets: AssetInfo[] = [];
  try {
    assets = (await invoke<AssetInfo[]>("list_assets")).filter((a) => /\.(pdf|svg|png|jpe?g|gif|webp)$/i.test(a.name));
  } catch (e) {
    opts.status(String(e), true);
  }
  const drawings = documentDrawings(editor);

  const d = dialog(existing ? "Figure panels" : "Insert figure panels", {
    className: "panels-dialog",
    note: "Click a picture to add it as a panel; drag panels to reorder. The figure's caption is written under it in the text.",
    onClose: () => editor.commands.focus(),
  });
  d.body.classList.add("panels-body");

  // ---- Left: what can become a panel ----
  const source = document.createElement("div");
  source.className = "panels-source";
  source.append(Object.assign(document.createElement("div"), { className: "dlg-section", textContent: "Image library" }));
  const thumbs = new Map<string, string | null>();
  const thumbOf = async (src: string) => {
    if (!thumbs.has(src)) thumbs.set(src, await loadThumbnail(src));
    return thumbs.get(src) ?? null;
  };
  for (const a of assets) {
    const b = document.createElement("button");
    b.className = "panel-pick";
    b.title = `Add ${a.name} as a panel`;
    const img = document.createElement("img");
    img.alt = "";
    void thumbOf(a.src).then((u) => u && (img.src = u));
    b.append(img, Object.assign(document.createElement("span"), { textContent: a.name }));
    b.onclick = () => add({ src: a.src, caption: "" });
    source.append(b);
  }
  if (!assets.length) source.append(Object.assign(document.createElement("p"), { className: "modal-note", textContent: "No pictures yet. Insert → Figure or drag files into the image library first." }));
  if (drawings.length) {
    source.append(Object.assign(document.createElement("div"), { className: "dlg-section", textContent: "Drawings in this document" }));
    for (const dr of drawings) {
      const b = document.createElement("button");
      b.className = "panel-pick";
      b.title = "Add a copy of this drawing as a panel";
      const parsed = parseDrawing(dr.drawing);
      if (parsed) b.append(drawingPicture(parsed));
      b.append(Object.assign(document.createElement("span"), { textContent: dr.name }));
      b.onclick = () => add({ src: "", drawing: dr.drawing, caption: "" });
      source.append(b);
    }
  }

  // ---- Right: settings, the panels and the preview ----
  const main = document.createElement("div");
  main.className = "panels-main";
  const columns = select(
    [1, 2, 3, 4].map((n) => [String(n), `${n} column${n > 1 ? "s" : ""}`] as [string, string]),
    String(state.columns),
  );
  const gap = select(
    [
      ["tight", "Tight"],
      ["normal", "Normal"],
      ["wide", "Wide"],
    ],
    state.gap,
  );
  const position = select(
    [
      ["inside", "Inside, top left"],
      ["outside", "Above, top left"],
      ["none", "No letters"],
    ],
    state.labels.position,
  );
  const letterCase = select(
    [
      ["upper", "A, B, C"],
      ["lower", "a, b, c"],
    ],
    state.labels.case,
  );
  const bold = check("Bold letters", state.labels.bold);
  const settings = document.createElement("div");
  settings.className = "panels-settings";
  settings.append(field("Grid", columns), field("Spacing", gap), field("Letters", position), field("Letter style", letterCase), bold.label);
  const grid = document.createElement("div");
  grid.className = "panels-grid";
  const preview = document.createElement("div");
  preview.className = "panels-preview";
  main.append(settings, grid, Object.assign(document.createElement("div"), { className: "dlg-section", textContent: "As typeset" }), preview);
  d.body.append(source, main);

  const read = () => {
    state.columns = Number(columns.value);
    state.gap = gap.value as Panels["gap"];
    state.labels = { position: position.value as Panels["labels"]["position"], bold: bold.input.checked, case: letterCase.value as "upper" | "lower" };
  };
  for (const c of [columns, gap, position, letterCase, bold.input]) c.addEventListener("change", () => (read(), draw()));

  let dragFrom = -1;
  function add(p: Panel) {
    state.panels.push(p);
    draw();
  }
  function draw() {
    grid.style.gridTemplateColumns = `repeat(${state.columns}, minmax(0, 1fr))`;
    grid.replaceChildren(
      ...state.panels.map((p, i) => {
        const card = document.createElement("div");
        card.className = "panel-card";
        card.draggable = true;
        const span = Math.min(p.span ?? 1, state.columns);
        card.style.gridColumn = `span ${span}`;
        const letter = state.labels.position === "none" ? "" : panelLetter(i, state.labels.case === "lower");
        const head = document.createElement("div");
        head.className = "panel-card-head";
        head.append(Object.assign(document.createElement("b"), { textContent: letter || `${i + 1}` }));
        const left = button("←", () => move(i, -1), false, "Move earlier");
        const right = button("→", () => move(i, 1), false, "Move later");
        const wide = button(span > 1 ? "Narrow" : "Wide", () => {
          p.span = (p.span ?? 1) > 1 ? 1 : 2;
          draw();
        }, false, "Span two cells of the grid, or one");
        const del = button("×", () => {
          state.panels.splice(i, 1);
          draw();
        }, false, "Take this panel out");
        for (const b of [left, right, wide, del]) b.className = "small";
        left.disabled = i === 0;
        right.disabled = i === state.panels.length - 1;
        wide.disabled = state.columns < 2;
        head.append(left, right, wide, del);
        const pic = document.createElement("div");
        pic.className = "panel-card-pic";
        if (p.drawing) {
          const parsed = parseDrawing(p.drawing);
          if (parsed) pic.append(drawingPicture(parsed));
        } else {
          const img = document.createElement("img");
          img.alt = p.src.split("/").pop() ?? "";
          void thumbOf(p.src).then((u) => u && (img.src = u));
          pic.append(img);
        }
        const caption = textInput(p.caption ?? "", "Sub-caption (optional)");
        caption.addEventListener("input", () => {
          p.caption = caption.value;
          schedulePreview();
        });
        card.append(head, pic, caption);
        card.addEventListener("dragstart", (e) => {
          dragFrom = i;
          e.dataTransfer?.setData("text/plain", String(i));
          card.classList.add("dragging");
        });
        card.addEventListener("dragend", () => card.classList.remove("dragging"));
        card.addEventListener("dragover", (e) => e.preventDefault());
        card.addEventListener("drop", (e) => {
          e.preventDefault();
          if (dragFrom < 0 || dragFrom === i) return;
          const [moved] = state.panels.splice(dragFrom, 1);
          state.panels.splice(i, 0, moved);
          dragFrom = -1;
          draw();
        });
        return card;
      }),
    );
    if (!state.panels.length) grid.append(Object.assign(document.createElement("p"), { className: "modal-note", textContent: "No panels yet: click pictures on the left." }));
    ok.disabled = !state.panels.length;
    schedulePreview();
  }
  function move(i: number, by: number) {
    const j = i + by;
    if (j < 0 || j >= state.panels.length) return;
    [state.panels[i], state.panels[j]] = [state.panels[j], state.panels[i]];
    draw();
  }

  // The live preview: the panels typeset as they will be in the document.
  let timer = 0;
  let seq = 0;
  function schedulePreview() {
    window.clearTimeout(timer);
    timer = window.setTimeout(async () => {
      const mine = ++seq;
      if (!state.panels.length) {
        preview.replaceChildren();
        return;
      }
      try {
        const svg = await invoke<string>("figure_preview", { figure: { type: "figure", attrs: { src: "", width: existing?.attrs.width ?? "100%", panels: JSON.stringify(state) } } });
        if (mine !== seq) return;
        const img = document.createElement("img");
        img.src = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
        img.onload = () => URL.revokeObjectURL(img.src);
        preview.replaceChildren(img);
      } catch (e) {
        if (mine === seq) preview.textContent = String(e);
      }
    }, 250);
  }

  const ok = button(existing ? "Save" : "Insert", () => {
    read();
    const json = JSON.stringify(state);
    d.close();
    if (existing && opts.pos !== undefined) {
      const now = editor.state.doc.nodeAt(opts.pos);
      if (now?.type.name === "figure") editor.view.dispatch(editor.state.tr.setNodeMarkup(opts.pos, undefined, { ...now.attrs, panels: json, src: "", drawing: "" }));
    } else {
      editor.chain().focus().insertFigure({ src: "", label: `fig:panels-${Date.now().toString(36)}`, panels: json }).run();
      opts.status("Figure panels inserted. Write the figure's caption in the box.");
    }
  }, true);
  d.buttons.append(button("Cancel", d.close), ok);
  draw();
}
