// The numbers of headings, figures, tables and the reference list, shown in
// the text while writing, as the PDF prints them ("2.1", "Figure 1."). They
// are decorations: never part of the text, so they can't be selected,
// copied or counted.

import { Extension } from "@tiptap/core";
import type { Node as PMNode } from "@tiptap/pm/model";
import { Plugin, PluginKey } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { targetName, targets } from "./references";

function build(doc: PMNode) {
  const found: Decoration[] = [];
  for (const t of targets(doc)) {
    if (!t.number || (t.kind !== "heading" && t.kind !== "figure" && t.kind !== "table")) continue;
    const node = doc.nodeAt(t.pos);
    if (!node) continue;
    const text = t.kind === "heading" ? t.number : `${targetName(t)}.`;
    // style.css writes --number before the heading or caption.
    found.push(Decoration.node(t.pos, t.pos + node.nodeSize, { class: "numbered", style: `--number: "${text}"` }));
  }
  return DecorationSet.create(doc, found);
}

export const NumbersInText = Extension.create({
  name: "numbersInText",
  addProseMirrorPlugins() {
    const key = new PluginKey<DecorationSet>("numbersInText");
    return [
      new Plugin<DecorationSet>({
        key,
        state: {
          init: (_, state) => build(state.doc),
          apply: (tr, old) => (tr.docChanged || tr.getMeta(key) ? build(tr.doc) : old),
        },
        props: { decorations: (state) => key.getState(state) },
        // The heading numbers or the language changed: not an edit.
        view: (view) => {
          const redraw = () => view.dispatch(view.state.tr.setMeta(key, true).setMeta("addToHistory", false));
          const events = ["scrift:layout", "scrift:refs"];
          events.forEach((e) => document.addEventListener(e, redraw));
          return { destroy: () => events.forEach((e) => document.removeEventListener(e, redraw)) };
        },
      }),
    ];
  },
});
