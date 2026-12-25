// Insert → Front page: a title page made from a template (core/src/
// frontpage.rs does the typesetting). The editor shows it as a card with a
// small picture of the typeset page; the dialog has the templates, the
// fields and a live preview. Kept in the document as one block.

import { Node } from "@tiptap/core";
import { NodeSelection } from "@tiptap/pm/state";
import { invoke } from "@tauri-apps/api/core";

export interface FrontFields {
  kind?: string;
  title?: string;
  subtitle?: string;
  authors?: string;
  institution?: string;
  supervisor?: string;
  cosupervisor?: string;
  /** "no" leaves supervisors off the page (they are kept). */
  showSupervisors?: string;
  date?: string;
  note?: string;
  logo?: string;
  /** left, right or center at the top; empty: where the template puts it. */
  logoPlace?: string;
  /** A picture in the middle of the page. */
  image?: string;
  /** small, medium or large. */
  imageSize?: string;
  color?: string;
}

interface Template {
  id: string;
  name: string;
  about: string;
  kind?: { en: string; da: string };
  institution?: { en: string; da: string };
  /** Paper the template is meant for (B5 for the B5 thesis). */
  paper?: string;
}

/** The same templates, in the same order, as core/src/frontpage.rs. */
export const FRONT_TEMPLATES: Template[] = [
  {
    id: "thesis",
    name: "Thesis",
    about: "Institution and logo at the top, the title in the middle, supervisors and date at the bottom.",
    kind: { en: "Master's thesis", da: "Speciale" },
    institution: { en: "University of …\nFaculty of …\nDepartment of …", da: "… Universitet\n… Fakultet\nInstitut for …" },
  },
  {
    id: "thesis-b5",
    name: "Thesis on B5 paper",
    about: "The thesis layout sized for B5 paper, which many universities use for printed PhD theses.",
    kind: { en: "PhD thesis", da: "Ph.d.-afhandling" },
    institution: { en: "University of …\nFaculty of …\nDepartment of …", da: "… Universitet\n… Fakultet\nInstitut for …" },
    paper: "iso-b5",
  },
  { id: "plain", name: "Classic", about: "Everything centred, like a LaTeX title page." },
  { id: "report", name: "Report", about: "A coloured band across the top with the title.", kind: { en: "Report", da: "Rapport" } },
  { id: "modern", name: "Modern", about: "A coloured bar down the side and a large title." },
  { id: "article", name: "Journal article", about: "A title block at the top of the first page, with the text below it. No page of its own." },
];

const FIELDS: [keyof FrontFields, string, string, boolean][] = [
  ["kind", "Type", "Such as Master's thesis, Bachelor project, Report", false],
  ["title", "Title", "", true],
  ["subtitle", "Subtitle", "", true],
  ["authors", "Author(s)", "One per line. Add a student number if needed", true],
  ["institution", "Institution", "University, faculty, department: one per line", true],
  ["supervisor", "Supervisor(s)", "One per line", true],
  ["cosupervisor", "Co-supervisor(s)", "One per line", true],
  ["date", "Date", "", false],
  ["note", "Other details", "Such as ECTS points, number of characters, submission date", true],
];

const MY_TEMPLATES = "scrift-front-pages";

interface SavedTemplate {
  name: string;
  template: string;
  fields: FrontFields;
}

function savedTemplates(): SavedTemplate[] {
  try {
    const v = JSON.parse(localStorage.getItem(MY_TEMPLATES) ?? "[]");
    if (!Array.isArray(v)) return [];
    // Saved before Scrift 1.0 without a colour: they keep the one they had.
    for (const s of v as SavedTemplate[]) if (s?.fields && !s.fields.color && s.template?.startsWith("thesis")) s.fields.color = OLD_THESIS_COLOR;
    return v;
  } catch {
    return [];
  }
}

export function parseFields(json: string): FrontFields {
  try {
    const v = JSON.parse(json || "{}");
    return v && typeof v === "object" ? v : {};
  } catch {
    return {};
  }
}

export function templateName(id: string) {
  return FRONT_TEMPLATES.find((t) => t.id === id)?.name ?? "Classic";
}

/** The colour every template starts with (core/src/frontpage.rs). */
const COLOR = "#3f4a5a";
/** What thesis front pages made before Scrift 1.0 have when none was chosen. */
const OLD_THESIS_COLOR = "#7d2a35";

/** Typesets a front page; resolves to an object URL of the SVG. */
async function picture(template: string, fields: FrontFields, paper?: string): Promise<string> {
  const svg = await invoke<string>("front_page_preview", {
    block: { type: "frontPage", attrs: { template, fields: JSON.stringify(fields) } },
    paper: paper ?? null,
  });
  return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
}

/** What the dialog needs from the rest of the app. */
export interface FrontContext {
  lang: string;
  paper: () => string;
  setPaper: (paper: string) => Promise<void>;
  /** Asks for a picture and copies it into the document; its path. */
  pickPicture: (title: string) => Promise<string | null>;
}

let context: FrontContext | null = null;
export function setFrontContext(c: FrontContext) {
  context = c;
}

/** Today in the document's language: "5 December 2026" / "5. december 2026". */
export function today(lang: string) {
  const d = new Date();
  const da = lang.startsWith("da");
  return d.toLocaleDateString(da ? "da-DK" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
}

/**
 * Opens the front page dialog. `onSave` gets the template and the fields
 * (as JSON); `onRemove`, if given, removes the front page.
 */
export function openFrontPageEditor(
  start: { template: string; fields: FrontFields } | null,
  onSave: (template: string, fields: string) => void,
  onRemove?: () => void,
  prefill?: FrontFields,
) {
  const ctx = context!;
  const lang = ctx.lang;
  let template = start?.template ?? "thesis";
  const fields: FrontFields = { ...(start?.fields ?? {}), ...(prefill ?? {}) };
  if (!start) {
    const t = FRONT_TEMPLATES.find((x) => x.id === template)!;
    fields.kind ??= t.kind?.[lang.startsWith("da") ? "da" : "en"] ?? "";
    fields.institution ??= t.institution?.[lang.startsWith("da") ? "da" : "en"] ?? "";
    fields.date ??= today(lang);
  }
  const startJson = JSON.stringify({ template, fields });
  const oldThesis = !!start && start.template.startsWith("thesis") && !start.fields.color;
  /** The colour a template has when none was chosen. */
  const templateColor = (id: string) => (oldThesis && id.startsWith("thesis") ? OLD_THESIS_COLOR : COLOR);
  const withColor = (id: string, f: FrontFields): FrontFields => ({ ...f, color: f.color || templateColor(id) });

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop tdz-backdrop";
  const box = document.createElement("div");
  box.className = "modal front-editor";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Front page");
  backdrop.append(box);

  const head = document.createElement("div");
  head.className = "modal-head";
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close without saving" });
  head.append(Object.assign(document.createElement("strong"), { textContent: "Front page" }), x);

  const main = document.createElement("div");
  main.className = "fp-main";
  const gallery = document.createElement("div");
  gallery.className = "fp-gallery";
  const form = document.createElement("div");
  form.className = "fp-form tdz-settings";
  const previewBox = document.createElement("div");
  previewBox.className = "fp-preview";
  const preview = document.createElement("img");
  preview.alt = "The typeset front page";
  const previewNote = Object.assign(document.createElement("div"), { className: "fp-preview-note" });
  previewBox.append(preview, previewNote);
  main.append(gallery, form, previewBox);

  const foot = document.createElement("div");
  foot.className = "modal-foot fp-foot";
  const saveMine = Object.assign(document.createElement("button"), { textContent: "Save as my template", title: "Keep this template and the details that stay the same (institution, type, logo, colour) for other documents" });
  const remove = Object.assign(document.createElement("button"), { textContent: "Remove front page", hidden: !onRemove });
  const spacer = Object.assign(document.createElement("span"), { className: "fp-spacer" });
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: start ? "Save front page" : "Insert front page" });
  foot.append(saveMine, remove, spacer, cancel, ok);
  box.append(head, main, foot);
  document.body.append(backdrop);

  // ---- Gallery ----
  const tiles = new Map<string, HTMLButtonElement>();
  const urls: string[] = [];
  function tile(name: string, about: string, onPick: () => void, extra?: HTMLElement) {
    const b = document.createElement("button");
    b.className = "fp-tile";
    b.title = about;
    const img = document.createElement("img");
    img.alt = "";
    b.append(img, Object.assign(document.createElement("span"), { textContent: name }));
    if (extra) b.append(extra);
    b.onclick = onPick;
    gallery.append(b);
    return { b, img };
  }
  gallery.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: "Templates" }));
  const builtIn = FRONT_TEMPLATES.map((t) => {
    const { b, img } = tile(t.name, t.about, () => pick(t.id));
    tiles.set(t.id, b);
    return [t, img] as const;
  });
  const mine = savedTemplates();
  if (mine.length) gallery.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: "My templates" }));
  for (const [i, s] of mine.entries()) {
    const del = Object.assign(document.createElement("span"), { className: "fp-del", textContent: "×", title: "Delete this template" });
    del.onclick = (e) => {
      e.stopPropagation();
      if (!confirm(`Delete your template “${s.name}”?`)) return;
      const all = savedTemplates();
      all.splice(i, 1);
      localStorage.setItem(MY_TEMPLATES, JSON.stringify(all));
      t.b.remove();
    };
    const t = tile(s.name, `Your template, based on ${templateName(s.template)}`, () => {
      template = s.template;
      // Keep what is particular to this document.
      Object.assign(fields, s.fields, { title: fields.title, subtitle: fields.subtitle, authors: fields.authors, date: fields.date || today(lang) });
      drawForm();
      changed();
    }, del);
    void picture(s.template, { ...sampleFields(), ...s.fields }).then((u) => (urls.push(u), (t.img.src = u))).catch(() => {});
  }
  function sampleFields(): FrontFields {
    return {
      title: fields.title || "Title of the thesis",
      subtitle: fields.subtitle,
      authors: fields.authors || "Author Name",
      date: fields.date,
      supervisor: fields.supervisor,
      cosupervisor: fields.cosupervisor,
      showSupervisors: fields.showSupervisors,
      institution: fields.institution,
      kind: fields.kind,
      logoPlace: fields.logoPlace,
      image: fields.image,
      imageSize: fields.imageSize,
    };
  }
  // The thumbnails show this document's own details in each template.
  async function drawThumbs() {
    for (const [t, img] of builtIn) {
      const f = { ...sampleFields(), logo: fields.logo, color: fields.color };
      if (!fields.kind && t.kind) f.kind = t.kind[lang.startsWith("da") ? "da" : "en"];
      try {
        const u = await picture(t.id, withColor(t.id, f), t.paper);
        urls.push(u);
        img.src = u;
      } catch {
        /* left blank */
      }
    }
  }

  function pick(id: string) {
    const before = FRONT_TEMPLATES.find((t) => t.id === template);
    const next = FRONT_TEMPLATES.find((t) => t.id === id)!;
    const key = lang.startsWith("da") ? "da" : "en";
    // The type and institution follow the template unless they were changed.
    if (!fields.kind || fields.kind === before?.kind?.[key]) fields.kind = next.kind?.[key] ?? "";
    if (next.institution && (!fields.institution || fields.institution === before?.institution?.[key])) fields.institution = next.institution[key];
    template = id;
    drawForm();
    changed();
  }

  // ---- Form ----
  function drawForm() {
    for (const [id, b] of tiles) b.classList.toggle("on", id === template);
    form.replaceChildren();
    const t = FRONT_TEMPLATES.find((x) => x.id === template)!;
    form.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: t.name }));
    form.append(Object.assign(document.createElement("p"), { className: "fp-about", textContent: t.about }));
    if (t.paper === "iso-b5" && ctx.paper() !== "iso-b5") {
      const note = document.createElement("div");
      note.className = "fp-paper";
      note.append("This document is on A4 paper.");
      const b = Object.assign(document.createElement("button"), { className: "small", textContent: "Use B5 paper" , title: "Layout → Paper: B5, for the whole document" });
      b.onclick = async () => {
        await ctx.setPaper("iso-b5");
        drawForm();
        changed();
      };
      note.append(b);
      form.append(note);
    }
    const grid = document.createElement("div");
    grid.className = "se-grid";
    for (const [key, label, hint, multi] of FIELDS) {
      const lab = Object.assign(document.createElement("label"), { textContent: label });
      const input = multi ? Object.assign(document.createElement("textarea"), { rows: 1 }) : document.createElement("input");
      input.value = fields[key] ?? "";
      input.placeholder = hint;
      // Text boxes grow with their lines.
      const fit = () => {
        if (input instanceof HTMLTextAreaElement) {
          input.style.height = "auto";
          input.style.height = `${input.scrollHeight + 2}px`;
        }
      };
      input.addEventListener("input", () => {
        fields[key] = input.value;
        fit();
        changed(false);
      });
      requestAnimationFrame(fit);
      if (key === "date") {
        const wrap = document.createElement("div");
        wrap.className = "fp-row";
        const now = Object.assign(document.createElement("button"), { className: "small", textContent: "Today" });
        now.onclick = () => {
          input.value = fields.date = today(lang);
          changed(false);
        };
        wrap.append(input, now);
        grid.append(lab, wrap);
      } else grid.append(lab, input);
      if (key === "cosupervisor") {
        const show = Object.assign(document.createElement("label"), { className: "tdz-check" });
        const box = Object.assign(document.createElement("input"), { type: "checkbox", checked: fields.showSupervisors !== "no" });
        box.onchange = () => {
          if (box.checked) delete fields.showSupervisors;
          else fields.showSupervisors = "no";
          changed();
        };
        show.append(box, document.createTextNode("Show supervisors on the front page"));
        grid.append(document.createElement("span"), show);
      }
    }
    // Logo
    const logoRow = document.createElement("div");
    logoRow.className = "fp-row";
    const logoName = Object.assign(document.createElement("span"), { className: "fp-file", textContent: fields.logo ? fields.logo.split("/").pop()! : "None" });
    const choose = Object.assign(document.createElement("button"), { className: "small", textContent: fields.logo ? "Change" : "Choose picture" });
    choose.onclick = async () => {
      const src = await ctx.pickPicture("Choose a logo");
      if (src) {
        fields.logo = src;
        drawForm();
        changed();
      }
    };
    logoRow.append(logoName, choose);
    if (fields.logo) {
      const rm = Object.assign(document.createElement("button"), { className: "small", textContent: "Remove" });
      rm.onclick = () => {
        delete fields.logo;
        drawForm();
        changed();
      };
      logoRow.append(rm);
    }
    if (fields.logo && template !== "article") {
      const place = document.createElement("select");
      place.title = "Where the logo goes";
      for (const [v, l] of [["", "Template's place"], ["left", "Top left"], ["right", "Top right"], ["center", "Top centre"]]) place.append(new Option(l, v, false, (fields.logoPlace ?? "") === v));
      place.onchange = () => {
        if (place.value) fields.logoPlace = place.value;
        else delete fields.logoPlace;
        changed();
      };
      logoRow.append(place);
    }
    grid.append(Object.assign(document.createElement("label"), { textContent: "Logo" }), logoRow);
    // A picture in the middle of the page
    const picRow = document.createElement("div");
    picRow.className = "fp-row";
    const picName = Object.assign(document.createElement("span"), { className: "fp-file", textContent: fields.image ? fields.image.split("/").pop()! : "None" });
    const choosePic = Object.assign(document.createElement("button"), { className: "small", textContent: fields.image ? "Change" : "Choose picture" });
    choosePic.onclick = async () => {
      const src = await ctx.pickPicture("Choose a picture for the front page");
      if (src) {
        fields.image = src;
        drawForm();
        changed();
      }
    };
    picRow.append(picName, choosePic);
    if (fields.image) {
      const rm = Object.assign(document.createElement("button"), { className: "small", textContent: "Remove" });
      rm.onclick = () => {
        delete fields.image;
        drawForm();
        changed();
      };
      const size = document.createElement("select");
      size.title = "Size of the picture";
      for (const [v, l] of [["small", "Small"], ["medium", "Medium"], ["large", "Large"]]) size.append(new Option(l, v, false, (fields.imageSize ?? "medium") === v));
      size.onchange = () => {
        fields.imageSize = size.value;
        changed();
      };
      picRow.append(rm, size);
    }
    grid.append(Object.assign(document.createElement("label"), { textContent: "Picture", title: "A picture in the middle of the front page" }), picRow);
    // Colour
    const colourRow = document.createElement("div");
    colourRow.className = "fp-row";
    const pickC = Object.assign(document.createElement("input"), { type: "color", value: fields.color || templateColor(template) });
    pickC.oninput = () => {
      fields.color = pickC.value;
      changed(false);
    };
    const reset = Object.assign(document.createElement("button"), { className: "small", textContent: "Template's colour", disabled: !fields.color });
    reset.onclick = () => {
      delete fields.color;
      drawForm();
      changed();
    };
    colourRow.append(pickC, reset);
    if (template !== "plain") grid.append(Object.assign(document.createElement("label"), { textContent: "Colour" }), colourRow);
    form.append(grid);
    form.append(Object.assign(document.createElement("p"), { className: "dz-note", textContent: "Logos are trademarks, so none are included: add your university's logo from its design guide. Empty fields are left out of the page." }));
  }

  // ---- Preview ----
  let timer = 0;
  let seq = 0;
  let previewUrl = "";
  let thumbTimer = 0;
  function changed(now = true) {
    window.clearTimeout(timer);
    timer = window.setTimeout(refresh, now ? 0 : 300);
    window.clearTimeout(thumbTimer);
    thumbTimer = window.setTimeout(() => void drawThumbs(), 1200);
  }
  async function refresh() {
    const n = ++seq;
    previewNote.textContent = "";
    try {
      const u = await picture(template, withColor(template, fields));
      if (n !== seq) return URL.revokeObjectURL(u);
      if (previewUrl) URL.revokeObjectURL(previewUrl);
      previewUrl = u;
      preview.src = u;
      preview.classList.remove("fp-stale");
    } catch (e) {
      if (n !== seq) return;
      preview.classList.add("fp-stale");
      previewNote.textContent = String(e);
    }
  }

  // ---- Closing ----
  const close = () => {
    backdrop.remove();
    document.removeEventListener("keydown", onKey, true);
    for (const u of urls) URL.revokeObjectURL(u);
    if (previewUrl) URL.revokeObjectURL(previewUrl);
  };
  const tryClose = () => {
    if (JSON.stringify({ template, fields }) !== startJson && !confirm("Close without saving the front page?")) return;
    close();
  };
  const finish = () => {
    const clean: FrontFields = {};
    for (const [k, v] of Object.entries(withColor(template, fields))) if (typeof v === "string" && v.trim()) clean[k as keyof FrontFields] = v.replace(/\s+$/, "");
    close();
    onSave(template, JSON.stringify(clean));
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      tryClose();
    } else if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      finish();
    }
  };
  document.addEventListener("keydown", onKey, true);
  x.onclick = tryClose;
  cancel.onclick = tryClose;
  ok.onclick = finish;
  remove.onclick = () => {
    if (!confirm("Remove the front page from the document? (Undo brings it back.)")) return;
    close();
    onRemove?.();
  };
  saveMine.onclick = () => {
    const name = prompt("Name of your template:", fields.institution?.split("\n")[0] || templateName(template));
    if (!name?.trim()) return;
    // The details that stay the same from document to document.
    const keep: FrontFields = {
      kind: fields.kind,
      institution: fields.institution,
      supervisor: fields.supervisor,
      cosupervisor: fields.cosupervisor,
      showSupervisors: fields.showSupervisors,
      note: fields.note,
      logo: fields.logo,
      logoPlace: fields.logoPlace,
      color: withColor(template, fields).color,
    };
    const all = savedTemplates().filter((s) => s.name !== name.trim());
    all.push({ name: name.trim(), template, fields: keep });
    localStorage.setItem(MY_TEMPLATES, JSON.stringify(all));
    saveMine.textContent = "Saved ✓";
    window.setTimeout(() => (saveMine.textContent = "Save as my template"), 1800);
  };

  drawForm();
  changed();
  (form.querySelector("textarea") as HTMLTextAreaElement | null)?.focus();
}

/** The front page block in the editor: a card with the typeset page. */
export const FrontPage = Node.create({
  name: "frontPage",
  group: "block",
  atom: true,
  selectable: true,
  draggable: false,
  addAttributes: () => ({
    template: { default: "plain" },
    fields: { default: "{}" },
  }),
  parseHTML: () => [{ tag: "div[data-front-page]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", { "data-front-page": "", ...HTMLAttributes }],
  addNodeView() {
    return ({ editor, node, getPos }) => {
      const dom = document.createElement("div");
      dom.className = "front-card";
      dom.contentEditable = "false";
      const img = document.createElement("img");
      img.alt = "Front page";
      const side = document.createElement("div");
      side.className = "front-side";
      const title = Object.assign(document.createElement("strong"), { textContent: "Front page" });
      const sub = Object.assign(document.createElement("span"), { className: "front-sub" });
      const edit = Object.assign(document.createElement("button"), { className: "small", textContent: "Edit front page", title: "Change the template or the details (or double-click the page)" });
      side.append(title, sub, edit);
      dom.append(img, side);
      let current = node;
      let url = "";
      let shown = "";
      const pos = () => (typeof getPos === "function" ? getPos() : undefined);
      const open = () => {
        const p = pos();
        if (p === undefined) return;
        openFrontPageEditor(
          { template: current.attrs.template, fields: parseFields(current.attrs.fields) },
          (template, fields) => {
            const at = pos();
            if (at !== undefined) editor.view.dispatch(editor.state.tr.setNodeMarkup(at, undefined, { template, fields }));
          },
          () => {
            const at = pos();
            if (at !== undefined) editor.view.dispatch(editor.state.tr.delete(at, at + current.nodeSize));
          },
        );
      };
      const draw = async () => {
        const key = current.attrs.template + current.attrs.fields;
        sub.textContent = templateName(current.attrs.template);
        const f = parseFields(current.attrs.fields);
        title.textContent = f.title ? `Front page: ${f.title.split("\n")[0]}` : "Front page";
        if (key === shown) return;
        shown = key;
        try {
          const u = await picture(current.attrs.template, f);
          if (url) URL.revokeObjectURL(url);
          url = u;
          img.src = u;
        } catch {
          /* the preview pane shows any problem */
        }
      };
      void draw();
      edit.addEventListener("click", open);
      dom.addEventListener("dblclick", open);
      dom.addEventListener("mousedown", (e) => {
        if (e.target === edit) return;
        const p = pos();
        if (p === undefined) return;
        e.preventDefault();
        editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, p)));
      });
      // Redrawn when the paper size or fonts change.
      const onLayout = () => ((shown = ""), void draw());
      document.addEventListener("scrift:layout", onLayout);
      return {
        dom,
        update: (updated) => {
          if (updated.type.name !== "frontPage") return false;
          current = updated;
          void draw();
          return true;
        },
        stopEvent: (e) => e.target === edit,
        ignoreMutation: () => true,
        destroy: () => {
          document.removeEventListener("scrift:layout", onLayout);
          if (url) URL.revokeObjectURL(url);
        },
      };
    };
  },
});
