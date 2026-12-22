// Home → Paragraph: alignment, line spacing, space before and after, and
// first-line indent for the paragraphs in the selection, as in Word. They
// are attributes on the paragraph (or heading); left empty, the paragraph
// follows its style (Home → Edit styles).

import { Extension, type Editor } from "@tiptap/core";
import { popover } from "./format";

export type ParagraphFormat = {
  textAlign: string | null;
  lineHeight: number | null;
  spaceBefore: number | null;
  spaceAfter: number | null;
  indent: boolean | null;
};

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    paragraphFormat: {
      /** Sets paragraph settings on every paragraph and heading in the selection (null: as the style). */
      setParagraphFormat: (attrs: Partial<ParagraphFormat>) => ReturnType;
      /** Tab / Shift+Tab: indents the first line of the paragraphs in the selection, or takes it out. */
      setFirstLineIndent: (on: boolean) => ReturnType;
    };
  }
}

const TYPES = ["paragraph", "heading"];
const ALIGNS = ["left", "center", "right", "justify"];

export const ParagraphFormatting = Extension.create({
  name: "paragraphFormat",
  addGlobalAttributes() {
    const num = (name: string) => ({
      default: null,
      parseHTML: (el: HTMLElement) => {
        const v = Number(el.getAttribute(`data-${name}`));
        return el.hasAttribute(`data-${name}`) && Number.isFinite(v) ? v : null;
      },
      renderHTML: () => ({}),
    });
    return [
      {
        types: TYPES,
        attributes: {
          textAlign: {
            default: null,
            parseHTML: (el: HTMLElement) => (ALIGNS.includes(el.getAttribute("data-align") ?? "") ? el.getAttribute("data-align") : null),
            renderHTML: () => ({}),
          },
          lineHeight: num("line"),
          spaceBefore: num("before"),
          spaceAfter: num("after"),
          indent: {
            default: null,
            parseHTML: (el: HTMLElement) => ({ false: false, true: true })[el.getAttribute("data-indent") ?? ""] ?? null,
            renderHTML: () => ({}),
          },
          // One attribute renders all of them, so the styles combine.
          paragraphStyle: {
            default: null,
            parseHTML: () => null,
            renderHTML: (attrs: Record<string, unknown>) => {
              const style: string[] = [];
              const data: Record<string, string> = {};
              if (attrs.textAlign) {
                style.push(`text-align: ${attrs.textAlign}`);
                data["data-align"] = String(attrs.textAlign);
              }
              if (attrs.lineHeight != null) {
                style.push(`line-height: ${1.25 * Number(attrs.lineHeight)}`);
                data["data-line"] = String(attrs.lineHeight);
              }
              if (attrs.spaceBefore != null) {
                style.push(`margin-top: ${Number(attrs.spaceBefore) / 11}em`);
                data["data-before"] = String(attrs.spaceBefore);
              }
              if (attrs.spaceAfter != null) {
                style.push(`margin-bottom: ${Number(attrs.spaceAfter) / 11}em`);
                data["data-after"] = String(attrs.spaceAfter);
              }
              if (attrs.indent === false) {
                style.push("text-indent: 0");
                data["data-indent"] = "false";
              } else if (attrs.indent === true) {
                style.push("text-indent: 1.27cm");
                data["data-indent"] = "true";
              }
              return style.length ? { ...data, style: style.join("; ") } : {};
            },
          },
        },
      },
    ];
  },
  addCommands() {
    return {
      setFirstLineIndent:
        (on) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (node.type.name !== "paragraph") return true;
            // Shift+Tab: an indent from Tab goes; otherwise "no indent" (for a style that indents).
            const indent = on ? true : node.attrs.indent === true ? null : false;
            if (dispatch) tr.setNodeMarkup(pos, undefined, { ...node.attrs, indent });
            return false;
          });
          return true;
        },
      setParagraphFormat:
        (attrs) =>
        ({ state, tr, dispatch }) => {
          const { from, to } = state.selection;
          let changed = false;
          state.doc.nodesBetween(from, to, (node, pos) => {
            if (!TYPES.includes(node.type.name)) return true;
            if (dispatch) tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs });
            changed = true;
            return false;
          });
          return changed;
        },
    };
  },
});

/** The paragraph or heading the cursor is in. */
function currentFormat(editor: Editor): ParagraphFormat {
  const { $from } = editor.state.selection;
  for (let d = $from.depth; d > 0; d--) {
    const n = $from.node(d);
    if (TYPES.includes(n.type.name)) return n.attrs as ParagraphFormat;
  }
  return { textAlign: null, lineHeight: null, spaceBefore: null, spaceAfter: null, indent: null };
}

const LINE_SPACINGS: [number, string][] = [
  [1, "1.0 (single)"],
  [1.15, "1.15"],
  [1.5, "1.5"],
  [2, "2.0 (double)"],
  [2.5, "2.5"],
  [3, "3.0"],
];

export function setupParagraph(editor: Editor, opts: { defaults: () => { align: string; leading: number } }) {
  const alignButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-align-btn]")];
  const spacingBtn = document.querySelector<HTMLButtonElement>("#btn-para-spacing")!;
  const apply = (attrs: Partial<ParagraphFormat>) => editor.chain().focus().setParagraphFormat(attrs).run();

  for (const b of alignButtons) {
    b.addEventListener("mousedown", (e) => e.preventDefault());
    b.addEventListener("click", () => {
      const a = b.dataset.alignBtn!;
      // The style's own alignment is stored as "none", so the paragraph
      // follows the style if that changes later.
      apply({ textAlign: a === opts.defaults().align ? null : a });
    });
  }

  spacingBtn.addEventListener("mousedown", (e) => e.preventDefault());
  spacingBtn.addEventListener("click", () => {
    const { pop, close } = popover(spacingBtn, "fmt-para");
    const f = currentFormat(editor);
    const def = opts.defaults();
    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "Line spacing" }));
    const lines = document.createElement("div");
    lines.className = "fmt-lines";
    const styleBtn = Object.assign(document.createElement("button"), {
      className: "fmt-size" + (f.lineHeight == null ? " on" : ""),
      textContent: `As style (${def.leading})`,
    });
    styleBtn.onclick = () => {
      close();
      apply({ lineHeight: null });
    };
    lines.append(styleBtn);
    for (const [v, label] of LINE_SPACINGS) {
      const b = Object.assign(document.createElement("button"), { className: "fmt-size" + (f.lineHeight === v ? " on" : ""), textContent: label });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        close();
        apply({ lineHeight: v });
      };
      lines.append(b);
    }
    pop.append(lines);

    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "Space (pt) — empty: as style" }));
    const row = document.createElement("div");
    row.className = "fmt-space-row";
    const field = (label: string, value: number | null, key: "spaceBefore" | "spaceAfter") => {
      const wrap = document.createElement("label");
      const input = Object.assign(document.createElement("input"), {
        type: "number",
        min: "0",
        max: "200",
        step: "1",
        value: value == null ? "" : String(value),
        className: "fmt-input",
      });
      input.addEventListener("change", () => {
        const v = input.value.trim() === "" ? null : Math.min(200, Math.max(0, Number(input.value)));
        editor.chain().setParagraphFormat({ [key]: Number.isFinite(v as number) ? v : null }).run();
      });
      input.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          input.dispatchEvent(new Event("change"));
          close();
          editor.commands.focus();
        }
      });
      wrap.append(label, input);
      return wrap;
    };
    row.append(field("Before", f.spaceBefore, "spaceBefore"), field("After", f.spaceAfter, "spaceAfter"));
    pop.append(row);

    pop.append(Object.assign(document.createElement("div"), { className: "fmt-head", textContent: "First line (Tab / Shift+Tab)" }));
    const first = document.createElement("div");
    first.className = "fmt-scope";
    for (const [v, t] of [[null, "As style"], [true, "Indented"], [false, "Not indented"]] as const) {
      const b = Object.assign(document.createElement("button"), { textContent: t, className: f.indent === v ? "on" : "" });
      b.onmousedown = (e) => e.preventDefault();
      b.onclick = () => {
        editor.chain().setParagraphFormat({ indent: v }).run();
        first.querySelectorAll("button").forEach((x) => x.classList.toggle("on", x === b));
      };
      first.append(b);
    }
    pop.append(first);

    const reset = Object.assign(document.createElement("button"), { className: "fmt-auto", textContent: "Reset paragraph to its style" });
    reset.onclick = () => {
      close();
      apply({ textAlign: null, lineHeight: null, spaceBefore: null, spaceAfter: null, indent: null });
    };
    pop.append(reset);
  });

  const update = () => {
    const f = currentFormat(editor);
    const align = f.textAlign ?? opts.defaults().align;
    for (const b of alignButtons) b.classList.toggle("active", b.dataset.alignBtn === align);
    const custom = f.lineHeight != null || f.spaceBefore != null || f.spaceAfter != null || f.indent != null;
    spacingBtn.classList.toggle("active", custom);
  };
  // Once per screen frame (a transaction also follows each selection change).
  let queued = false;
  editor.on("transaction", () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      update();
    });
  });
}
