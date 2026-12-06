// The few things that differ on a Mac: Cmd is used where Windows uses
// Ctrl, and shortcuts are shown as ⌘ ⌥ ⇧ in tooltips and notes.

export const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** The command key of this computer: Cmd on a Mac, Ctrl elsewhere. */
export function mod(e: KeyboardEvent | MouseEvent | WheelEvent): boolean {
  return isMac ? e.metaKey : e.ctrlKey;
}

/** "Ctrl+Shift+F" as this computer writes it (⌘⇧F on a Mac). */
export function keyText(text: string): string {
  if (!isMac) return text;
  return text
    .replace(/Ctrl\+/g, "⌘")
    .replace(/Alt\+/g, "⌥")
    .replace(/Shift\+/g, "⇧")
    .replace(/⌘([⌥⇧]+)/g, "$1⌘")
    .replace(/Ctrl(?=[ +-]|$)/g, "⌘");
}

/**
 * On a Mac, rewrites "Ctrl+…" in tooltips and in the app's own notes, now
 * and whenever new ones appear. The document being written is left alone.
 */
export function macShortcutLabels() {
  if (!isMac) return;
  const inDocument = (n: Node) => !!(n instanceof Element ? n : n.parentElement)?.closest(".tiptap");
  const fixTitle = (el: Element) => {
    const t = el.getAttribute("title");
    if (t && t.includes("Ctrl")) el.setAttribute("title", keyText(t));
  };
  const fixTree = (root: Node) => {
    if (inDocument(root)) return;
    if (root instanceof Element) {
      fixTitle(root);
      root.querySelectorAll("[title*='Ctrl']").forEach(fixTitle);
    }
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      if (n.nodeValue?.includes("Ctrl") && !inDocument(n)) n.nodeValue = keyText(n.nodeValue);
    }
  };
  fixTree(document.body);
  new MutationObserver((records) => {
    for (const r of records) {
      if (r.type === "attributes" && r.target instanceof Element) fixTitle(r.target);
      else r.addedNodes.forEach(fixTree);
    }
  }).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["title"] });
}
