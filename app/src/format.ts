// Font, size, colour and highlight for selected text (Home → Font), as in
// Word. They are marks on the text; the document's own font and size are
// set in the styles (Home → Edit styles). In the PDF they become Typst's
// #text(font:, size:, fill:) and #highlight(fill:).

import { mod } from "./platform";
import { Mark, mergeAttributes, type Editor } from "@tiptap/core";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    textFormat: {
      /** Sets font, size or colour on the selection (null removes it). */
      setTextStyle: (attrs: Partial<{ font: string | null; size: number | null; color: string | null }>) => ReturnType;
      setHighlight: (color: string | null) => ReturnType;
    };
  }
}

const css = (attrs: Record<string, unknown>) =>
  [
    attrs.font ? `font-family: "${String(attrs.font).replace(/"/g, "")}", var(--doc-font)` : "",
    attrs.size ? `font-size: ${Number(attrs.size) / 11}em` : "",
    attrs.color ? `color: ${attrs.color}` : "",
  ]
    .filter(Boolean)
    .join("; ");

export const TextStyle = Mark.create({
  name: "textStyle",
  priority: 90,
  addAttributes() {
    return {
      font: { default: null, parseHTML: (el) => el.getAttribute("data-font"), renderHTML: () => ({}) },
      size: {
        default: null,
        parseHTML: (el) => {
          const v = Number(el.getAttribute("data-size"));
          return v > 0 ? v : null;
        },
        renderHTML: () => ({}),
      },
      color: { default: null, parseHTML: (el) => el.getAttribute("data-color"), renderHTML: () => ({}) },
    };
  },
  // Only our own spans: pasted web or Word styles do not come along.
  parseHTML: () => [{ tag: "span[data-ts]" }],
  renderHTML: ({ mark, HTMLAttributes }) => [
    "span",
    mergeAttributes(HTMLAttributes, {
      "data-ts": "",
      "data-font": mark.attrs.font ?? undefined,
      "data-size": mark.attrs.size ?? undefined,
      "data-color": mark.attrs.color ?? undefined,
      style: css(mark.attrs),
    }),
    0,
  ],
  addCommands() {
    return {
      setTextStyle:
        (attrs) =>
        ({ state, tr, dispatch }) => {
          const type = state.schema.marks.textStyle;
          const merge = (old: Record<string, unknown> | undefined) => {
            const next = { font: null, size: null, color: null, ...(old ?? {}), ...attrs };
            return next.font || next.size || next.color ? type.create(next) : null;
          };
          const { from, to, empty } = state.selection;
          if (empty) {
            // Applies to what is typed next.
            const marks = state.storedMarks ?? state.selection.$from.marks();
            const mark = merge(marks.find((m) => m.type === type)?.attrs);
            const rest = marks.filter((m) => m.type !== type);
            if (dispatch) tr.setStoredMarks(mark ? [...rest, mark] : rest);
            return true;
          }
          // Each piece of text keeps its other settings (the font stays when the colour changes).
          if (dispatch)
            state.doc.nodesBetween(from, to, (node, pos) => {
              if (!node.isText) return;
              const a = Math.max(from, pos);
              const b = Math.min(to, pos + node.nodeSize);
              const mark = merge(node.marks.find((m) => m.type === type)?.attrs);
              tr.removeMark(a, b, type);
              if (mark) tr.addMark(a, b, mark);
            });
          return true;
        },
      setHighlight:
        (color) =>
        ({ chain }) =>
          color ? chain().setMark("highlight", { color }).run() : chain().unsetMark("highlight").run(),
    };
  },
});

export const Highlight = Mark.create({
  name: "highlight",
  addAttributes() {
    return { color: { default: "#fff1a8", parseHTML: (el) => el.getAttribute("data-color"), renderHTML: () => ({}) } };
  },
  parseHTML: () => [{ tag: "mark[data-color]" }],
  renderHTML: ({ mark, HTMLAttributes }) => [
    "mark",
    mergeAttributes(HTMLAttributes, { "data-color": mark.attrs.color, style: `background: ${mark.attrs.color}; color: inherit` }),
    0,
  ],
});

// ---- The Home → Font controls ----

const SIZES = [8, 9, 10, 10.5, 11, 12, 14, 16, 18, 20, 24, 28, 32, 36, 48, 60, 72];

/** Text colours: greys, the theme browns, and standard colours. */
const TEXT_COLORS = [
  ["#000000", "Black"], ["#3d3d3d", "Dark grey"], ["#6b6b6b", "Grey"], ["#9a9a9a", "Light grey"], ["#c8c8c8", "Silver"],
  ["#4e433b", "Dark brown"], ["#6b5e55", "Brown"], ["#8a7a6c", "Taupe"], ["#a89887", "Sand"], ["#c9bcae", "Beige"],
  ["#b3261e", "Red"], ["#c75b12", "Orange"], ["#a17a00", "Mustard"], ["#2e7d32", "Green"], ["#00796b", "Teal"],
  ["#1565c0", "Blue"], ["#283593", "Navy"], ["#6a1b9a", "Purple"], ["#ad1457", "Magenta"], ["#5d4037", "Chestnut"],
] as const;
const HIGHLIGHTS = [
  ["#fff59d", "Yellow"], ["#c8e6c9", "Green"], ["#b2ebf2", "Cyan"], ["#bbdefb", "Blue"], ["#e1bee7", "Purple"],
  ["#f8bbd0", "Pink"], ["#ffcdd2", "Red"], ["#ffe0b2", "Orange"], ["#eeeeee", "Grey"], ["#ece6e0", "Beige"],
] as const;

let fontList: () => string[] = () => [];
let defaults: () => { font: string; size: number } = () => ({ font: "New Computer Modern", size: 11 });

function recentFonts(): string[] {
  try {
    return JSON.parse(localStorage.getItem("scrift-recent-fonts") || "[]");
  } catch {
    return [];
  }
}
function rememberFont(f: string) {
  try {
    const list = [f, ...recentFonts().filter((x) => x !== f)].slice(0, 6);
    localStorage.setItem("scrift-recent-fonts", JSON.stringify(list));
  } catch {}
}

/** A small floating panel under `anchor`; closes on outside click or Esc. */
export function popover(anchor: HTMLElement, className: string) {
  document.querySelectorAll(".fmt-pop").forEach((p) => p.remove());
  const pop = document.createElement("div");
  pop.className = `fmt-pop ${className}`;
  const r = anchor.getBoundingClientRect();
  pop.style.left = `${Math.min(r.left, window.innerWidth - 300)}px`;
  pop.style.top = `${r.bottom + 4}px`;
  document.body.append(pop);
  const close = () => {
    pop.remove();
    document.removeEventListener("mousedown", outside, true);
    document.removeEventListener("keydown", esc, true);
  };
  const outside = (e: MouseEvent) => {
    if (!pop.contains(e.target as Node) && !anchor.contains(e.target as Node)) close();
  };
  const esc = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      close();
    }
  };
  document.addEventListener("mousedown", outside, true);
  document.addEventListener("keydown", esc, true);
  return { pop, close };
}

function swatches(colors: readonly (readonly [string, string])[], pick: (c: string) => void) {
  const grid = document.createElement("div");
  grid.className = "fmt-swatches";
  for (const [c, name] of colors) {
    const b = Object.assign(document.createElement("button"), { title: name, className: "fmt-swatch" });
    b.style.background = c;
    b.onmousedown = (e) => e.preventDefault();
    b.onclick = () => pick(c);
    grid.append(b);
  }
  return grid;
}

/** Soft fill colours for table cells, header rows and stripes. */
export const FILL_COLORS = [
  ["#f2f2f2", "Light grey"], ["#e0e0e0", "Grey"], ["#ece6e0", "Beige"], ["#fff8e1", "Cream"], ["#fff59d", "Yellow"],
  ["#e3f2fd", "Light blue"], ["#bbdefb", "Blue"], ["#e8f5e9", "Light green"], ["#c8e6c9", "Green"], ["#fce4ec", "Pink"],
  ["#4e433b", "Dark brown"], ["#1f3a5f", "Navy"], ["#2e5e3e", "Dark green"], ["#7a1f1f", "Dark red"], ["#000000", "Black"],
] as const;

/** A palette under `anchor`: a "none" choice, swatches and any colour. `pick(null)` is "none". */
export function colorPicker(
  anchor: HTMLElement,
  opts: { none: string; colors: readonly (readonly [string, string])[]; current?: string; pick: (c: string | null) => void },
) {
  const { pop, close } = popover(anchor, "fmt-colors");
  const none = Object.assign(document.createElement("button"), { className: "fmt-auto", textContent: opts.none });
  none.onmousedown = (e) => e.preventDefault();
  none.onclick = () => {
    close();
    opts.pick(null);
  };
  const pick = (c: string) => {
    close();
    opts.pick(c);
  };
  pop.append(none, swatches(opts.colors, pick));
  const more = document.createElement("label");
  more.className = "fmt-more";
  more.textContent = "More colours";
  const input = Object.assign(document.createElement("input"), { type: "color", value: opts.current || "#000000" });
  input.onchange = () => pick(input.value);
  more.append(input);
  pop.append(more);
  return pop;
}

export function setupFormatting(editor: Editor, opts: { fonts: () => string[]; defaults: () => { font: string; size: number } }) {
  fontList = opts.fonts;
  defaults = opts.defaults;
  const fontInput = document.querySelector<HTMLInputElement>("#font-name")!;
  const sizeInput = document.querySelector<HTMLInputElement>("#font-size")!;
  const colorBtn = document.querySelector<HTMLButtonElement>("#btn-color")!;
  const colorMore = document.querySelector<HTMLButtonElement>("#btn-color-more")!;
  const hlBtn = document.querySelector<HTMLButtonElement>("#btn-highlight")!;
  const hlMore = document.querySelector<HTMLButtonElement>("#btn-highlight-more")!;
  let lastColor = "#b3261e";
  let lastHighlight = "#fff59d";

  const applyFont = (font: string | null) => {
    editor.chain().focus().setTextStyle({ font }).run();
    if (font) rememberFont(font);
  };
  const applySize = (size: number | null) => editor.chain().focus().setTextStyle({ size }).run();

  // Font: type to search; the list shows each font in its own face.
  const openFonts = () => {
    const { pop, close } = popover(fontInput, "fmt-fonts");
    const query = fontInput.value.trim().toLowerCase();
    const all = fontList();
    const recent = recentFonts().filter((f) => all.includes(f));
    const add = (label: string, names: string[]) => {
      if (!names.length) return;
      pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: label }));
      for (const n of names.slice(0, 200)) {
        const b = Object.assign(document.createElement("button"), { className: "fmt-font", textContent: n, title: n });
        b.style.fontFamily = `"${n}"`;
        b.onmousedown = (e) => e.preventDefault();
        b.onclick = () => {
          close();
          applyFont(n);
        };
        pop.append(b);
      }
    };
    const def = Object.assign(document.createElement("button"), { className: "fmt-font fmt-default", textContent: `Document font (${defaults().font})` });
    def.onmousedown = (e) => e.preventDefault();
    def.onclick = () => {
      close();
      applyFont(null);
    };
    pop.append(def);
    const hits = all.filter((f) => f.toLowerCase().includes(query));
    if (!query) add("Recently used", recent);
    add(query ? `Fonts matching “${fontInput.value}”` : "All fonts", hits);
    if (!hits.length) pop.append(Object.assign(document.createElement("p"), { className: "fmt-none", textContent: "No font matches." }));
    return { pop, close, hits };
  };
  let fontPop: ReturnType<typeof openFonts> | null = null;
  // On click the box empties (the current font shows greyed), so typing
  // always searches instead of editing the old name.
  fontInput.addEventListener("focus", () => {
    fontInput.placeholder = fontInput.dataset.current ?? "";
    fontInput.value = "";
    fontPop = openFonts();
  });
  fontInput.addEventListener("input", () => {
    fontPop?.close();
    fontPop = openFonts();
  });
  fontInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      const first = fontPop?.hits[0];
      fontPop?.close();
      if (first) applyFont(first);
      else editor.commands.focus();
    } else if (e.key === "Escape") {
      fontPop?.close();
      editor.commands.focus();
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      fontPop?.pop.querySelector<HTMLButtonElement>(".fmt-font:not(.fmt-default)")?.focus();
    }
  });
  fontInput.addEventListener("blur", () => window.setTimeout(() => !document.activeElement?.closest(".fmt-pop") && update(), 150));

  // Size: any value, or pick from the usual sizes.
  const openSizes = () => {
    const { pop, close } = popover(sizeInput, "fmt-sizes");
    for (const sz of SIZES) {
      const b = Object.assign(document.createElement("button"), { className: "fmt-size", textContent: String(sz) });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        close();
        applySize(sz);
      };
      pop.append(b);
    }
    return close;
  };
  let closeSizes: (() => void) | null = null;
  sizeInput.addEventListener("focus", () => {
    window.setTimeout(() => sizeInput.select(), 0);
    closeSizes = openSizes();
  });
  sizeInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      closeSizes?.();
      const v = parseFloat(sizeInput.value.replace(",", "."));
      if (v >= 4 && v <= 96) applySize(Math.round(v * 2) / 2);
      else editor.commands.focus();
    } else if (e.key === "Escape") {
      closeSizes?.();
      editor.commands.focus();
    }
  });
  sizeInput.addEventListener("blur", () => window.setTimeout(() => update(), 150));

  // Ctrl+Shift+> and Ctrl+Shift+< step through the sizes, as in Word. Where
  // < and > share a key (Danish, German), Shift always gives >, so there
  // Ctrl+< makes the text smaller, as in Word too.
  document.addEventListener("keydown", (e) => {
    if (e.altKey || !(mod(e) && (e.shiftKey || (e.code === "IntlBackslash" && e.key === "<"))) || !(e.key === ">" || e.key === "<" || e.code === "Period" || e.code === "Comma")) return;
    if (!editor.isFocused) return;
    e.preventDefault();
    const now = current().size;
    const up = e.key === ">" || e.code === "Period";
    const next = up ? SIZES.find((s) => s > now) ?? 96 : [...SIZES].reverse().find((s) => s < now) ?? 6;
    applySize(next === defaults().size ? null : next);
  });

  // Colours.
  const colorPanel = (anchor: HTMLElement, kind: "text" | "highlight") =>
    colorPicker(anchor, {
      none: kind === "text" ? "Automatic (black)" : "No highlight",
      colors: kind === "text" ? TEXT_COLORS : HIGHLIGHTS,
      current: kind === "text" ? lastColor : lastHighlight,
      pick: (c) => {
        if (kind === "text") {
          if (c) lastColor = c;
          editor.chain().focus().setTextStyle({ color: c }).run();
        } else {
          if (c) lastHighlight = c;
          editor.chain().focus().setHighlight(c).run();
        }
        paintButtons();
      },
    });
  const paintButtons = () => {
    colorBtn.style.setProperty("--swatch", lastColor);
    hlBtn.style.setProperty("--swatch", lastHighlight);
  };
  paintButtons();
  for (const b of [colorBtn, hlBtn, colorMore, hlMore]) b.addEventListener("mousedown", (e) => e.preventDefault());
  colorBtn.onclick = () => editor.chain().focus().setTextStyle({ color: lastColor }).run();
  hlBtn.onclick = () => editor.chain().focus().setHighlight(lastHighlight).run();
  colorMore.onclick = () => colorPanel(colorBtn, "text");
  hlMore.onclick = () => colorPanel(hlBtn, "highlight");

  const current = () => {
    const attrs = editor.getAttributes("textStyle");
    return { font: (attrs.font as string) || defaults().font, size: (attrs.size as number) || defaults().size };
  };
  /** Shows the font and size at the cursor. */
  const update = () => {
    if (document.activeElement === fontInput || document.activeElement === sizeInput) return;
    const c = current();
    fontInput.value = c.font;
    fontInput.dataset.current = c.font;
    fontInput.style.fontFamily = `"${c.font}", "Segoe UI", sans-serif`;
    sizeInput.value = String(c.size);
  };
  // Once per screen frame (a transaction also follows each selection change).
  let queued = false;
  const later = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      update();
    });
  };
  editor.on("transaction", later);
  return { update };
}
