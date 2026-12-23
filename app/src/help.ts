// Help (F1): the keyboard shortcuts, with a search, and the way to the user
// guide.

import { invoke } from "@tauri-apps/api/core";
import { keyText } from "./platform";
import { button, dialog, textInput } from "./ui";

const SHORTCUTS: [string, [string, string][]][] = [
  [
    "Writing",
    [
      ["Ctrl+0", "Body text"],
      ["Ctrl+1 to Ctrl+4", "Heading 1 to 4"],
      ["Ctrl+B, Ctrl+I, Ctrl+U", "Bold, italic, underline"],
      ["Ctrl+Shift+> and Ctrl+Shift+<", "Larger or smaller text"],
      ["Ctrl+, and Ctrl+.", "Subscript, superscript"],
      ["Ctrl+Shift+8, Ctrl+Shift+7", "Bulleted list, numbered list"],
      ["Tab, Shift+Tab", "List level down or up; first line of a paragraph in or out"],
      ["Ctrl+Enter", "Page break"],
      ["Ctrl+Z, Ctrl+Y", "Undo, redo"],
      ["Ctrl+F, Ctrl+H", "Find, find and replace"],
      ["F3, Shift+F3", "Next or previous match"],
    ],
  ],
  [
    "Inserting",
    [
      ["Ctrl+Shift+C", "Citation"],
      ["Ctrl+Shift+R", "Cross-reference to a figure, table or heading"],
      ["Ctrl+Shift+F", "Figure"],
      ["Ctrl+Alt+F", "Footnote"],
      ["Alt+=", "Equation"],
      ["Ctrl+K", "Link"],
      ["Ctrl+Alt+M", "Comment"],
    ],
  ],
  [
    "Document",
    [
      ["Ctrl+N, Ctrl+O, Ctrl+S", "New, open, save"],
      ["Ctrl+Shift+E", "Export the PDF to Downloads"],
      ["F12", "Export menu: PDF, PDF/A or Word"],
      ["Ctrl+\\", "Show or hide the preview"],
      ["Click on a typeset page", "Go to that place in the text"],
      ["Ctrl+plus, Ctrl+minus", "Zoom the editor"],
      ["F7", "Go through spelling and grammar issues (Shift+F7: the one before)"],
      ["F1", "This help"],
    ],
  ],
];

let open = false;

export function helpDialog(status: (text: string, error?: boolean) => void) {
  if (open) return;
  open = true;
  const d = dialog("Help", { className: "help-dialog", note: "The user guide opens in your browser.", onClose: () => (open = false) });
  const search = textInput("", "Search the shortcuts");
  search.setAttribute("aria-label", "Search the shortcuts");
  const list = document.createElement("div");
  list.className = "help-list";
  const show = () => {
    const q = search.value.trim().toLowerCase();
    list.replaceChildren();
    for (const [name, rows] of SHORTCUTS) {
      const found = rows.filter(([keys, does]) => !q || `${keyText(keys)} ${does}`.toLowerCase().includes(q));
      if (!found.length) continue;
      const table = document.createElement("dl");
      for (const [keys, does] of found) {
        table.append(Object.assign(document.createElement("dt"), { textContent: does }), Object.assign(document.createElement("dd"), { textContent: keyText(keys) }));
      }
      list.append(Object.assign(document.createElement("h3"), { textContent: name }), table);
    }
    if (!list.children.length) list.append(Object.assign(document.createElement("p"), { className: "modal-note", textContent: "No shortcut matches. The user guide covers everything Scrift does." }));
  };
  search.addEventListener("input", show);
  show();
  d.body.append(search, list);
  d.buttons.append(
    button("Open the user guide", () => void invoke("open_project_page", { page: "guide" }).catch((e) => status(String(e), true)), true),
    button("Close", d.close),
  );
  search.focus();
}
