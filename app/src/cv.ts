// CVs (File → New CV): the document holds one `cv` block with the content
// once and one or more versions, each with its own layout and its own
// choice of what is shown (core/src/cv.rs does the typesetting). In a CV
// the editor page is replaced by a form (Content) and the version's
// settings (Layout); the preview shows the typeset CV as usual.

import { Node as TiptapNode, type Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { openCropDialog, type Crop } from "./crop";
import { thumbnailUrl, type AssetInfo } from "./library";
import { sure } from "./ui";

export interface CvItem {
  id: string;
  title?: string;
  organisation?: string;
  place?: string;
  from?: string;
  to?: string;
  details?: string;
  years?: string;
  level?: string;
}

export interface CvSection {
  id: string;
  kind: string;
  title: string;
  text?: string;
  items: CvItem[];
  keys?: string[];
  ownName?: string;
  byYear?: boolean;
}

export interface CvContact {
  kind: string;
  value: string;
}

export interface CvLayout {
  design: string;
  arrangement: string;
  sidebarWidth: number;
  sidebarStyle: string;
  sidebarColor: string;
  accent: string;
  highlight?: string;
  main: string[];
  side: string[];
  header: string;
  headerFill?: boolean;
  headerAlign?: string;
  nameStyle: string;
  photo: string;
  photoPlace: string;
  contactStyle: string;
  headingStyle: string;
  dates: string;
  timeline?: boolean;
  skills: string;
  skillYears: boolean;
  headingFont: string;
  bodyFont: string;
  fontSize: number;
  spacing: string;
  paper: string;
}

export interface CvVersion {
  name: string;
  layout: CvLayout;
  hidden: string[];
}

export interface CvData {
  content: { name: string; headline: string; photo: string; contacts: CvContact[]; sections: CvSection[] };
  versions: CvVersion[];
  active: number;
}

/** The same designs, in the same order, as core/src/cv.rs, each with a small picture for the ribbon. */
export const CV_DESIGNS = [
  { id: "contrast", name: "Contrast", about: "Dark labels with a splash of amber, and a raised box on the right with the photo standing on it",
    picture: '<svg class="cv-mini cv-contrast" viewBox="0 0 34 44" aria-hidden="true"><rect class="main" x="3" y="3.5" width="8" height="4.4"/><rect class="ink" x="12" y="4.2" width="9" height="3"/><rect class="line" x="3" y="10" width="16" height="1.3"/><rect class="main" x="3" y="15" width="7" height="2.6"/><rect class="accent" x="10" y="16.9" width="10" height="0.7"/><rect class="line" x="3" y="19.4" width="17" height="1.3"/><rect class="line" x="3" y="22" width="17" height="1.3"/><rect class="line" x="3" y="24.6" width="17" height="1.3"/><rect class="main" x="3" y="29" width="7" height="2.6"/><rect class="accent" x="10" y="30.9" width="10" height="0.7"/><rect class="line" x="3" y="33.4" width="17" height="1.3"/><rect class="line" x="3" y="36" width="17" height="1.3"/><rect class="line" x="3" y="38.6" width="17" height="1.3"/><rect class="accent" x="23.8" y="15.8" width="8.2" height="25.2"/><rect class="side" x="23" y="15" width="8" height="25"/><circle class="main" cx="27" cy="15" r="3.4"/><rect class="line" x="24.4" y="21" width="5.2" height="1.3"/><rect class="line" x="24.4" y="23.6" width="5.2" height="1.3"/><rect class="line" x="24.4" y="28" width="5.2" height="0.6"/><circle class="accent" cx="27.9" cy="28.3" r="0.9"/><rect class="line" x="24.4" y="31" width="5.2" height="0.6"/><circle class="accent" cx="26.4" cy="31.3" r="0.9"/><rect class="line" x="24.4" y="34" width="5.2" height="0.6"/><circle class="accent" cx="28.799999999999997" cy="34.3" r="0.9"/></svg>' },
  { id: "monogram", name: "Monogram", about: "Your initials (or photo) in a square, and numbered section names in a wide left margin",
    picture: '<svg class="cv-mini cv-monogram" viewBox="0 0 34 44" aria-hidden="true"><rect class="main" x="3" y="3.5" width="8" height="8"/><rect class="dot" x="5" y="6.6" width="4" height="1.8"/><rect class="main" x="13.5" y="4.5" width="12" height="3"/><rect class="line" x="13.5" y="9.6" width="16" height="1.3"/><rect class="main" x="3" y="15" width="28" height="0.5"/><rect class="accent" x="3" y="16.8" width="3" height="1.5"/><rect class="main" x="3" y="19.2" width="6.5" height="1.5"/><rect class="line" x="13.5" y="17" width="17.5" height="1.3"/><rect class="line" x="13.5" y="19.6" width="17.5" height="1.3"/><rect class="line" x="13.5" y="22.2" width="17.5" height="1.3"/><rect class="main" x="3" y="25" width="28" height="0.5"/><rect class="accent" x="3" y="26.8" width="3" height="1.5"/><rect class="main" x="3" y="29.2" width="6.5" height="1.5"/><rect class="line" x="13.5" y="27" width="17.5" height="1.3"/><rect class="line" x="13.5" y="29.6" width="17.5" height="1.3"/><rect class="line" x="13.5" y="32.2" width="17.5" height="1.3"/><rect class="main" x="3" y="35" width="28" height="0.5"/><rect class="accent" x="3" y="36.8" width="3" height="1.5"/><rect class="main" x="3" y="39.2" width="6.5" height="1.5"/><rect class="line" x="13.5" y="37" width="17.5" height="1.3"/><rect class="line" x="13.5" y="39.6" width="17.5" height="1.3"/><rect class="line" x="13.5" y="42.2" width="17.5" height="1.3"/></svg>' },
  { id: "poster", name: "Poster", about: "A very large name on a block of colour with the photo out to the edge, and two columns below",
    picture: '<svg class="cv-mini cv-poster" viewBox="0 0 34 44" aria-hidden="true"><rect class="main" x="0" y="0" width="34" height="15"/><rect class="dot" x="3" y="2.6" width="11" height="3.4"/><rect class="dot" x="3" y="6.8" width="14" height="3.4"/><rect class="accent" x="3" y="11.4" width="9" height="1.8"/><rect class="side" x="24" y="0" width="10" height="15"/><circle class="ink" cx="29" cy="6" r="2.6"/><rect class="ink" x="25.4" y="9.6" width="7.2" height="5.4" rx="2.4"/><rect class="main" x="3" y="18" width="16" height="0.9"/><rect class="main" x="3" y="19.8" width="8" height="2"/><rect class="line" x="3" y="23.2" width="16" height="1.3"/><rect class="line" x="3" y="25.6" width="16" height="1.3"/><rect class="line" x="3" y="28" width="16" height="1.3"/><rect class="main" x="3" y="31" width="16" height="0.9"/><rect class="main" x="3" y="32.8" width="8" height="2"/><rect class="line" x="3" y="36.2" width="16" height="1.3"/><rect class="line" x="3" y="38.6" width="16" height="1.3"/><rect class="line" x="3" y="41" width="16" height="1.3"/><rect class="main" x="21.5" y="18" width="9.5" height="0.9"/><rect class="main" x="21.5" y="19.8" width="6" height="2"/><rect class="line" x="21.5" y="23.2" width="9.5" height="1.3"/><rect class="main" x="21.5" y="26.5" width="9.5" height="0.9"/><rect class="main" x="21.5" y="28.3" width="6" height="2"/><rect class="line" x="21.5" y="31.7" width="9.5" height="1.3"/><rect class="main" x="21.5" y="35" width="9.5" height="0.9"/><rect class="main" x="21.5" y="36.8" width="6" height="2"/><rect class="line" x="21.5" y="40.2" width="9.5" height="1.3"/></svg>' },
  { id: "ribbon", name: "Ribbon", about: "A dark column down the left, crossed by a ribbon with your name, and a timeline of jobs",
    picture: '<svg class="cv-mini cv-ribbon" viewBox="0 0 34 44" aria-hidden="true"><rect class="main" x="0" y="0" width="12" height="44"/><rect class="accent" x="0" y="4" width="34" height="9"/><rect class="ink" x="14.5" y="5.8" width="12" height="2.6"/><rect class="ink" x="14.5" y="9.8" width="9" height="1"/><circle class="side" cx="6" cy="13" r="3.6"/><rect class="dot" x="2.4" y="20" width="7.2" height="1"/><rect class="dot" x="2.4" y="22.6" width="7.2" height="1"/><rect class="dot" x="2.4" y="25.2" width="7.2" height="1"/><rect class="dot" x="2.4" y="31" width="7.2" height="1"/><rect class="dot" x="2.4" y="33.6" width="7.2" height="1"/><rect class="dot" x="2.4" y="36.2" width="7.2" height="1"/><rect class="main" x="14.5" y="16.5" width="8" height="1.8"/><rect class="line" x="14.5" y="20" width="16.5" height="1.3"/><rect class="line" x="14.5" y="22.4" width="16.5" height="1.3"/><rect class="accent" x="17.6" y="27" width="0.6" height="14"/><circle class="accent" cx="17.9" cy="27.5" r="1.2"/><rect class="ink" x="20.5" y="26.7" width="7" height="1.5"/><rect class="line" x="20.5" y="29.5" width="10.5" height="1.3"/><rect class="line" x="20.5" y="31.7" width="10.5" height="1.3"/><circle class="accent" cx="17.9" cy="36" r="1.2"/><rect class="ink" x="20.5" y="35.2" width="7" height="1.5"/><rect class="line" x="20.5" y="38" width="10.5" height="1.3"/><rect class="line" x="20.5" y="40.2" width="10.5" height="1.3"/></svg>' },
  { id: "margin", name: "Margin", about: "Section names in a left margin with thin rules, no photo; calm and roomy",
    picture: '<svg class="cv-mini" viewBox="0 0 34 44" aria-hidden="true"><rect class="ink" x="3" y="4" width="14" height="3"/><rect class="ink" x="3" y="11" width="28" height="0.7"/><rect class="ink" x="3" y="14" width="6" height="1.6"/><rect class="line" x="12" y="14" width="19" height="1.5"/><rect class="line" x="12" y="17" width="19" height="1.5"/><rect class="line" x="12" y="20" width="19" height="1.5"/><rect class="ink" x="3" y="22" width="28" height="0.7"/><rect class="ink" x="3" y="25" width="6" height="1.6"/><rect class="line" x="12" y="25" width="19" height="1.5"/><rect class="line" x="12" y="28" width="19" height="1.5"/><rect class="line" x="12" y="31" width="19" height="1.5"/><rect class="ink" x="3" y="33" width="28" height="0.7"/><rect class="ink" x="3" y="36" width="6" height="1.6"/><rect class="line" x="12" y="36" width="19" height="1.5"/><rect class="line" x="12" y="39" width="19" height="1.5"/><rect class="line" x="12" y="42" width="19" height="1.5"/></svg>' },
  { id: "bold", name: "Bold", about: "A large name in black, two columns and big headings with a thick rule, no photo",
    picture: '<svg class="cv-mini" viewBox="0 0 34 44" aria-hidden="true"><rect class="ink" x="3" y="4" width="24" height="6"/><rect class="ink" x="3" y="14" width="13" height="1.8"/><rect class="line" x="3" y="18" width="13" height="1.5"/><rect class="line" x="3" y="21" width="13" height="1.5"/><rect class="line" x="3" y="24" width="13" height="1.5"/><rect class="ink" x="3" y="28" width="13" height="1.8"/><rect class="line" x="3" y="32" width="13" height="1.5"/><rect class="line" x="3" y="35" width="13" height="1.5"/><rect class="line" x="3" y="38" width="13" height="1.5"/><rect class="ink" x="18" y="14" width="13" height="1.8"/><rect class="line" x="18" y="18" width="13" height="1.5"/><rect class="line" x="18" y="21" width="13" height="1.5"/><rect class="line" x="18" y="24" width="13" height="1.5"/><rect class="ink" x="18" y="28" width="13" height="1.8"/><rect class="line" x="18" y="32" width="13" height="1.5"/><rect class="line" x="18" y="35" width="13" height="1.5"/><rect class="line" x="18" y="38" width="13" height="1.5"/></svg>' },
];

const SECTION_KINDS: [string, string, string][] = [
  ["entries", "Entries", "Experience, education, positions: dates, role, place and details"],
  ["text", "Text", "A profile or a few lines about you"],
  ["skills", "Skills", "Skills, with years of experience if you like"],
  ["languages", "Languages", "Languages and how well you speak them"],
  ["list", "Short list", "A year and a line: awards, courses, grants"],
  ["publications", "Publications", "From the reference library, newest first"],
];

const CONTACT_KINDS: [string, string][] = [
  ["email", "Email"],
  ["phone", "Phone"],
  ["place", "Address"],
  ["web", "Website"],
  ["linkedin", "LinkedIn"],
  ["github", "GitHub"],
  ["orcid", "ORCID"],
];

/** The section id of the contact details placed as a section. */
const CONTACT = "contact";

/** The `cv` block: an atom holding the CV as JSON. Shown only as a small
 * card if a CV is ever opened outside CV mode. */
export const CvBlock = TiptapNode.create({
  name: "cv",
  group: "block",
  atom: true,
  selectable: true,
  draggable: false,
  addAttributes: () => ({ data: { default: "{}" } }),
  parseHTML: () => [{ tag: "div[data-cv]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", { "data-cv": "", class: "cv-card", ...HTMLAttributes }, "CV"],
});

/** Whether the document is a CV. */
export function isCv(editor: Editor) {
  return editor.state.doc.firstChild?.type.name === "cv";
}

const newId = () => Math.random().toString(36).slice(2, 9);

function parse(json: string): CvData | null {
  try {
    const v = JSON.parse(json || "{}");
    if (!v || typeof v !== "object" || !v.content || !Array.isArray(v.versions) || !v.versions.length) return null;
    v.content.contacts ??= [];
    v.content.sections ??= [];
    for (const s of v.content.sections) s.items ??= [];
    for (const ver of v.versions) {
      ver.hidden ??= [];
      ver.layout.main ??= [];
      ver.layout.side ??= [];
    }
    if (!(v.active >= 0 && v.active < v.versions.length)) v.active = 0;
    return v as CvData;
  } catch {
    return null;
  }
}

// ---- Small DOM helpers ----

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> & { cls?: string } = {}, ...children: (Node | string | null | undefined | false)[]) {
  const e = document.createElement(tag);
  const { cls, ...rest } = props as { cls?: string };
  if (cls) e.className = cls;
  Object.assign(e, rest);
  for (const c of children) if (c) e.append(c as never);
  return e;
}

function field(label: string, input: HTMLElement, hint?: string) {
  const l = el("label", { cls: "cv-field" }, el("span", { textContent: label }), input);
  if (hint) l.title = hint;
  return l;
}

function text(value: string | undefined, onInput: (v: string) => void, placeholder = "") {
  const i = el("input", { value: value ?? "", placeholder });
  i.addEventListener("input", () => onInput(i.value));
  return i;
}

function area(value: string | undefined, onInput: (v: string) => void, placeholder = "", rows = 3) {
  const t = el("textarea", { value: value ?? "", placeholder, rows });
  t.addEventListener("input", () => onInput(t.value));
  return t;
}

function select(value: string, options: [string, string][], onChange: (v: string) => void) {
  const s = el("select");
  for (const [v, label] of options) s.append(el("option", { value: v, textContent: label }));
  s.value = value;
  s.addEventListener("change", () => onChange(s.value));
  return s;
}

function check(value: boolean, label: string, onChange: (v: boolean) => void, title = "") {
  const c = el("input", { type: "checkbox", checked: value });
  c.addEventListener("change", () => onChange(c.checked));
  return el("label", { cls: "cv-check", title }, c, label);
}

function button(label: string, title: string, onClick: () => void, cls = "small") {
  const b = el("button", { cls, textContent: label, title });
  b.addEventListener("click", (e) => {
    e.preventDefault();
    onClick();
  });
  return b;
}

function move<T>(list: T[], i: number, by: number) {
  const j = i + by;
  if (j < 0 || j >= list.length) return;
  [list[i], list[j]] = [list[j], list[i]];
}

/** What the CV pane needs from the rest of the app. */
export interface CvContext {
  editor: Editor;
  setStatus: (msg: string, error?: boolean) => void;
  /** Asks for a picture and copies it into the document; its path. */
  pickPicture: (title: string) => Promise<string | null>;
  /** The image library changed (a crop). */
  assetsChanged: () => void;
  /** Typesets now (after a crop, which the document does not show). */
  recompile: () => void;
}

/**
 * The CV pane: the form and the layout of the version shown. Kept in step
 * with the `cv` block: every change is written back to it (so Undo, saving
 * and editing together work as for any edit), and changes from elsewhere
 * (Undo, a co-author) redraw the pane.
 */
export class CvPane {
  private ctx: CvContext;
  private root: HTMLElement;
  private data: CvData | null = null;
  private written = "";
  private view: "content" | "layout" = "content";
  private fonts: string[] = [];
  private refs: { key: string; authors: string; year: number | null; title: string }[] = [];
  private open = new Set<string>();

  constructor(root: HTMLElement, ctx: CvContext) {
    this.root = root;
    this.ctx = ctx;
  }

  /** The CV block's position and its data. */
  private block(): { pos: number; json: string } | null {
    const first = this.ctx.editor.state.doc.firstChild;
    if (first?.type.name !== "cv") return null;
    return { pos: 0, json: first.attrs.data as string };
  }

  /** Reads the block again; redraws when it changed elsewhere. */
  sync(force = false) {
    const b = this.block();
    if (!b) {
      this.data = null;
      return;
    }
    if (!force && b.json === this.written) return;
    this.written = b.json;
    this.data = parse(b.json);
    this.render();
    if (!this.fonts.length) void invoke<string[]>("list_fonts").then((f) => (this.fonts = f)).catch(() => {});
  }

  get version(): CvVersion | null {
    return this.data ? this.data.versions[this.data.active] : null;
  }

  /** Writes the data back to the block. `redraw` after changes to the
   * form's shape (added, removed or moved parts). */
  commit(redraw = false) {
    const b = this.block();
    if (!b || !this.data) return;
    const json = JSON.stringify(this.data);
    if (json === b.json) return;
    this.written = json;
    const { editor } = this.ctx;
    editor.view.dispatch(editor.state.tr.setNodeMarkup(b.pos, undefined, { data: json }));
    if (redraw) this.render();
  }

  // ---- Versions (the CV ribbon tab) ----

  versionNames() {
    return this.data?.versions.map((v) => v.name) ?? [];
  }

  get activeIndex() {
    return this.data?.active ?? 0;
  }

  setActive(i: number) {
    if (!this.data || i < 0 || i >= this.data.versions.length) return;
    this.data.active = i;
    this.commit(true);
  }

  addVersion(name: string) {
    if (!this.data || !this.version) return;
    const copy: CvVersion = structuredClone(this.version);
    copy.name = name;
    this.data.versions.push(copy);
    this.data.active = this.data.versions.length - 1;
    this.commit(true);
  }

  renameVersion(name: string) {
    if (!this.version) return;
    this.version.name = name;
    this.commit(true);
  }

  deleteVersion() {
    if (!this.data || this.data.versions.length < 2) return;
    this.data.versions.splice(this.data.active, 1);
    this.data.active = Math.max(0, this.data.active - 1);
    this.commit(true);
  }

  /** Starts the version shown again from a design, keeping where the
   * sections go. */
  async applyDesign(design: string) {
    const v = this.version;
    if (!v) return;
    const preset = await invoke<CvLayout>("cv_layout_preset", { design });
    // Where sections go is part of the content's shape: keep it.
    preset.main = v.layout.main;
    preset.side = v.layout.side;
    // Margin has the contact details as its first section; the others have
    // them in the header.
    if (v.layout.design === "margin" && preset.main[0] === CONTACT) preset.main = preset.main.slice(1);
    if (design === "margin" && ![...preset.main, ...preset.side].includes(CONTACT)) preset.main = [CONTACT, ...preset.main];
    // A design with a second column, coming from one column: the short
    // sections go there, so that the column isn't empty.
    if (preset.arrangement !== "one" && !preset.side.length) {
      const short = this.data!.content.sections.filter((s) => ["skills", "languages", "list"].includes(s.kind)).map((s) => s.id);
      preset.side = short;
      preset.main = preset.main.filter((id) => !short.includes(id));
    }
    // A design with one column: a profile that was in the sidebar goes first,
    // not last with the rest of the sidebar.
    if (preset.arrangement === "one") {
      const texts = this.data!.content.sections.filter((s) => s.kind === "text" && preset.side.includes(s.id)).map((s) => s.id);
      preset.side = preset.side.filter((id) => !texts.includes(id));
      const top = preset.main[0] === CONTACT ? 1 : 0;
      preset.main = [...preset.main.slice(0, top), ...texts, ...preset.main.slice(top)];
    }
    v.layout = preset;
    this.commit(true);
  }

  /** Makes the version fit on `pages` pages. */
  async fit(pages: number) {
    const v = this.version;
    if (!v) return;
    try {
      const r = await invoke<{ layout: CvLayout; pages: number; fits: boolean }>("cv_fit", { doc: this.ctx.editor.getJSON(), pages });
      v.layout = r.layout;
      this.commit(true);
      this.ctx.setStatus(
        r.fits
          ? `Fits on ${r.pages} page${r.pages === 1 ? "" : "s"} (text ${r.layout.fontSize} pt, ${r.layout.spacing} spacing)`
          : `Still ${r.pages} pages at the smallest text: hide some entries in this version, or shorten them`,
        !r.fits,
      );
    } catch (e) {
      this.ctx.setStatus(String(e), true);
    }
  }

  get design() {
    return this.version?.layout.design ?? "";
  }

  // ---- Drawing ----

  render() {
    const scroll = this.root.scrollTop;
    this.root.replaceChildren();
    if (!this.data) {
      this.root.append(el("p", { cls: "cv-empty", textContent: "This CV could not be read." }));
      return;
    }
    const tabs = el("div", { cls: "cv-tabs" });
    for (const [id, label] of [["content", "Content"], ["layout", "Layout"]] as const) {
      const b = button(label, id === "content" ? "What the CV says, shared by every version" : `How the version "${this.version!.name}" looks and what goes where`, () => {
        this.view = id;
        this.render();
      }, `cv-tab${this.view === id ? " active" : ""}`);
      tabs.append(b);
    }
    const note = el("span", {
      cls: "cv-version-note",
      textContent: `Version: ${this.version!.name}`,
      title: "Showing and hiding parts, and the layout, belong to this version. The text is shared by all versions.",
    });
    tabs.append(note);
    this.root.append(tabs);
    this.root.append(this.view === "content" ? this.contentForm() : this.layoutForm());
    this.root.scrollTop = scroll;
  }

  private hidden(id: string) {
    return this.version!.hidden.includes(id);
  }

  private setHidden(id: string, hide: boolean) {
    const h = this.version!.hidden;
    const i = h.indexOf(id);
    if (hide && i < 0) h.push(id);
    if (!hide && i >= 0) h.splice(i, 1);
    this.commit(true);
  }

  private showToggle(id: string, what: string) {
    return check(!this.hidden(id), "Show", (v) => this.setHidden(id, !v), `Show this ${what} in the version "${this.version!.name}" (it is kept either way)`);
  }

  private contentForm() {
    const d = this.data!;
    const c = d.content;
    const form = el("div", { cls: "cv-form" });

    // Header.
    const head = el("section", { cls: "cv-card-box" }, el("h3", { textContent: "Header" }));
    const grid = el("div", { cls: "cv-grid2" });
    grid.append(
      field("Name", text(c.name, (v) => ((c.name = v), this.commit()))),
      field("Headline", text(c.headline, (v) => ((c.headline = v), this.commit()), "Such as Architect, or MSc in Biology")),
    );
    head.append(grid);

    // Photo.
    const photoRow = el("div", { cls: "cv-row" });
    const photoName = el("span", { cls: "cv-muted", textContent: c.photo ? c.photo.replace(/^assets\//, "") : "No photo" });
    photoRow.append(
      el("span", { cls: "cv-label", textContent: "Photo" }),
      photoName,
      button(c.photo ? "Change…" : "Choose…", "Choose a picture; it is copied into the document", () => void this.pickPhoto()),
    );
    if (c.photo) {
      photoRow.append(
        button("Crop…", "Choose the part of the picture to show. For a round photo, crop to a square.", () => void this.cropPhoto()),
        button("Remove", "Take the photo off the CV", () => {
          c.photo = "";
          this.commit(true);
        }),
      );
    }
    head.append(photoRow);

    // Contacts.
    const contacts = el("div", { cls: "cv-list" });
    c.contacts.forEach((ct, i) => {
      contacts.append(
        el(
          "div",
          { cls: "cv-row" },
          select(ct.kind, CONTACT_KINDS, (v) => ((ct.kind = v), this.commit())),
          text(ct.value, (v) => ((ct.value = v), this.commit())),
          button("↑", "Move up", () => (move(c.contacts, i, -1), this.commit(true))),
          button("↓", "Move down", () => (move(c.contacts, i, 1), this.commit(true))),
          button("×", "Remove this line", () => (c.contacts.splice(i, 1), this.commit(true))),
        ),
      );
    });
    head.append(
      el("div", { cls: "cv-label", textContent: "Contact details" }),
      contacts,
      button("+ Contact line", "Add an email, phone number, address or link", () => {
        c.contacts.push({ kind: "email", value: "" });
        this.commit(true);
      }),
    );
    form.append(head);

    // Sections.
    c.sections.forEach((s, i) => form.append(this.sectionCard(s, i)));

    // Add a section.
    const add = el("section", { cls: "cv-card-box cv-add" }, el("h3", { textContent: "Add a section" }));
    const row = el("div", { cls: "cv-add-row" });
    for (const [kind, name, about] of SECTION_KINDS) {
      row.append(
        button(name, about, () => {
          const s: CvSection = { id: newId(), kind, title: kind === "entries" ? "New section" : name, items: [] };
          if (kind === "publications") s.byYear = false;
          c.sections.push(s);
          this.open.add(s.id);
          this.commit(true);
        }),
      );
    }
    add.append(row);
    form.append(add);
    return form;
  }

  private sectionCard(s: CvSection, i: number) {
    const c = this.data!.content;
    const card = el("section", { cls: `cv-card-box${this.hidden(s.id) ? " cv-off" : ""}` });
    const kindName = SECTION_KINDS.find((k) => k[0] === s.kind)?.[1] ?? s.kind;
    const isOpen = !this.open.has(`-${s.id}`);
    const fold = button(isOpen ? "▾" : "▸", isOpen ? "Fold" : "Unfold", () => {
      if (isOpen) this.open.add(`-${s.id}`);
      else this.open.delete(`-${s.id}`);
      this.render();
    }, "small cv-fold");
    const title = text(s.title, (v) => ((s.title = v), this.commit()), "Section title");
    title.className = "cv-title-input";
    card.append(
      el(
        "div",
        { cls: "cv-section-head" },
        fold,
        title,
        el("span", { cls: "cv-kind", textContent: kindName }),
        this.showToggle(s.id, "section"),
        button("↑", "Move the section up", () => (move(c.sections, i, -1), this.commit(true))),
        button("↓", "Move the section down", () => (move(c.sections, i, 1), this.commit(true))),
        button("×", "Delete the section from the CV (all versions)", async () => {
          if (!(await sure(`Delete the section “${s.title}” from the CV, in every version? (Undo brings it back.)`, "Delete"))) return;
          const at = c.sections.indexOf(s);
          if (at < 0) return;
          c.sections.splice(at, 1);
          this.commit(true);
        }),
      ),
    );
    if (!isOpen) return card;
    const body = el("div", { cls: "cv-section-body" });
    switch (s.kind) {
      case "text":
        body.append(area(s.text, (v) => ((s.text = v), this.commit()), "A few lines about you. Start a line with - for a bullet; **bold**, *italic*.", 4));
        break;
      case "skills":
        body.append(
          this.itemList(s, "skill", (it) => [
            text(it.title, (v) => ((it.title = v), this.commit()), "Skill"),
            Object.assign(text(it.years, (v) => ((it.years = v), this.commit()), "Years"), { className: "cv-years", title: "Years of experience (leave empty to show none)" }),
          ]),
        );
        break;
      case "languages":
        body.append(
          this.itemList(s, "language", (it) => [
            text(it.title, (v) => ((it.title = v), this.commit()), "Language"),
            text(it.level, (v) => ((it.level = v), this.commit()), "Level, such as Native, Fluent or C1"),
          ]),
        );
        break;
      case "list":
        body.append(
          this.itemList(s, "line", (it) => [
            Object.assign(text(it.from, (v) => ((it.from = v), this.commit()), "Year"), { className: "cv-years" }),
            text(it.title, (v) => ((it.title = v), this.commit()), "Text; **bold** and *italic* work"),
          ]),
        );
        break;
      case "publications":
        body.append(this.publications(s));
        break;
      default:
        body.append(this.entries(s));
    }
    card.append(body);
    return card;
  }

  /** Rows of small items (skills, languages, list lines). */
  private itemList(s: CvSection, what: string, cells: (it: CvItem) => HTMLElement[]) {
    const box = el("div", { cls: "cv-list" });
    s.items.forEach((it, i) => {
      box.append(
        el(
          "div",
          { cls: `cv-row${this.hidden(it.id) ? " cv-off" : ""}` },
          ...cells(it),
          this.showToggle(it.id, what),
          button("↑", "Move up", () => (move(s.items, i, -1), this.commit(true))),
          button("↓", "Move down", () => (move(s.items, i, 1), this.commit(true))),
          button("×", `Delete this ${what}`, () => (s.items.splice(i, 1), this.commit(true))),
        ),
      );
    });
    box.append(
      button(`+ ${what[0].toUpperCase()}${what.slice(1)}`, `Add a ${what}`, () => {
        s.items.push({ id: newId() });
        this.commit(true);
      }),
    );
    return box;
  }

  private entries(s: CvSection) {
    const box = el("div", { cls: "cv-list" });
    s.items.forEach((it, i) => {
      const e = el("div", { cls: `cv-entry${this.hidden(it.id) ? " cv-off" : ""}` });
      const grid = el("div", { cls: "cv-grid2" });
      grid.append(
        field("Role or degree", text(it.title, (v) => ((it.title = v), this.commit()))),
        field("Organisation or school", text(it.organisation, (v) => ((it.organisation = v), this.commit()))),
        field("Place", text(it.place, (v) => ((it.place = v), this.commit()))),
        el(
          "div",
          { cls: "cv-dates" },
          field("From", text(it.from, (v) => ((it.from = v), this.commit()), "2019")),
          field("To", text(it.to, (v) => ((it.to = v), this.commit()), "2023 or present"), "Write present for a job you still have; leave empty for a single date"),
        ),
      );
      e.append(
        grid,
        field("Details", area(it.details, (v) => ((it.details = v), this.commit()), "- One bullet per line\n- **bold** and *italic* work", 3)),
        el(
          "div",
          { cls: "cv-row cv-entry-foot" },
          this.showToggle(it.id, "entry"),
          button("↑", "Move up", () => (move(s.items, i, -1), this.commit(true))),
          button("↓", "Move down", () => (move(s.items, i, 1), this.commit(true))),
          button("Delete", "Delete this entry (all versions)", () => (s.items.splice(i, 1), this.commit(true))),
        ),
      );
      box.append(e);
    });
    box.append(
      button("+ Entry", "Add an entry at the end; move it with the arrows", () => {
        s.items.push({ id: newId() });
        this.commit(true);
      }),
    );
    return box;
  }

  private publications(s: CvSection) {
    const box = el("div", { cls: "cv-list" });
    box.append(
      el(
        "div",
        { cls: "cv-row" },
        field("Your name in author lists", text(s.ownName, (v) => ((s.ownName = v), this.commit()), "Last name, first initial"), "Shown in bold. Last name, then first name or initial"),
        check(!!s.byYear, "Group by year", (v) => ((s.byYear = v), this.commit())),
      ),
    );
    const keys = s.keys ?? [];
    const all = keys.length === 0;
    box.append(
      el(
        "div",
        { cls: "cv-row" },
        check(all, "All references in the library", (v) => {
          s.keys = v ? [] : this.refs.map((r) => r.key);
          this.commit(true);
        }),
        el("span", { cls: "cv-muted", textContent: "Add references under References → Manage references." }),
      ),
    );
    const list = el("div", { cls: "ref-list cv-refs" });
    if (!this.refs.length) {
      list.append(el("div", { cls: "ref-row", textContent: "Loading the reference library…" }));
      void invoke<typeof this.refs>("list_references")
        .then((r) => {
          this.refs = r;
          if (r.length) this.render();
          else list.replaceChildren(el("div", { cls: "ref-row", textContent: "The reference library is empty." }));
        })
        .catch(() => list.replaceChildren(el("div", { cls: "ref-row", textContent: "The reference library could not be read." })));
    }
    for (const r of [...this.refs].sort((a, b) => (b.year ?? 0) - (a.year ?? 0))) {
      const on = all || keys.includes(r.key);
      const row = check(on, "", (v) => {
        let k = s.keys?.length ? [...s.keys] : this.refs.map((x) => x.key);
        k = v ? [...new Set([...k, r.key])] : k.filter((x) => x !== r.key);
        // Every reference ticked is the same as "all", but stays a list so
        // new references are not added by themselves.
        s.keys = k.length ? k : ["-none-"];
        this.commit(true);
      });
      row.classList.add("ref-row");
      row.append(el("span", { textContent: `${r.authors} (${r.year ?? "n.d."}) ` }), el("span", { cls: "ref-title", textContent: r.title }));
      list.append(row);
    }
    box.append(list);
    return box;
  }

  private async pickPhoto() {
    const src = await this.ctx.pickPicture("Choose a photo for the CV");
    if (!src || !this.data) return;
    this.data.content.photo = src;
    const v = this.version!;
    if (v.layout.photo === "none") v.layout.photo = "round";
    this.commit(true);
  }

  private async cropPhoto() {
    const photo = this.data?.content.photo ?? "";
    const name = photo.replace(/^assets\//, "");
    const assets = await invoke<AssetInfo[]>("list_assets").catch(() => [] as AssetInfo[]);
    const a = assets.find((x) => x.name === name);
    if (!a) return this.ctx.setStatus(`${name} is not in the image library`, true);
    const url = await thumbnailUrl(a.name, a.modified);
    if (!url) return this.ctx.setStatus(`${name} could not be shown`, true);
    openCropDialog(a.name, url, (a.crop as Crop | null) ?? null, (crop) => {
      void invoke("set_asset_crop", { name: a.name, crop })
        .then(() => {
          this.ctx.assetsChanged();
          this.ctx.recompile();
        })
        .catch((e) => this.ctx.setStatus(String(e), true));
    });
  }

  // ---- Layout ----

  private layoutForm() {
    const v = this.version!;
    const l = v.layout;
    const set = <K extends keyof CvLayout>(k: K, redraw = false) => (val: CvLayout[K]) => {
      l[k] = val;
      this.commit(redraw);
    };
    const form = el("div", { cls: "cv-form" });

    const page = el("section", { cls: "cv-card-box" }, el("h3", { textContent: "Page" }));
    const g1 = el("div", { cls: "cv-grid3" });
    const width = el("input", { type: "range", min: "20", max: "50", step: "1", value: String(l.sidebarWidth) });
    width.addEventListener("input", () => set("sidebarWidth")(Number(width.value)));
    g1.append(
      field("Arrangement", select(l.arrangement, [["one", "One column"], ["side-left", "Sidebar on the left"], ["side-right", "Sidebar on the right"], ["two", "Two columns"]], set("arrangement", true))),
      field(l.arrangement === "two" ? "Right column width" : "Sidebar width", width),
      field("Sidebar look", select(l.sidebarStyle, [["full", "Coloured band"], ["card", "Rounded box"], ["raised", "Raised box"], ["none", "No colour"]], set("sidebarStyle"))),
      field("Sidebar colour", this.colour(l.sidebarColor, set("sidebarColor"))),
      field("Accent colour", this.colour(l.accent, set("accent")), "Name, headings, icons and bars"),
      field("Second colour", this.colour(l.highlight || l.accent, set("highlight")), "The parts that stand out: the ribbon, dots, numbers and lines beside labels"),
      field("Paper", select(l.paper, [["a4", "A4"], ["us-letter", "US Letter"]], set("paper"))),
    );
    page.append(g1);
    form.append(page);

    form.append(this.placement());

    const look = el("section", { cls: "cv-card-box" }, el("h3", { textContent: "Look" }));
    const g2 = el("div", { cls: "cv-grid3" });
    const hasSide = l.arrangement === "side-left" || l.arrangement === "side-right";
    const onTop = !hasSide || l.header === "top";
    const size = el("input", { type: "number", min: "7.5", max: "12", step: "0.5", value: String(l.fontSize) });
    size.addEventListener("change", () => set("fontSize")(Number(size.value) || 10));
    g2.append(
      field("Header", select(l.header, [["top", "Across the top"], ["side", "In the sidebar"], ["ribbon", "On a ribbon across the page"]], set("header", true)), hasSide ? "" : "Only with a sidebar"),
      ...(onTop
        ? [
            field("Header text", select(l.headerAlign ?? "left", [["left", "On the left"], ["center", "Centred"]], set("headerAlign"))),
            check(!!l.headerFill, "Coloured band behind the header", set("headerFill"), "In the accent colour, out to the edges of the paper"),
          ]
        : []),
      field("Name", select(l.nameStyle, [["plain", "Plain"], ["caps", "Large capitals"], ["spaced", "Spaced out"], ["duo", "First name on a label"], ["block", "On dark labels"], ["monogram", "Beside your initials or photo"], ["giant", "Very large"]], set("nameStyle"))),
      field("Photo", select(l.photo, [["none", "No photo"], ["round", "Round"], ["rounded", "Rounded corners"], ["square", "Square"]], set("photo"))),
      field("Photo place", select(l.photoPlace, [["header", "In the header"], ["side", "Top of the sidebar"]], set("photoPlace")), hasSide ? "" : "Only with a sidebar"),
      field("Contact details", select(l.contactStyle, [["icons", "With icons"], ["labels", "With labels"], ["text", "Text only"]], set("contactStyle"))),
      field("Headings", select(l.headingStyle, [["plain", "Coloured text"], ["rule", "Line under"], ["bigrule", "Big, thick line"], ["centred", "Centred between lines"], ["over", "Line over"], ["label", "Filled label"], ["tab", "Label on a line"], ["margin", "In a left margin"], ["numbered", "Numbered, in a left margin"]], set("headingStyle")), "A left margin needs one column"),
      field("Dates", select(l.dates, [["right", "On the right"], ["left", "On the left"]], set("dates", true))),
      ...(l.dates === "left" ? [check(!!l.timeline, "Line with dots beside the dates", set("timeline"), "In the main column")] : []),
      field("Skills", select(l.skills, [["lines", "One per line"], ["list", "Bullets"], ["inline", "One after the other"], ["tags", "Tags"], ["bars", "Bars by years"], ["sliders", "Dot on a line, by years"]], set("skills"))),
      check(l.skillYears, "Show years after skills", set("skillYears"), "Bars and dots always show the years"),
      field("Heading font", this.font(l.headingFont, set("headingFont"))),
      field("Text font", this.font(l.bodyFont, set("bodyFont"))),
      field("Text size (pt)", size),
      field("Spacing", select(l.spacing, [["compact", "Compact"], ["normal", "Normal"], ["airy", "Airy"]], set("spacing"))),
    );
    look.append(g2);
    form.append(look);
    return form;
  }

  private colour(value: string, onChange: (v: string) => void) {
    const i = el("input", { type: "color", value: /^#[0-9a-f]{6}$/i.test(value) ? value : "#000000" });
    i.addEventListener("input", () => onChange(i.value));
    return i;
  }

  private font(value: string, onChange: (v: string) => void) {
    const fonts = [...new Set(["Source Sans 3", "Source Serif 4", "Libertinus Serif", "New Computer Modern", ...this.fonts])];
    if (!fonts.includes(value)) fonts.unshift(value);
    return select(value, fonts.map((f) => [f, f]), onChange);
  }

  /** Where the sections go: drag them between the columns (or use the
   * arrows). The contact details can be a section too. */
  private placement() {
    const d = this.data!;
    const l = this.version!.layout;
    const box = el("section", { cls: "cv-card-box" }, el("h3", { textContent: "Where the sections go" }));
    const known = new Set([...d.content.sections.map((s) => s.id), CONTACT]);
    const main = l.main.filter((id) => known.has(id));
    const side = l.side.filter((id) => known.has(id));
    for (const s of d.content.sections) if (!main.includes(s.id) && !side.includes(s.id)) main.push(s.id);
    const header = main.includes(CONTACT) || side.includes(CONTACT) ? [] : [CONTACT];
    const columns = l.arrangement !== "one";
    const name = (id: string) => (id === CONTACT ? "Contact details" : d.content.sections.find((s) => s.id === id)?.title || "Untitled");
    const save = (h: string[], m: string[], s: string[]) => {
      void h;
      l.main = m;
      l.side = s;
      this.commit(true);
    };
    const lists: Record<string, string[]> = { header, main, side };
    let dragged: { id: string; from: string } | null = null;
    const zone = (key: "header" | "main" | "side", title: string, hint: string) => {
      const z = el("div", { cls: "cv-zone", title: hint });
      z.dataset.zone = key;
      z.append(el("div", { cls: "cv-zone-title", textContent: title }));
      lists[key].forEach((id, i) => {
        const chip = el("div", { cls: `cv-chip${this.hidden(id) ? " cv-off" : ""}`, draggable: true });
        chip.append(el("span", { textContent: name(id) }));
        const moveTo = (to: "header" | "main" | "side") => {
          if (id === CONTACT ? false : to === "header") return;
          lists[key].splice(i, 1);
          lists[to].push(id);
          save(lists.header, lists.main, lists.side);
        };
        if (key !== "header") {
          chip.append(
            button("↑", "Up", () => (move(lists[key], i, -1), save(lists.header, lists.main, lists.side))),
            button("↓", "Down", () => (move(lists[key], i, 1), save(lists.header, lists.main, lists.side))),
          );
        }
        if (columns && key === "main") chip.append(button("→", "To the sidebar", () => moveTo("side")));
        if (columns && key === "side") chip.append(button("←", "To the main column", () => moveTo("main")));
        if (id === CONTACT && key !== "header") chip.append(button("Header", "Back in the header", () => moveTo("header")));
        if (id === CONTACT && key === "header") chip.append(button("As a section", "A section of its own, in the main column", () => moveTo("main")));
        chip.addEventListener("dragstart", (e) => {
          dragged = { id, from: key };
          e.dataTransfer?.setData("text/plain", id);
        });
        chip.addEventListener("dragover", (e) => e.preventDefault());
        chip.addEventListener("drop", (e) => {
          e.preventDefault();
          e.stopPropagation();
          if (!dragged || (key === "header" && dragged.id !== CONTACT)) return;
          const src = lists[dragged.from];
          src.splice(src.indexOf(dragged.id), 1);
          const at = lists[key].indexOf(id);
          lists[key].splice(at < 0 ? lists[key].length : at, 0, dragged.id);
          dragged = null;
          save(lists.header, lists.main, lists.side);
        });
        z.append(chip);
      });
      z.addEventListener("dragover", (e) => e.preventDefault());
      z.addEventListener("drop", (e) => {
        e.preventDefault();
        if (!dragged || (key === "header" && dragged.id !== CONTACT)) return;
        const src = lists[dragged.from];
        src.splice(src.indexOf(dragged.id), 1);
        lists[key].push(dragged.id);
        dragged = null;
        save(lists.header, lists.main, lists.side);
      });
      return z;
    };
    const row = el("div", { cls: "cv-zones" });
    row.append(zone("header", "Header", "The contact details go in the header unless placed as a section"));
    const left = l.arrangement === "side-left";
    const mainZone = zone("main", columns ? (l.arrangement === "two" ? "Left column" : "Main column") : "Sections", "Drag to reorder");
    if (columns) {
      const sideZone = zone("side", l.arrangement === "two" ? "Right column" : "Sidebar", "Drag sections here");
      row.append(...(left ? [sideZone, mainZone] : [mainZone, sideZone]));
    } else {
      row.append(mainZone);
      if (side.length) row.append(el("p", { cls: "cv-muted", textContent: "With one column, the sidebar's sections follow at the end." }));
    }
    box.append(row);
    return box;
  }
}
