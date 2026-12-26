// Document building blocks beyond the standard ones: title, figure,
// page break, raw Typst code, and Word-style keyboard shortcuts.
// Each node's name matches what the Rust converter (core/src/convert.rs)
// understands.

import { Extension, Node, mergeAttributes } from "@tiptap/core";
import { NodeSelection, TextSelection } from "@tiptap/pm/state";
import { drawingPicture, openDrawingEditor, parseDrawing } from "./drawing";
import { FIGURE_WIDTHS, OTHER, fillWidths, sizeDialog } from "./sizes";
import { openQuickTool, quickButton } from "./quick";
import { inMenu } from "./ui";
import { freeLabel, labelsIn } from "./references";
// Brings the heading and paragraph commands into the type definitions.
import type {} from "@tiptap/extension-heading";
import type {} from "@tiptap/extension-paragraph";
import { placeBelow } from "./below";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    scrift: {
      setTitle: () => ReturnType;
      insertPageBreak: () => ReturnType;
      insertTypstBlock: () => ReturnType;
      insertFigure: (attrs: { src: string; label: string; drawing?: string; panels?: string }) => ReturnType;
    };
  }
}

/** The document title, shown large and centred, and used as PDF metadata. */
export const Title = Node.create({
  name: "title",
  group: "block",
  content: "inline*",
  defining: true,
  // Before the heading rule, which takes every <h1>.
  parseHTML: () => [{ tag: "h1.doc-title", priority: 60 }],
  renderHTML: ({ HTMLAttributes }) => ["h1", mergeAttributes(HTMLAttributes, { class: "doc-title" }), 0],
  addCommands() {
    return { setTitle: () => ({ commands }) => commands.setNode(this.name) };
  },
});

/** Forces a new page in the PDF. */
export const PageBreak = Node.create({
  name: "pageBreak",
  group: "block",
  atom: true,
  selectable: true,
  parseHTML: () => [{ tag: "div.page-break" }],
  renderHTML: () => ["div", { class: "page-break", contenteditable: "false" }],
  addCommands() {
    return {
      insertPageBreak:
        () =>
        ({ chain }) =>
          chain().command(placeBelow).insertContent([{ type: this.name }, { type: "paragraph" }]).run(),
    };
  },
  addKeyboardShortcuts() {
    return { "Mod-Enter": () => this.editor.commands.insertPageBreak() };
  },
});

/** An escape hatch: raw Typst code passed through unchanged. */
export const TypstBlock = Node.create({
  name: "typstBlock",
  group: "block",
  content: "text*",
  marks: "",
  code: true,
  defining: true,
  parseHTML: () => [{ tag: "pre.typst-block", preserveWhitespace: "full" }],
  renderHTML: ({ HTMLAttributes }) => [
    "pre",
    mergeAttributes(HTMLAttributes, { class: "typst-block", "data-label": "Typst code" }),
    ["code", 0],
  ],
  addCommands() {
    return {
      insertTypstBlock:
        () =>
        ({ chain }) =>
          chain().command(placeBelow).insertContent({ type: this.name }).run(),
    };
  },
  addKeyboardShortcuts() {
    return {
      // Tab indents inside code instead of leaving the editor.
      Tab: () => (this.editor.isActive(this.name) ? this.editor.commands.insertContent("  ") : false),
    };
  },
});

/**
 * LaTeX that Scrift could not convert (a TikZ drawing, an algorithm), kept
 * at its place by the import. It is not printed or exported.
 */
export const LatexCode = Node.create({
  name: "latexCode",
  group: "block",
  content: "text*",
  marks: "",
  code: true,
  defining: true,
  addAttributes: () => ({
    kind: {
      default: "code",
      parseHTML: (el) => el.getAttribute("data-kind") ?? "code",
      renderHTML: (attrs) => ({ "data-kind": attrs.kind }),
    },
  }),
  parseHTML: () => [{ tag: "pre.latex-code", preserveWhitespace: "full" }],
  renderHTML: ({ HTMLAttributes, node }) => [
    "pre",
    mergeAttributes(HTMLAttributes, {
      class: "latex-code",
      "data-label": `LaTeX ${node.attrs.kind}, not printed. Delete it when you have replaced it.`,
    }),
    ["code", 0],
  ],
});

/** Loads a thumbnail image URL for a figure's file (set by the app). */
let thumbnailLoader: (src: string) => Promise<string | null> = async () => null;
export function setThumbnailLoader(fn: (src: string) => Promise<string | null>) {
  thumbnailLoader = fn;
}

/** A thumbnail image URL for a file in the document (null if it can't be shown). */
export function loadThumbnail(src: string) {
  return thumbnailLoader(src);
}

/** Asks every figure card to reload its thumbnail (after files change). */
export function refreshFigureThumbnails() {
  document.dispatchEvent(new Event("scrift:thumbnails"));
}

/** A drawing's own size: full width, but never larger than it was drawn. */
const AS_DRAWN = "as-drawn";
const PLACEMENTS: [string, string][] = [
  ["here", "In the text"],
  ["top", "Top of page"],
  ["bottom", "Bottom of page"],
];

function selectBox(options: [string, string][], value: string, title: string) {
  const sel = document.createElement("select");
  sel.title = title;
  for (const [v, label] of options) sel.append(new Option(label, v, false, v === value));
  return sel;
}

/**
 * A figure: a file from the document's assets folder plus an editable
 * caption, shown as a card with a thumbnail and layout controls. The
 * typeset figure is shown in the preview pane.
 */
export const Figure = Node.create({
  name: "figure",
  group: "block",
  content: "inline*",
  draggable: true,
  isolating: true,
  addAttributes() {
    return {
      src: { default: "" },
      width: { default: "100%" },
      placement: { default: "here" },
      label: { default: "" },
      // "yes": a drawing may be made larger than it was drawn to fill its width.
      enlarge: { default: "" },
      // A drawing made in Scrift (JSON, see drawing.ts); then src is empty.
      drawing: { default: "" },
      // Several panels in one figure (JSON, see panels.ts); then src is empty.
      panels: { default: "" },
    };
  },
  parseHTML: () => [{ tag: "figure[data-src]" }],
  renderHTML: ({ node, HTMLAttributes }) => [
    "figure",
    mergeAttributes(HTMLAttributes, { "data-src": node.attrs.src, class: "figure-card" }),
    ["figcaption", 0],
  ],
  addNodeView() {
    return ({ node, getPos, editor }) => {
      let current = node;
      let thumbUrl: string | null = null;

      const dom = document.createElement("figure");
      dom.className = "figure-card";
      const header = document.createElement("div");
      header.className = "figure-header";
      header.contentEditable = "false";

      const thumb = document.createElement("div");
      thumb.className = "figure-thumb";
      const title = document.createElement("span");
      title.className = "figure-title";
      const width = selectBox([], "", "Figure width");
      const placement = selectBox(PLACEMENTS, node.attrs.placement, "Where the figure goes on the page");
      const edit = Object.assign(document.createElement("button"), { className: "small figure-edit", textContent: "Edit drawing", title: "Open the drawing to change it (or double-click it)" });
      // A picture's quick button: the image library, with this picture picked out.
      const inLibrary = quickButton("Image library", "Show this picture in the image library (update, replace, crop, rename)", () =>
        openQuickTool({ tool: "imageLibrary", src: current.attrs.src }),
      );
      const at = () => (typeof getPos === "function" ? getPos() : undefined);
      const editPanels = quickButton("Edit panels", "Open the figure panel composer: add, remove and arrange the panels (or double-click them)", () => {
        const pos = at();
        if (pos !== undefined) openQuickTool({ tool: "panels", pos });
      });
      const saveAs = quickButton("Save figure as", "Save this figure as its own file: PDF, SVG, PNG or TIFF", () => {
        const pos = at();
        if (pos !== undefined) openQuickTool({ tool: "saveFigure", pos });
      });
      // The two menus stay together when the row is too narrow for everything.
      const menus = Object.assign(document.createElement("span"), { className: "figure-menus" });
      menus.append(width, placement);
      header.append(thumb, title, edit, editPanels, inLibrary, saveAs, menus);
      // A drawing is shown in the text as it is drawn.
      const picture = document.createElement("div");
      picture.className = "figure-drawing";
      picture.contentEditable = "false";
      const editDrawing = () => {
        if (current.attrs.panels) {
          const pos = at();
          if (pos !== undefined) openQuickTool({ tool: "panels", pos });
          return;
        }
        openDrawingEditor(current.attrs.drawing, (json) => setAttr("drawing", json));
      };
      edit.addEventListener("click", editDrawing);
      picture.addEventListener("dblclick", editDrawing);
      picture.addEventListener("mousedown", (e) => {
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos === undefined) return;
        e.preventDefault();
        editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, pos)));
      });

      const setAttrs = (attrs: Record<string, string>) => {
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos === undefined) return;
        editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, { ...current.attrs, ...attrs }));
      };
      const setAttr = (name: string, value: string) => setAttrs({ [name]: value });
      const isDrawing = () => !!current.attrs.drawing && !current.attrs.panels;
      // A width picked for a drawing is the width it gets, also when that is
      // larger than it was drawn.
      const setWidth = (value: string) => setAttrs({ width: value, enlarge: isDrawing() ? "yes" : "" });
      const showWidth = () => {
        const { width: w, enlarge } = current.attrs;
        const asDrawn = isDrawing() && w === "100%" && enlarge !== "yes";
        fillWidths(width, isDrawing() ? [[AS_DRAWN, "As drawn"], ...FIGURE_WIDTHS] : FIGURE_WIDTHS, asDrawn ? AS_DRAWN : w);
      };
      width.addEventListener("change", () => {
        const value = width.value;
        if (value === AS_DRAWN) return setAttrs({ width: "100%", enlarge: "" });
        if (value !== OTHER) return setWidth(value);
        showWidth();
        const note = "A figure wider than the text is made to fit.";
        sizeDialog(isDrawing() ? "Drawing size" : "Figure size", current.attrs.width, note, setWidth);
      });
      placement.addEventListener("change", () => setAttr("placement", placement.value));
      // Keep clicks on the controls from moving the text cursor.
      for (const el of [width, placement, edit]) el.addEventListener("mousedown", (e) => e.stopPropagation());
      // Clicking the bar selects the whole figure, as clicking an image in
      // Word does: then it can be cut, copied, deleted or dragged.
      header.addEventListener("mousedown", (e) => {
        if (inMenu(e.target) || e.target instanceof HTMLButtonElement) return;
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos === undefined) return;
        e.preventDefault();
        editor.view.focus();
        editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, pos)));
      });

      const loadThumb = async () => {
        if (current.attrs.panels) {
          shownPanels = current.attrs.panels;
          return showPanels(current.attrs.panels);
        }
        if (current.attrs.drawing) return thumb.replaceChildren();
        const url = await thumbnailLoader(current.attrs.src);
        if (thumbUrl) URL.revokeObjectURL(thumbUrl);
        thumbUrl = url;
        thumb.replaceChildren();
        if (url) {
          const img = document.createElement("img");
          img.src = url;
          img.alt = "";
          thumb.append(img);
        }
      };
      let shownDrawing = "";
      let shownPanels = "";
      const panelUrls: string[] = [];
      const showPanels = async (json: string) => {
        let p: { columns?: number; panels?: { src: string; drawing?: string; span?: number }[] } = {};
        try {
          p = JSON.parse(json);
        } catch {
          /* shown empty */
        }
        const cols = Math.min(Math.max(Number(p.columns) || 2, 1), 6);
        const grid = document.createElement("div");
        grid.className = "figure-panels";
        grid.style.gridTemplateColumns = `repeat(${cols}, minmax(0, 1fr))`;
        panelUrls.splice(0).forEach((u) => URL.revokeObjectURL(u));
        for (const item of p.panels ?? []) {
          const cell = document.createElement("div");
          cell.style.gridColumn = `span ${Math.min(item.span ?? 1, cols)}`;
          if (item.drawing) {
            const d = parseDrawing(item.drawing);
            if (d) cell.append(drawingPicture(d));
          } else if (item.src) {
            const url = await thumbnailLoader(item.src);
            if (url) {
              panelUrls.push(url);
              cell.append(Object.assign(document.createElement("img"), { src: url, alt: "" }));
            }
          }
          grid.append(cell);
        }
        if (json !== shownPanels) return;
        picture.replaceChildren(grid);
        show(current);
      };
      const caption = document.createElement("figcaption");
      const show = (n: typeof node) => {
        const panelled = !!n.attrs.panels;
        const drawn = !!n.attrs.drawing && !panelled;
        edit.hidden = !drawn;
        editPanels.hidden = !panelled;
        inLibrary.hidden = drawn || panelled || !n.attrs.src;
        thumb.hidden = drawn || panelled;
        picture.hidden = !drawn && !panelled;
        dom.classList.toggle("is-drawing", drawn || panelled);
        if (drawn && n.attrs.drawing !== shownDrawing) {
          shownDrawing = n.attrs.drawing;
          shownPanels = "";
          const d = parseDrawing(n.attrs.drawing);
          picture.replaceChildren(...(d ? [drawingPicture(d)] : []));
        }
        if (panelled && n.attrs.panels !== shownPanels) {
          shownPanels = n.attrs.panels;
          shownDrawing = "";
          void showPanels(n.attrs.panels);
        }
        title.textContent = panelled ? "Figure panels" : drawn ? "Drawing" : (n.attrs.src.split("/").pop() ?? n.attrs.src);
        title.title = panelled
          ? "Several panels in one figure. Double-click them or press Edit panels to change them."
          : drawn
            ? "A drawing. Double-click it or press Edit drawing to change it."
            : `${n.attrs.src}. The typeset figure is shown in the preview.`;
        // The caption's language (language.ts).
        if (n.attrs.lang) dom.dataset.lang = n.attrs.lang;
        else delete dom.dataset.lang;
        caption.lang = n.attrs.lang ?? "";
        showWidth();
        // Drawings and panels are shown about as wide as on the page.
        const shown = parseFloat(n.attrs.width) || 100;
        const room = n.attrs.width.endsWith("cm") ? `${shown}cm` : `${shown}%`;
        const art = picture.firstElementChild as HTMLElement | SVGElement | null;
        if (panelled && art) art.style.width = `min(100%, ${room})`;
        if (drawn && art) {
          const own = parseDrawing(n.attrs.drawing)?.w ?? 0;
          art.style.width = n.attrs.enlarge === "yes" ? `min(100%, ${room})` : `min(100%, ${room}, ${Math.round(own * 1.333)}px)`;
        }
        if (placement.value !== n.attrs.placement) placement.value = n.attrs.placement;
      };
      show(node);
      void loadThumb();
      document.addEventListener("scrift:thumbnails", loadThumb);

      dom.append(header, picture, caption);
      return {
        dom,
        contentDOM: caption,
        update: (updated) => {
          if (updated.type.name !== "figure") return false;
          const srcChanged = updated.attrs.src !== current.attrs.src || !!updated.attrs.drawing !== !!current.attrs.drawing || !!updated.attrs.panels !== !!current.attrs.panels;
          current = updated;
          show(updated);
          if (srcChanged) void loadThumb();
          return true;
        },
        // The editor leaves the controls and clicks on the bar to the
        // figure (dragging the figure is still handled by the editor).
        stopEvent: (e) =>
          inMenu(e.target) ||
          e.target instanceof HTMLButtonElement ||
          (picture.contains(e.target as globalThis.Node) && e.type !== "dragstart") ||
          (header.contains(e.target as globalThis.Node) && (e.type === "mousedown" || e.type === "mouseup" || e.type === "click")),
        // The card sets the caption's language itself. Read as an edit, that
        // made the editor build the figure again, which loaded its pictures
        // and set the language again, without end.
        ignoreMutation: (m) => !caption.contains(m.target) || (m.type === "attributes" && m.target === caption),
        destroy: () => {
          document.removeEventListener("scrift:thumbnails", loadThumb);
          if (thumbUrl) URL.revokeObjectURL(thumbUrl);
          panelUrls.forEach((u) => URL.revokeObjectURL(u));
        },
      };
    };
  },
  addCommands() {
    return {
      insertFigure:
        (given) =>
        ({ chain, state }) => {
          // The same picture can be in the document more than once.
          const attrs = { ...given, label: freeLabel(given.label, labelsIn(state.doc)) };
          return chain()
            .command(placeBelow)
            .insertContent([{ type: this.name, attrs }, { type: "paragraph" }])
            // Put the cursor in the new figure's caption, ready to type.
            .command(({ tr }) => {
              let captionPos = -1;
              const cursor = tr.selection.from;
              tr.doc.descendants((node, pos) => {
                if (node.type.name !== this.name) return;
                if (node.attrs.src !== attrs.src || node.attrs.label !== attrs.label) return;
                // The figure just inserted is the matching one closest to the cursor.
                if (captionPos < 0 || Math.abs(pos - cursor) < Math.abs(captionPos - cursor)) {
                  captionPos = pos + 1;
                }
              });
              if (captionPos >= 0) tr.setSelection(TextSelection.create(tr.doc, captionPos));
              return true;
            })
            .run();
        },
    };
  },
});

/**
 * Word-like shortcuts. Ctrl+Alt combinations are avoided because on Danish
 * and many other keyboards Ctrl+Alt is AltGr, which types @, $, { and so on.
 */
export const WordShortcuts = Extension.create({
  name: "wordShortcuts",
  // Lowest priority: lists, tables and code blocks handle Tab first.
  priority: 10,
  addKeyboardShortcuts() {
    const heading = (level: 1 | 2 | 3 | 4) => () => this.editor.commands.setHeading({ level });
    return {
      "Mod-0": () => this.editor.commands.setParagraph(),
      "Mod-1": heading(1),
      "Mod-2": heading(2),
      "Mod-3": heading(3),
      "Mod-4": heading(4),
      // Tab is handled by lists, tables and code blocks first. Anywhere
      // else, as in Word, it indents the first line of the paragraph and
      // Shift+Tab takes the indent out (never moving focus to the toolbar).
      Tab: () => {
        this.editor.commands.setFirstLineIndent(true);
        return true;
      },
      "Shift-Tab": () => {
        this.editor.commands.setFirstLineIndent(false);
        return true;
      },
    };
  },
});

/**
 * Bullet shape and numbering style per list (Home → Paragraph). Saved on
 * the list and used by the PDF; shown in the editor with CSS.
 */
export const ListStyles = Extension.create({
  name: "listStyles",
  addGlobalAttributes() {
    return [
      {
        types: ["bulletList"],
        attributes: {
          marker: {
            default: null,
            parseHTML: (el) => el.getAttribute("data-marker"),
            renderHTML: (attrs) => (attrs.marker ? { "data-marker": attrs.marker } : {}),
          },
        },
      },
      {
        types: ["orderedList"],
        attributes: {
          numbering: {
            default: null,
            parseHTML: (el) => el.getAttribute("data-numbering"),
            renderHTML: (attrs) => (attrs.numbering ? { "data-numbering": attrs.numbering } : {}),
          },
        },
      },
    ];
  },
});

/**
 * A footnote: a small number in the text; its words live in the node and
 * are edited in a dialog (Insert → Footnote, or click the number). Typst
 * prints it at the foot of the page; the Word copy gets a real footnote.
 */
export const Footnote = Node.create({
  name: "footnote",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { text: { default: "", rendered: false } };
  },
  parseHTML() {
    // Before the superscript rule, which takes every <sup>: a copied footnote
    // would be lost.
    return [{ tag: "sup[data-footnote]", priority: 60, getAttrs: (el) => ({ text: (el as HTMLElement).getAttribute("data-footnote") ?? "" }) }];
  },
  renderHTML({ node, HTMLAttributes }) {
    return ["sup", mergeAttributes(HTMLAttributes, { "data-footnote": node.attrs.text, class: "footnote", title: node.attrs.text || "Empty footnote" })];
  },
  renderText: () => "",
});
