// The page with third-party licences (File → About & updates): everything
// Scrift is made of, who made it and under which licence, with the full
// texts. The list is made when Scrift is built (scripts/licences.mjs).

import { invoke } from "@tauri-apps/api/core";
import { button, dialog, textInput } from "./ui";

type Item = { group: string; name: string; version?: string; licence: string; url?: string; texts: number[] };
type Listing = { shareAlike: string; texts: string[]; items: Item[] };
type Credit = { name: string; people: string[] };
type Credits = { styles: Credit[]; locales: Credit[]; syntaxes: { name: string; text: string }[] };

type Row = { group: string; name: string; licence: string; url?: string; text: () => string };

const CSL = "https://github.com/citation-style-language";

async function load(): Promise<Row[]> {
  const [listing, credits] = await Promise.all([
    fetch("/licences.json").then((r) => r.json() as Promise<Listing>),
    invoke<Credits>("bundled_credits"),
  ]);
  const rows: Row[] = listing.items.map((i) => ({
    group: i.group,
    name: i.version ? `${i.name} ${i.version}` : i.name,
    licence: i.licence,
    url: i.url,
    text: () => i.texts.map((t) => listing.texts[t]).join(`\n\n${"—".repeat(20)}\n\n`),
  }));
  const people = (list: Credit[]) => list.map((c) => (c.people.length ? `${c.name}: ${c.people.join(", ")}` : c.name)).join("\n");
  const from = "From the Citation Style Language project (citationstyles.org), in the compact form that Hayagriva stores them in.";
  rows.push(
    { group: "Citation styles", name: "Citation styles and their authors", licence: "CC-BY-SA-3.0", url: `${CSL}/styles`, text: () => `${from}\n\n${people(credits.styles)}\n\n${listing.shareAlike}` },
    { group: "Citation styles", name: "Citation words in other languages, and their translators", licence: "CC-BY-SA-3.0", url: `${CSL}/locales`, text: () => `${from}\n\n${people(credits.locales)}\n\n${listing.shareAlike}` },
    ...credits.syntaxes.map((s) => ({ group: "Code colouring", name: s.name, licence: "", text: () => s.text })),
  );
  const order = ["Scrift", "Fonts", "Citation styles", "Other parts", "Editor packages", "Rust packages", "Code colouring"];
  return rows.sort((a, b) => order.indexOf(a.group) - order.indexOf(b.group));
}

let open = false;

export async function licencesDialog() {
  if (open) return;
  open = true;
  const d = dialog("Third-party licences", {
    className: "licences-dialog",
    note: "Click a name to read its licence.",
    onClose: () => (open = false),
  });
  const lead = Object.assign(document.createElement("p"), {
    className: "modal-note",
    textContent: "Scrift is free software and is built from the work of many others. Some packages are only used on Windows, Mac or Linux.",
  });
  const search = textInput("", "Search by name or licence");
  search.setAttribute("aria-label", "Search the licences");
  const list = document.createElement("div");
  list.className = "licences-list";
  d.body.append(lead, search, list);
  d.buttons.append(button("Close", d.close, true));
  search.focus();

  let rows: Row[];
  try {
    rows = await load();
  } catch (e) {
    list.textContent = import.meta.env.DEV ? "The list is made when Scrift is built (npm run licences)." : `Could not read the list: ${e}`;
    return;
  }
  const show = () => {
    const q = search.value.trim().toLowerCase();
    list.replaceChildren();
    let group = "";
    for (const r of rows) {
      if (q && !`${r.name} ${r.licence} ${r.group}`.toLowerCase().includes(q)) continue;
      if (r.group !== group) list.append(Object.assign(document.createElement("h3"), { textContent: (group = r.group) }));
      const item = document.createElement("details");
      const head = document.createElement("summary");
      head.append(Object.assign(document.createElement("span"), { textContent: r.name }), Object.assign(document.createElement("small"), { textContent: r.licence }));
      item.append(head);
      // The texts are long: each is put in when it is opened.
      item.addEventListener("toggle", () => {
        if (!item.open || item.children.length > 1) return;
        if (r.url) {
          const url = r.url;
          item.append(button(url, () => void invoke("open_link", { url }), false, "Open in the browser"));
        }
        item.append(Object.assign(document.createElement("pre"), { textContent: r.text(), tabIndex: 0 }));
      });
      list.append(item);
    }
    if (!list.children.length) list.append(Object.assign(document.createElement("p"), { className: "modal-note", textContent: "Nothing matches." }));
  };
  search.addEventListener("input", show);
  show();
}
