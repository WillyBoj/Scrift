// Quick buttons on items in the text: like Edit drawing on a drawing, a
// table, a picture and the reference list each carry a small button that
// opens their tool. The buttons only ask; main.ts opens the tool.

export type QuickTool =
  | { tool: "tableDesign" }
  | { tool: "imageLibrary"; src: string }
  | { tool: "manageRefs" }
  // A figure made of panels: open the composer for it.
  | { tool: "panels"; pos: number }
  // Save figure as / Save table as, for the figure or table at `pos`.
  | { tool: "saveFigure"; pos: number }
  | { tool: "saveTable"; pos: number };

export const QUICK_EVENT = "scrift:quick";

/** Asks main.ts to open a tool. */
export function openQuickTool(detail: QuickTool) {
  document.dispatchEvent(new CustomEvent<QuickTool>(QUICK_EVENT, { detail }));
}

/** A small button for an item in the text that doesn't move the cursor when pressed. */
export function quickButton(label: string, title: string, onClick: () => void, extraClass = "") {
  const b = Object.assign(document.createElement("button"), {
    type: "button",
    className: `small quick-btn ${extraClass}`.trim(),
    textContent: label,
    title,
  });
  b.contentEditable = "false";
  b.addEventListener("mousedown", (e) => {
    e.preventDefault();
    e.stopPropagation();
  });
  b.addEventListener("click", (e) => {
    e.preventDefault();
    e.stopPropagation();
    onClick();
  });
  return b;
}
