// Help and guides (F1): the user guide inside the app, with a search. The text is
// docs/GUIDE.md itself, built in, so there is one text to keep up to date and
// it works without the internet.

import { invoke } from "@tauri-apps/api/core";
import guideText from "../../docs/GUIDE.md?raw";
import { keyText } from "./platform";
import { button, dialog, textInput } from "./ui";

// The guide's pictures. Left out are the ones only the README and FEATURES.md
// use, to keep the app small.
const PICTURES = import.meta.glob<string>(["../../docs/images/*.png", "!**/{cv-designs,dark,designs,pdf,r,together}.png"], {
  eager: true,
  query: "?url",
  import: "default",
});

const ON_GITHUB = "https://github.com/WillyBoj/Scrift/blob/main/docs/";

/** Shown before anything is searched for. */
const QUESTIONS: [string, string][] = [
  ["Which files can I open and import?", "file-formats"],
  ["How do I get started?", "your-first-document"],
  ["How do I add references and cite them?", "references-and-citations"],
  ["How do I refer to a figure or table?", "refer-to-a-figure-table-or-heading"],
  ["How do I work with someone who uses Word?", "work-with-someone-who-uses-word"],
  ["How do I update a figure when my data changes?", "update-a-figure-from-r-stata-or-python"],
  ["What are the keyboard shortcuts?", "keyboard-shortcuts"],
  ["Something isn’t working", "problems-and-answers"],
];

/** Words people search for, and the ones the guide uses for the same. */
const SAME: string[][] = [
  ["import", "open", "convert", "add"],
  ["format", "file"],
  ["picture", "image", "photo", "figure"],
  ["bibliography", "reference", "source"],
  ["citation", "cite", "reference"],
  ["toc", "contents"],
  ["formula", "maths", "math", "equation"],
  ["hyperlink", "url", "link"],
  ["resume", "résumé", "cv"],
  ["landscape", "sideways"],
  ["cover", "front"],
  ["appendix", "appendices", "supplement"],
  ["flowchart", "diagram", "drawing"],
  ["collaborate", "share", "together"],
  ["autosave", "saving"],
  ["backup", "version"],
  ["print", "export", "pdf"],
  ["spellcheck", "spelling"],
  ["proofread", "grammar", "spelling"],
  ["delete", "remove"],
  ["typeface", "font"],
  ["night", "dark"],
  ["doc", "docx", "word"],
  ["tex", "latex", "overleaf"],
  ["excel", "xlsx", "spreadsheet"],
  ["endnote", "mendeley", "zotero", "ris"],
];

const FILLER = new Set("a an and are be can do does for from how i in into is it my of on or the to what when where which why with you".split(" "));

// ---- Reading the guide ----

type Block =
  | { kind: "p" | "quote" | "h"; text: string }
  | { kind: "code"; text: string }
  | { kind: "list"; ordered: boolean; items: string[] }
  | { kind: "table"; head: string[]; rows: string[][] }
  | { kind: "image"; src: string; alt: string };
type Part = { id: string; title: string; blocks: Block[] };
type Topic = { id: string; title: string; parts: Part[] };

/** The address GitHub gives a heading, which the guide's own links use. */
const slug = (title: string) =>
  title
    .toLowerCase()
    .replace(/[^\p{L}\p{N} _-]/gu, "")
    .replace(/ /g, "-");

const cells = (line: string) =>
  line
    .trim()
    .replace(/^\||\|$/g, "")
    .split("|")
    .map((c) => c.trim());

const LIST = /^(-|\d+\.) +/;

/** The Markdown the guide uses: paragraphs, lists, tables, quotes, pictures. */
function parseBlocks(lines: string[]): Block[] {
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    if (!line.trim()) {
      i++;
      continue;
    }
    const picture = line.match(/^!\[(.*)\]\((.+)\)$/);
    if (picture) {
      out.push({ kind: "image", alt: picture[1], src: picture[2] });
      i++;
    } else if (line.startsWith("```")) {
      const code = [];
      for (i++; i < lines.length && !lines[i].startsWith("```"); i++) code.push(lines[i]);
      i++;
      out.push({ kind: "code", text: code.join("\n") });
    } else if (line.startsWith("|")) {
      const rows = [];
      for (; i < lines.length && lines[i].startsWith("|"); i++) rows.push(cells(lines[i]));
      out.push({ kind: "table", head: rows[0], rows: rows.slice(2) });
    } else if (line.startsWith(">")) {
      const text = [];
      for (; i < lines.length && lines[i].startsWith(">"); i++) text.push(lines[i].replace(/^> ?/, ""));
      out.push({ kind: "quote", text: text.join(" ") });
    } else if (LIST.test(line)) {
      const items: string[] = [];
      const ordered = !line.startsWith("-");
      for (; i < lines.length && (LIST.test(lines[i]) || /^ +\S/.test(lines[i])); i++) {
        if (LIST.test(lines[i])) items.push(lines[i].replace(LIST, ""));
        else items[items.length - 1] += ` ${lines[i].trim()}`;
      }
      out.push({ kind: "list", ordered, items });
    } else {
      const text = [line];
      for (i++; i < lines.length && lines[i].trim() && !/^(\||>|!\[|```)/.test(lines[i]) && !LIST.test(lines[i]); i++) text.push(lines[i]);
      out.push({ kind: "p", text: text.join(" ") });
    }
  }
  return out;
}

function readGuide(text: string) {
  const [intro, ...chapters] = text.replace(/\r/g, "").split(/^## /m);
  const topics: Topic[] = chapters.map((chapter) => {
    const parts = chapter.split(/^### /m).map((part) => {
      const [title, ...lines] = part.split("\n");
      return { id: slug(title), title, blocks: parseBlocks(lines) };
    });
    return { id: parts[0].id, title: parts[0].title, parts };
  });
  // The table at the top of the guide sorts the topics: Start, Write, …
  const table = parseBlocks(intro.split("\n")).find((b) => b.kind === "table");
  const groups: [string, Topic[]][] = (table?.kind === "table" ? table.head : []).map((name, col) => [
    name,
    (table as Extract<Block, { kind: "table" }>).rows.flatMap((row) => topics.filter((t) => row[col]?.endsWith(`(#${t.id})`))),
  ]);
  const rest = topics.filter((t) => !groups.some(([, list]) => list.includes(t)));
  if (rest.length) groups.push(["More", rest]);
  return { topics, groups };
}

// ---- Showing it ----

type Go = { topic: (id: string) => void; web: (url: string) => void };

/** Text with bold, italic, code and links, as elements (never as HTML). */
function inline(text: string, go: Go): Node[] {
  const out: Node[] = [];
  const token = /\\([\\|*`_<>])|`([^`]+)`|\*\*(.+?)\*\*|\*([^*]+)\*|\[([^\]]+)\]\(([^)]+)\)/g;
  let at = 0;
  for (let m = token.exec(text); m; m = token.exec(text)) {
    if (m.index > at) out.push(document.createTextNode(text.slice(at, m.index)));
    at = m.index + m[0].length;
    if (m[1]) out.push(document.createTextNode(m[1]));
    else if (m[2]) out.push(Object.assign(document.createElement("code"), { textContent: m[2] }));
    else if (m[3] || m[4]) {
      const el = document.createElement(m[3] ? "strong" : "em");
      el.append(...inline(m[3] ?? m[4], go));
      out.push(el);
    } else {
      const to = m[6];
      const a = document.createElement("a");
      a.href = "#";
      a.append(...inline(m[5], go));
      a.onclick = (e) => {
        e.preventDefault();
        if (to.startsWith("#")) go.topic(to.slice(1));
        else go.web(new URL(to, ON_GITHUB).href);
      };
      out.push(a);
    }
  }
  if (at < text.length) out.push(document.createTextNode(text.slice(at)));
  return out;
}

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, ...children: (Node | string)[]) => {
  const el = document.createElement(tag);
  el.append(...children);
  return el;
};

function blockElement(b: Block, go: Go): HTMLElement {
  switch (b.kind) {
    case "image": {
      const img = document.createElement("img");
      img.alt = b.alt;
      img.src = PICTURES[`../../docs/${b.src}`] ?? "";
      return img;
    }
    case "code":
      return make("pre", make("code", b.text));
    case "list":
      return make(b.ordered ? "ol" : "ul", ...b.items.map((t) => make("li", ...inline(t, go))));
    case "table": {
      const row = (tag: "th" | "td", r: string[]) => make("tr", ...r.map((c) => make(tag, ...inline(c, go))));
      return make("table", make("thead", row("th", b.head)), make("tbody", ...b.rows.map((r) => row("td", r))));
    }
    case "quote":
      return make("blockquote", ...inline(b.text, go));
    default:
      return make("p", ...inline(b.text, go));
  }
}

// ---- Searching ----

/** Without the marks of Markdown, and with this computer's shortcut keys. */
const plain = (text: string) =>
  keyText(
    text
      .replace(/\[([^\]]+)\]\([^)]+\)/g, "$1")
      .replace(/\*\*|`/g, "")
      .replace(/\*([^*]+)\*/g, "$1")
      .replace(/\\([\\|*`_<>])/g, "$1"),
  );

const wordsOf = (text: string): string[] => text.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

/** "figures" and "importing" also find "figure" and "import". */
const stem = (w: string) => (w.length > 4 ? w.replace(/(ing|ed|s)$/, "") : w);

type Term = { word: string; same: string[] };
/** A paragraph, list item or table row, with the words it sets in bold. */
type Line = { text: string; words: string[]; bold: string[] };
type Entry = { topic: Topic; part: Part; title: string[]; lines: Line[] };
/** `line` says most about what was searched for; `inTitle` is when the title does too. */
type Hit = { entry: Entry; line: Line | null; inTitle: boolean; score: number };

function indexOf(topics: Topic[]): Entry[] {
  return topics.flatMap((topic) =>
    topic.parts.map((part) => {
      const texts = part.blocks.flatMap((b) => {
        if (b.kind === "image") return [];
        if (b.kind === "list") return b.items;
        if (b.kind === "table") return b.rows.map((r) => r.join(" · "));
        return [b.text];
      });
      return {
        topic,
        part,
        title: wordsOf(part.title),
        lines: texts.map((raw) => {
          const text = plain(raw);
          return { text, words: wordsOf(text), bold: [...raw.matchAll(/\*\*(.+?)\*\*/g)].flatMap((m) => wordsOf(m[1])) };
        }),
      };
    }),
  );
}

function termsOf(query: string): Term[] {
  const all = wordsOf(query);
  const useful = all.filter((w) => !FILLER.has(w));
  return (useful.length ? useful : all).map((w) => {
    const word = stem(w);
    return { word, same: [...new Set(SAME.filter((g) => g.some((s) => s === w || stem(s) === word)).flat())].map(stem).filter((s) => s !== word) };
  });
}

/** How well a word is found: itself 1, a word for the same 0.4. Short ones must match whole. */
function found(term: Term, words: string[]) {
  const has = (t: string) => words.some((w) => (t.length < 3 ? w === t : w.startsWith(t)));
  return has(term.word) ? 1 : term.same.some(has) ? 0.4 : 0;
}

function search(entries: Entry[], query: string): Hit[] {
  const terms = termsOf(query);
  if (!terms.length) return [];
  const phrase = query.trim().toLowerCase();
  const hits = entries.map((entry): Hit & { all: boolean } => {
    const inTopic = wordsOf(entry.topic.title);
    let score = 0;
    let matched = 0;
    let titles = 0;
    for (const t of terms) {
      const title = found(t, entry.title);
      const topic = found(t, inTopic);
      const count = entry.lines.reduce((n, l) => n + found(t, l.words), 0);
      if (title || topic || count) matched++;
      titles += title;
      score += topic * 4 + Math.min(count, 4);
    }
    // A title with only some of the words counts for less.
    score += (titles * titles * 12) / terms.length;
    // The line that says most about it is shown under the title.
    let line: Line | null = null;
    let best = 0;
    for (const l of entry.lines) {
      // Bold words say what a line is about, and so does a line of few words.
      let s = terms.reduce((n, t) => n + found(t, l.words) + found(t, l.bold), 0);
      if (s && terms.length > 1 && l.text.toLowerCase().includes(phrase)) s += 2;
      if (s && l.words.length <= 6) s += 1;
      if (s > best) [best, line] = [s, l];
    }
    return { entry, line, inTitle: titles >= terms.length * 0.4, score: score + best * 3, all: matched === terms.length };
  });
  const full = hits.filter((h) => h.all);
  return (full.length ? full : hits.filter((h) => h.score > 0)).sort((a, b) => b.score - a.score).slice(0, 12);
}

/** Where the words searched for are in a text. */
function matches(text: string, terms: Term[]): [number, number][] {
  const out: [number, number][] = [];
  for (const m of text.matchAll(/[\p{L}\p{N}]+/gu)) {
    const w = m[0].toLowerCase();
    if (terms.some((t) => (t.word.length < 3 ? w === t.word : w.startsWith(t.word)))) out.push([m.index, m.index + m[0].length]);
  }
  return out;
}

function marked(text: string, terms: Term[]): Node[] {
  const out: Node[] = [];
  let at = 0;
  for (const [from, to] of matches(text, terms)) {
    out.push(document.createTextNode(text.slice(at, from)), make("mark", text.slice(from, to)));
    at = to;
  }
  out.push(document.createTextNode(text.slice(at)));
  return out;
}

/** The part of a line around the first word found. */
function snippet(text: string, terms: Term[]) {
  const first = matches(text, terms)[0]?.[0] ?? 0;
  let from = 0;
  if (first > 70) from = text.indexOf(" ", first - 50) + 1;
  const piece = text.slice(from, from + 130);
  const end = from + 130 < text.length ? piece.lastIndexOf(" ") : piece.length;
  return `${from ? "… " : ""}${piece.slice(0, end)}${from + 130 < text.length ? " …" : ""}`;
}

function markIn(root: HTMLElement, terms: Term[]) {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const texts: Text[] = [];
  while (walker.nextNode()) texts.push(walker.currentNode as Text);
  for (const t of texts) if (matches(t.data, terms).length) t.replaceWith(...marked(t.data, terms));
}

// ---- The window ----

let guide: ReturnType<typeof readGuide> | null = null;
let entries: Entry[] = [];
/** Shows another topic in the window that is open. */
let showTopic: ((id: string) => void) | null = null;

/** Opens Help, at a topic of the guide (the address of its heading) if given. */
export function helpDialog(status: (text: string, error?: boolean) => void, at?: string) {
  if (showTopic) {
    if (at) showTopic(at);
    return;
  }
  if (!guide) {
    guide = readGuide(guideText);
    entries = indexOf(guide.topics);
  }
  const { topics, groups } = guide;
  const fail = (e: unknown) => status(String(e), true);
  const d = dialog("Help and guides", { className: "help-dialog", note: "Built into Scrift, so it works without the internet.", onClose: () => (showTopic = null) });
  d.box.tabIndex = -1; // so that Esc works after a click in the text

  const input = textInput("", "Search, e.g. “import” or “page numbers”");
  input.type = "search";
  input.className = "help-search";
  input.setAttribute("aria-label", "Search the help");
  const list = make("nav");
  list.className = "help-topics";
  list.setAttribute("aria-label", "Topics");
  const article = make("article");
  article.className = "help-article";
  article.tabIndex = -1;

  let hits: Hit[] = [];
  let picked = 0;
  let current = "";

  const go: Go = {
    topic: (id) => {
      input.value = "";
      show(id);
      drawList();
    },
    web: (url) => void invoke("open_link", { url }).catch(fail),
  };

  const show = (id: string, terms: Term[] = [], line: Line | null = null) => {
    const topic = topics.find((t) => t.parts.some((p) => p.id === id));
    if (!topic) return welcome();
    current = topic.id;
    article.replaceChildren(
      ...topic.parts.map((part, i) => {
        const s = make("section", make(i ? "h3" : "h2", ...inline(part.title, go)), ...part.blocks.map((b) => blockElement(b, go)));
        s.dataset.part = part.id;
        return s;
      }),
    );
    if (terms.length) markIn(article, terms);
    let target = article.querySelector<HTMLElement>(`[data-part="${CSS.escape(id)}"]`);
    if (line && target) {
      const words = line.words.join("");
      target = [...target.querySelectorAll<HTMLElement>("p, li, tr, blockquote")].find((el) => wordsOf(el.innerText).join("") === words) ?? target;
    }
    // The picture sizes are not known yet, so go there again as they load.
    const place = () => {
      if (!target) return;
      const top = target.getBoundingClientRect().top - article.getBoundingClientRect().top + article.scrollTop;
      article.scrollTop = target.dataset.part === topic.id ? 0 : top - (line ? 60 : 12);
    };
    place();
    let still = true;
    for (const ev of ["wheel", "pointerdown", "keydown"]) article.addEventListener(ev, () => (still = false), { once: true });
    article.querySelectorAll("img").forEach((img) => img.addEventListener("load", () => still && target?.isConnected && place()));
  };

  const welcome = () => {
    current = "";
    const ul = make("ul");
    ul.className = "help-questions";
    for (const [question, id] of QUESTIONS) ul.append(make("li", button(question, () => go.topic(id))));
    article.replaceChildren(make("h2", "What do you need help with?"), make("p", "Search at the top left, pick a topic from the list, or start here:"), ul);
    article.scrollTop = 0;
  };

  const pick = (i: number) => {
    picked = i;
    const { entry, line, inTitle } = hits[i];
    show(entry.part.id, termsOf(input.value), inTitle ? null : line);
    list.querySelectorAll("button").forEach((b, n) => {
      b.classList.toggle("active", n === i);
      if (n === i) b.scrollIntoView({ block: "nearest" });
    });
  };

  const drawList = () => {
    if (!input.value.trim()) {
      hits = [];
      list.replaceChildren(
        ...groups.flatMap(([name, group]) => [
          make("h3", name),
          ...group.map((t) => {
            const b = button(t.title, () => go.topic(t.id));
            b.classList.toggle("active", t.id === current);
            return b;
          }),
        ]),
      );
      return;
    }
    hits = search(entries, input.value);
    const terms = termsOf(input.value);
    list.replaceChildren(
      ...hits.map(({ entry, line }, i) => {
        const b = button("", () => pick(i));
        b.className = "help-hit";
        b.append(make("b", ...marked(plain(entry.part.title), terms)));
        if (entry.part.id !== entry.topic.id) b.append(make("small", entry.topic.title));
        if (line) b.append(make("span", ...marked(snippet(line.text, terms), terms)));
        return b;
      }),
    );
    if (hits.length) return pick(0);
    list.append(Object.assign(make("p", "Nothing found. Try another word, or clear the search to see all topics."), { className: "modal-note" }));
  };

  input.addEventListener("input", () => {
    if (!input.value.trim()) welcome();
    drawList();
  });
  input.addEventListener("keydown", (e) => {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step || !hits.length) return;
    e.preventDefault();
    pick(Math.min(hits.length - 1, Math.max(0, picked + step)));
  });

  const side = make("div", input, list);
  side.className = "help-side";
  d.body.classList.add("help-body");
  d.body.append(side, article);
  d.buttons.append(
    button("Open in the browser", () => void invoke("open_project_page", { page: "guide" }).catch(fail), false, "The same guide on Scrift's web page"),
    button("Close", d.close, true),
  );
  showTopic = go.topic;
  if (at) show(at);
  else welcome();
  drawList();
  input.focus();
}
