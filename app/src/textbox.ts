// Text boxes (Insert → Text box): formatted text in a frame, for a key
// points box, a highlighted note or a definition. In the text at full or
// half width (the next paragraph runs beside a half-width box), or placed
// freely on the page. With a caption it is numbered like figures: "Box 1".
// Typeset by core/src/convert.rs (write_text_box).

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { NodeSelection, TextSelection } from "@tiptap/pm/state";
import { colorPicker, FILL_COLORS } from "./format";
import { quickButton } from "./quick";
import { button, dialog, field, numberInput, select, textAttribute, textInput, withUnit } from "./ui";
import { placeBelow } from "./below";

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    textBox: {
      insertTextBox: () => ReturnType;
    };
  }
}

export const BOX_LAYOUTS: [string, string][] = [
  ["full", "In the text, full width"],
  ["half-left", "Half width, left (next paragraph beside it)"],
  ["half-right", "Half width, right (next paragraph beside it)"],
  ["free", "Placed freely on the page"],
];

const BORDER_COLORS = [
  ["#595959", "Dark grey"], ["#000000", "Black"], ["#1f3a5f", "Navy"], ["#2e5e3e", "Dark green"], ["#7a1f1f", "Dark red"],
  ["#9e9e9e", "Grey"], ["#5b8bd0", "Blue"], ["#6aa36f", "Green"], ["#d08b5b", "Orange"], ["#b04a7a", "Plum"],
] as const;

/** Shows the box's frame and fill in the editor as they will be typeset. */
function paint(dom: HTMLElement, attrs: Record<string, unknown>) {
  const w = Number(attrs.borderWidth ?? 0.75);
  dom.style.borderWidth = `${Math.max(w, 0) * 1.33}px`;
  dom.style.borderStyle = w > 0 ? "solid" : "dashed";
  dom.style.borderColor = w > 0 ? String(attrs.border || "#595959") : "var(--p-border)";
  dom.style.background = attrs.fill ? String(attrs.fill) : "";
  dom.style.padding = `${Number(attrs.inset ?? 8) * 1.33}px`;
  dom.dataset.layout = String(attrs.layout ?? "full");
  if (attrs.layout === "free") dom.style.width = `${Number(attrs.width ?? 6) * 37.8}px`;
  else dom.style.width = "";
}

export const TextBox = Node.create({
  name: "textBox",
  group: "block",
  content: "block+",
  defining: true,
  isolating: true,
  draggable: true,
  addAttributes() {
    return {
      layout: { default: "full" },
      border: { default: "#595959" },
      borderWidth: { default: 0.75 },
      fill: { default: "#f2f2f2" },
      inset: { default: 8 },
      // Placed freely: cm from the top left of the text area, and width.
      x: { default: 0 },
      y: { default: 0 },
      width: { default: 6 },
      caption: textAttribute("caption"),
      label: textAttribute("label"),
    };
  },
  parseHTML: () => [{ tag: "div[data-text-box]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-text-box": "", class: "text-box" }), 0],
  addNodeView() {
    return ({ node, getPos, editor }) => {
      let current = node;
      const dom = document.createElement("div");
      dom.className = "text-box-wrap";
      const head = document.createElement("div");
      head.className = "text-box-head";
      head.contentEditable = "false";
      const name = document.createElement("span");
      name.className = "text-box-name";
      const style = quickButton("Box style", "Frame, fill, width and where the box goes; its caption", () => {
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos !== undefined) textBoxDialog(editor, pos);
      });
      head.append(name, style);
      const frame = document.createElement("div");
      frame.className = "text-box";
      const content = document.createElement("div");
      content.className = "text-box-content";
      frame.append(content);
      dom.append(head, frame);
      head.addEventListener("mousedown", (e) => {
        if (e.target instanceof HTMLButtonElement) return;
        const pos = typeof getPos === "function" ? getPos() : undefined;
        if (pos === undefined) return;
        e.preventDefault();
        editor.view.focus();
        editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, pos)));
      });
      const show = (n: typeof node) => {
        paint(frame, n.attrs);
        dom.dataset.layout = n.attrs.layout;
        const where = BOX_LAYOUTS.find(([v]) => v === n.attrs.layout)?.[1] ?? "";
        const caption = String(n.attrs.caption ?? "").trim();
        name.textContent = caption ? `Box: ${caption}` : "Text box";
        name.title = n.attrs.layout === "free" ? `${where}: ${n.attrs.x} cm across, ${n.attrs.y} cm down` : where;
      };
      show(node);
      return {
        dom,
        contentDOM: content,
        update: (updated) => {
          if (updated.type.name !== "textBox") return false;
          current = updated;
          show(current);
          return true;
        },
        stopEvent: (e) => head.contains(e.target as globalThis.Node) && e.type !== "dragstart",
        ignoreMutation: (m) => !content.contains(m.target) || m.type === "attributes" && m.target === content,
      };
    };
  },
  addCommands() {
    return {
      insertTextBox:
        () =>
        ({ chain }) =>
          chain()
            .command(placeBelow)
            .insertContent([{ type: this.name, content: [{ type: "paragraph" }] }, { type: "paragraph" }])
            .command(({ tr }) => {
              // The cursor goes into the box, ready to type.
              let box = -1;
              tr.doc.nodesBetween(0, tr.selection.from, (n, pos) => {
                if (n.type.name === this.name) box = pos;
              });
              if (box >= 0) tr.setSelection(TextSelection.near(tr.doc.resolve(box + 1)));
              return true;
            })
            .run(),
    };
  },
});

/** Box style: layout, frame, fill, inner margin and caption of the box at `pos`. */
export function textBoxDialog(editor: Editor, pos: number) {
  const node = editor.state.doc.nodeAt(pos);
  if (!node || node.type.name !== "textBox") return;
  const draft: Record<string, unknown> = { ...node.attrs };
  const d = dialog("Text box", {
    note: "A caption numbers the box (Box 1), so it can be cross-referenced.",
    onClose: () => editor.commands.focus(),
  });
  const layout = select(BOX_LAYOUTS, String(draft.layout));
  const x = numberInput(Number(draft.x), -5, 40, 0.5);
  const y = numberInput(Number(draft.y), -5, 40, 0.5);
  const width = numberInput(Number(draft.width), 1, 30, 0.5);
  const freeRows = [
    field("Across", withUnit(x, "cm from the left of the text"), "From the left edge of the text area on the page"),
    field("Down", withUnit(y, "cm from the top of the text"), "From the top of the text area on the page where the box is"),
    field("Width", withUnit(width, "cm")),
  ];
  const showFree = () => freeRows.forEach((r) => (r.hidden = layout.value !== "free"));
  layout.onchange = showFree;
  showFree();

  const swatch = (key: "border" | "fill", none: string, colors: readonly (readonly [string, string])[]) => {
    const b = button("", () => {
      colorPicker(b, {
        none,
        colors,
        current: String(draft[key] || ""),
        pick: (c) => {
          draft[key] = c ?? "";
          if (key === "border" && !c) lineWidth.value = "0";
          if (key === "border" && c && !Number(lineWidth.value)) lineWidth.value = "0.75";
          paintSwatch();
        },
      });
    });
    b.className = "sb swatch-btn";
    const paintSwatch = () => {
      const c = String(draft[key] || "");
      b.textContent = c ? "" : none;
      b.style.background = c || "";
      b.title = c || none;
    };
    paintSwatch();
    return b;
  };
  const lineWidth = numberInput(Number(draft.borderWidth), 0, 6, 0.25);
  const inset = numberInput(Number(draft.inset), 0, 40, 1);
  const caption = textInput(String(draft.caption ?? ""), "None: the box is not numbered");
  d.body.append(
    field("Where", layout),
    ...freeRows,
    field("Frame colour", swatch("border", "No frame", BORDER_COLORS)),
    field("Frame width", withUnit(lineWidth, "pt (0: no frame)")),
    field("Fill", swatch("fill", "No fill", FILL_COLORS)),
    field("Inner margin", withUnit(inset, "pt")),
    field("Caption", caption),
  );
  const apply = () => {
    const num = (i: HTMLInputElement, lo: number, hi: number, def: number) => {
      const v = Number(i.value);
      return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : def;
    };
    const attrs: Record<string, unknown> = {
      ...draft,
      layout: layout.value,
      x: num(x, -5, 40, 0),
      y: num(y, -5, 40, 0),
      width: num(width, 1, 30, 6),
      borderWidth: num(lineWidth, 0, 6, 0.75),
      inset: num(inset, 0, 40, 8),
      caption: caption.value.trim(),
    };
    if (attrs.caption && !attrs.label) attrs.label = `box:${Date.now().toString(36)}`;
    d.close();
    const now = editor.state.doc.nodeAt(pos);
    if (now?.type.name === "textBox") editor.view.dispatch(editor.state.tr.setNodeMarkup(pos, undefined, attrs));
  };
  d.buttons.append(button("Cancel", d.close), button("Apply", apply, true));
}

/** The text box around the cursor, or the selected one: its position. */
export function textBoxAt(editor: Editor): number | null {
  const sel = editor.state.selection as { node?: { type: { name: string } }; from: number };
  if (sel.node?.type.name === "textBox") return sel.from;
  const { $from } = editor.state.selection;
  for (let d = $from.depth; d > 0; d--) if ($from.node(d).type.name === "textBox") return $from.before(d);
  return null;
}
