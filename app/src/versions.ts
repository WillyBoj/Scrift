// File → Version history: earlier versions of the document, what changed
// since, restoring one or saving it as a file; and how backup copies are made.

import { invoke } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import type { JSONContent } from "@tiptap/core";
import { button, check, dialog, field, select, textInput } from "./ui";

type Version = { id: string; at: number; kind: "auto" | "named" | "restore"; name: string; words: number };
type BackupSettings = { on: boolean; formats: string[]; folder: string; when: string; keep: number };
type BackupInfo = { settings: BackupSettings; last: number | null; folder: string | null; problem: string };

export type VersionDeps = {
  /** The text as it is now. */
  current: () => JSONContent;
  /** Sends the latest text to the working copy. */
  sync: () => Promise<void>;
  /** Restores a version and shows it. */
  restore: (id: string) => Promise<void>;
  /** Where to suggest saving, without its ending. */
  basePath: () => string;
  isCv: () => boolean;
  status: (text: string, error?: boolean) => void;
};

const el = <K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}) => Object.assign(document.createElement(tag), props);

function clock(at: number) {
  return new Date(at * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
}

function dayName(at: number) {
  const d = new Date(at * 1000);
  const start = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const days = Math.round((start(new Date()) - start(d)) / 86_400_000);
  if (days === 0) return "Today";
  if (days === 1) return "Yesterday";
  return d.toLocaleDateString("en-GB", { weekday: "short", day: "numeric", month: "long", year: "numeric" });
}

// ---- What changed ----

const LINES = new Set(["paragraph", "heading", "title", "tableCaption", "typstBlock", "latexCode"]);

/** The document as lines of text, one per paragraph, heading, cell or item. */
export function linesOf(doc: JSONContent): string[] {
  const out: string[] = [];
  const inline = (n: JSONContent): string => {
    if (n.type === "text") return n.marks?.some((m) => m.type === "deletion") ? "" : (n.text ?? "");
    if (n.type === "citation") return `[${((n.attrs?.keys as string[]) ?? []).join("; ")}]`;
    if (n.type === "crossRef") return "[reference]";
    if (n.type === "mathInline") return String(n.attrs?.math ?? "");
    if (n.type === "hardBreak") return " ";
    return (n.content ?? []).map(inline).join("");
  };
  const walk = (n: JSONContent) => {
    const kids = n.content ?? [];
    if (n.type === "figure") out.push(`[Figure] ${kids.map(inline).join("")}`.trim());
    else if (n.type === "mathBlock") out.push(`[Equation] ${n.attrs?.math ?? ""}`);
    else if (n.type === "rCode") out.push(...kids.map(inline).join("").split("\n").filter((l) => l.trim()));
    else if (n.type === "rOutput") out.push(...String(n.attrs?.text ?? "").split("\n").filter((l) => l.trim()));
    else if (n.type === "frontPage" || n.type === "cv") {
      // Forms: every filled-in field is a line.
      const raw = n.attrs?.fields ?? n.attrs?.data;
      const fields = (v: unknown) => {
        if (typeof v === "string") v.trim() && out.push(v.trim());
        else if (v && typeof v === "object") Object.values(v).forEach(fields);
      };
      try {
        fields(typeof raw === "string" ? JSON.parse(raw) : raw);
      } catch {
        /* not readable: nothing to show */
      }
    } else if (LINES.has(n.type ?? "")) {
      const line = kids.map(inline).join("").trim();
      if (line) out.push(line);
    } else kids.forEach(walk);
  };
  walk(doc);
  return out;
}

export type Piece<T> = { op: "same" | "gone" | "new"; items: T[] };

/** The difference between two lists (longest common subsequence, after taking the equal ends off). */
export function diff<T>(a: T[], b: T[]): Piece<T>[] {
  const out: Piece<T>[] = [];
  const add = (op: Piece<T>["op"], items: T[]) => {
    if (!items.length) return;
    const last = out[out.length - 1];
    if (last?.op === op) last.items.push(...items);
    else out.push({ op, items: [...items] });
  };
  let start = 0;
  while (start < a.length && start < b.length && a[start] === b[start]) start++;
  let end = 0;
  while (end < a.length - start && end < b.length - start && a[a.length - 1 - end] === b[b.length - 1 - end]) end++;
  add("same", a.slice(0, start));
  const x = a.slice(start, a.length - end);
  const y = b.slice(start, b.length - end);
  if (x.length * y.length > 4_000_000) {
    // Too much to compare closely: all of it changed.
    add("gone", x);
    add("new", y);
  } else {
    const w = y.length + 1;
    const len = new Uint32Array((x.length + 1) * w);
    for (let i = x.length - 1; i >= 0; i--) for (let j = y.length - 1; j >= 0; j--) len[i * w + j] = x[i] === y[j] ? len[(i + 1) * w + j + 1] + 1 : Math.max(len[(i + 1) * w + j], len[i * w + j + 1]);
    let i = 0;
    let j = 0;
    while (i < x.length || j < y.length) {
      if (i < x.length && j < y.length && x[i] === y[j]) {
        add("same", [x[i]]);
        i++;
        j++;
      } else if (i < x.length && (j >= y.length || len[(i + 1) * w + j] >= len[i * w + j + 1])) add("gone", [x[i++]]);
      else add("new", [y[j++]]);
    }
  }
  add("same", a.slice(a.length - end));
  return out;
}

/** Shows what changed from `before` to `now`: changed paragraphs with their words marked, and a little around them. */
function showChanges(before: string[], now: string[]) {
  const box = el("div", { className: "vh-diff" });
  const pieces = diff(before, now);
  if (pieces.every((p) => p.op === "same")) {
    box.append(el("p", { className: "bs-lead", textContent: "The text is the same as it is now. The layout, comments or references may differ." }));
    return box;
  }
  const line = (cls: string, text: string) => el("p", { className: cls, textContent: text });
  for (let i = 0; i < pieces.length; i++) {
    const p = pieces[i];
    if (p.op === "same") {
      const first = i > 0 ? p.items.slice(0, 1) : [];
      const last = i < pieces.length - 1 ? p.items.slice(Math.max(first.length, p.items.length - 1)) : [];
      first.forEach((t) => box.append(line("vh-same", t)));
      if (p.items.length > first.length + last.length) box.append(el("div", { className: "vh-gap", textContent: "⋯" }));
      last.forEach((t) => box.append(line("vh-same", t)));
      continue;
    }
    const next = pieces[i + 1];
    if (p.op === "gone" && next?.op === "new") {
      // Paragraphs rewritten: pair them up and mark the words.
      const n = Math.max(p.items.length, next.items.length);
      for (let k = 0; k < n; k++) {
        const [was, is] = [p.items[k], next.items[k]];
        if (was === undefined) box.append(line("vh-new", is));
        else if (is === undefined) box.append(line("vh-gone", was));
        else {
          const row = el("p");
          for (const w of diff(was.split(/(\s+)/), is.split(/(\s+)/))) {
            const text = w.items.join("");
            row.append(w.op === "same" ? text : el(w.op === "gone" ? "del" : "ins", { textContent: text }));
          }
          box.append(row);
        }
      }
      i++;
    } else p.items.forEach((t) => box.append(line(p.op === "gone" ? "vh-gone" : "vh-new", t)));
  }
  return box;
}

// ---- The page ----

export async function showVersions(page: HTMLElement, deps: VersionDeps) {
  await deps.sync();
  page.replaceChildren(el("h1", { textContent: "Version history" }));
  page.append(
    el("p", {
      className: "bs-lead",
      textContent: "Scrift keeps earlier versions by itself while you work and when you close. They stay on this computer and are not part of the .scrift file, so sending the file never sends old drafts.",
    }),
  );
  const top = el("div", { className: "row-tight vh-top" });
  const name = textInput("", "Name, such as Sent to supervisor");
  name.setAttribute("aria-label", "Name of the version");
  const keep = async () => {
    try {
      await deps.sync();
      await invoke("keep_version", { name: name.value.trim() || "Saved by me" });
      name.value = "";
      deps.status("The version was saved.");
      await refresh();
    } catch (e) {
      deps.status(String(e), true);
    }
  };
  name.addEventListener("keydown", (e) => e.key === "Enter" && void keep());
  top.append(name, button("Save a version now", () => void keep(), true));
  page.append(top);

  const cols = el("div", { className: "vh-cols" });
  const list = el("div", { className: "vh-list" });
  list.setAttribute("role", "listbox");
  list.setAttribute("aria-label", "Versions");
  const detail = el("div", { className: "vh-detail" });
  cols.append(list, detail);
  page.append(cols);
  let picked = "";
  let shared = false;

  async function refresh() {
    const found = await invoke<{ versions: Version[]; shared: boolean }>("list_versions").catch((e) => {
      deps.status(String(e), true);
      return { versions: [], shared: false };
    });
    shared = found.shared;
    const versions = found.versions.reverse();
    list.replaceChildren();
    if (!versions.length) {
      list.append(el("p", { className: "bs-lead", textContent: "No versions yet. The first one is kept as you write." }));
      detail.replaceChildren();
      return;
    }
    let day = "";
    for (const v of versions) {
      if (dayName(v.at) !== day) list.append(el("h3", { textContent: (day = dayName(v.at)) }));
      const b = el("button", { className: "vh-row" + (v.id === picked ? " active" : "") });
      b.setAttribute("role", "option");
      b.setAttribute("aria-selected", String(v.id === picked));
      const label = v.name || (v.kind === "restore" ? "Before restoring a version" : "");
      b.append(el("span", { className: "vh-time", textContent: clock(v.at) }));
      if (label) b.append(el("b", { textContent: label }));
      if (!deps.isCv()) b.append(el("span", { className: "vh-words", textContent: `${v.words.toLocaleString("en-GB")} words` }));
      b.onclick = () => {
        picked = v.id;
        list.querySelectorAll(".vh-row").forEach((r) => {
          r.classList.toggle("active", r === b);
          r.setAttribute("aria-selected", String(r === b));
        });
        void show(v);
      };
      list.append(b);
    }
    const now = versions.find((v) => v.id === picked);
    if (now) void show(now);
    else detail.replaceChildren(el("p", { className: "bs-lead", textContent: "Pick a version to see what has changed since." }));
  }

  async function show(v: Version) {
    detail.replaceChildren(el("h2", { textContent: v.name || `${dayName(v.at)} ${clock(v.at)}` }));
    const act = (f: () => Promise<unknown>) => () => void f().catch((e) => deps.status(String(e), true));
    const row = el("div", { className: "row-tight" });
    const restore = button(
      "Restore this version",
      act(async () => {
        const yes = await ask("The document goes back to this version. The text as it is now is kept as a version, so you can go back to it.", { title: "Restore this version?", okLabel: "Restore", cancelLabel: "Cancel" });
        if (yes) await deps.restore(v.id);
      }),
      true,
    );
    restore.disabled = shared;
    if (shared) restore.title = "This document is edited together with others. Save the version as a file instead.";
    const more = select([["", "Save as a file…"], ["scrift", "Scrift document"], ["pdf", "PDF"], ...(deps.isCv() ? [] : ([["docx", "Word document"]] as [string, string][]))], "");
    more.setAttribute("aria-label", "Save this version as a file");
    more.addEventListener("change", () => {
      const format = more.value;
      more.value = "";
      act(async () => {
        const day = new Date(v.at * 1000).toLocaleDateString("sv-SE");
        const path = await save({ title: "Save this version as", defaultPath: `${deps.basePath()} ${(v.name || day).replace(/[\\/:*?"<>|]/g, "-")}.${format}`, filters: [{ name: format === "scrift" ? "Scrift document" : format === "pdf" ? "PDF" : "Word document", extensions: [format] }] });
        if (!path) return;
        deps.status("Saving the version…");
        deps.status(`Saved as ${await invoke<string>("save_version_as", { id: v.id, path, format })}`);
      })();
    });
    row.append(
      restore,
      more,
      button("Name…", () => {
        const d = dialog("Name this version", { note: "Versions with a name are kept until you delete them." });
        const input = textInput(v.name, "Sent to supervisor");
        const ok = act(async () => {
          await invoke("rename_version", { id: v.id, name: input.value });
          d.close();
          await refresh();
        });
        input.addEventListener("keydown", (e) => e.key === "Enter" && ok());
        d.body.append(field("Name", input));
        d.buttons.append(button("Cancel", d.close), button("Save", ok, true));
        input.focus();
      }),
      button(
        "Delete",
        act(async () => {
          if (!(await ask("This version is deleted for good. The document itself is not changed.", { title: "Delete this version?", kind: "warning", okLabel: "Delete", cancelLabel: "Cancel" }))) return;
          await invoke("delete_version", { id: v.id });
          picked = "";
          await refresh();
        }),
      ),
    );
    detail.append(row);
    const body = el("div", {});
    body.append(el("h3", { textContent: "Changed since then" }), el("p", { className: "modal-note vh-key", innerHTML: "<ins>Added since</ins> <del>Removed since</del>" }));
    detail.append(body);
    try {
      const text = await invoke<JSONContent>("version_text", { id: v.id });
      if (picked === v.id && body.isConnected) body.append(showChanges(linesOf(text), linesOf(deps.current())));
    } catch (e) {
      body.append(el("p", { className: "bs-lead", textContent: String(e) }));
    }
  }

  page.append(await backups(deps));
  await refresh();
}

// ---- Backup copies ----

async function backups(deps: VersionDeps) {
  const box = el("section", { className: "vh-backup" });
  const info = await invoke<BackupInfo>("backup_info").catch(() => null);
  if (!info) return box;
  let s = info.settings;
  box.append(el("h2", { textContent: "Backup copies" }));
  box.append(el("p", { className: "bs-lead", textContent: "Ordinary files in a folder you choose, for example on another drive or in OneDrive. These settings are for all your documents." }));

  const rest = el("fieldset", { className: "vh-set" });
  const store = async () => {
    try {
      s = await invoke<BackupSettings>("set_backup_settings", { settings: s });
    } catch (e) {
      deps.status(String(e), true);
    }
    rest.disabled = !s.on;
    folder.textContent = s.folder;
    formats.forEach(({ input }, i) => (input.checked = s.formats.includes(kinds[i][0])));
  };
  const on = check("Make backup copies", s.on, (v) => ((s.on = v), void store()));
  const kinds: [string, string, string][] = [
    ["scrift", "Scrift", "Everything, to go on working from"],
    ["pdf", "PDF", "The finished pages, to read anywhere"],
    ["docx", "Word", "An editable Word copy"],
  ];
  const formats = kinds.map(([id, label, title]) =>
    check(label, s.formats.includes(id), (v) => {
      s.formats = v ? [...s.formats, id] : s.formats.filter((f) => f !== id);
      void store();
    }, title),
  );
  const as = el("div", { className: "row-tight" });
  as.append(...formats.map((f) => f.label));
  const row = (label: string, ...content: (HTMLElement | string)[]) => {
    const r = el("div", { className: "vh-setting" });
    const c = el("div", { className: "row-tight" });
    c.append(...content);
    r.append(el("span", { textContent: label }), c);
    rest.append(r);
  };
  const when = select([["close", "Each time I close the document"], ["hour", "Every hour while I work, and when I close"], ["day", "Once a day"]], s.when);
  when.setAttribute("aria-label", "How often");
  when.addEventListener("change", () => ((s.when = when.value), void store()));
  const keep = select([["5", "The newest 5"], ["10", "The newest 10"], ["30", "The newest 30"], ["100", "The newest 100"], ["0", "All of them"]], String(s.keep));
  keep.setAttribute("aria-label", "How many to keep");
  keep.addEventListener("change", () => ((s.keep = Number(keep.value)), void store()));
  const folder = el("span", { className: "info-path", textContent: s.folder });
  row("Save as", as);
  row("How often", when);
  row("Keep of each document", keep);
  row(
    "Folder",
    folder,
    button("Choose…", () => {
      void open({ directory: true, multiple: false, title: "Folder for backup copies", defaultPath: s.folder }).then((dir) => {
        if (typeof dir !== "string") return;
        s.folder = dir;
        void store();
      });
    }),
  );
  const last = el("span", { className: "modal-note" });
  const tell = (i: BackupInfo) => {
    last.textContent = i.problem || (i.last ? `Last copy of this document: ${dayName(i.last)} ${clock(i.last)}` : "No copy of this document yet");
    last.classList.toggle("error", !!i.problem);
    show.hidden = !i.folder;
    show.onclick = () => void invoke("open_file", { path: i.folder }).catch((e) => deps.status(String(e), true));
  };
  const show = button("Open the folder", () => {});
  const now = button("Make a copy now", () => {
    now.disabled = true;
    deps.status("Making a backup copy…");
    void deps
      .sync()
      .then(() => invoke<string[]>("back_up_now"))
      .then((files) => deps.status(`Backup saved: ${files.length === 1 ? files[0] : `${files.length} files`}`))
      .catch((e) => deps.status(String(e), true))
      .then(async () => {
        now.disabled = false;
        const i = await invoke<BackupInfo>("backup_info").catch(() => null);
        if (i) tell(i);
      });
  });
  row("", now, show, last);
  tell(info);
  rest.disabled = !s.on;
  box.append(on.label, rest);
  return box;
}

/** Tells about a backup that failed when the document was last closed. */
export async function warnAboutBackup(status: VersionDeps["status"]) {
  const info = await invoke<BackupInfo>("backup_info").catch(() => null);
  if (info?.settings.on && info.problem) status(`Last time: ${info.problem} (File → Version history)`, true);
}
