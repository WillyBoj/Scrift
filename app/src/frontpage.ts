// Insert → Front page: a title page made from a template (core/src/
// frontpage.rs does the typesetting). The editor shows it as a card with a
// small picture of the typeset page; the dialog has the templates, the
// fields and a live preview. Kept in the document as one block.

import { Node } from "@tiptap/core";
import { NodeSelection } from "@tiptap/pm/state";
import { invoke } from "@tauri-apps/api/core";
import { askText, sure } from "./ui";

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
  /** The second colour, in templates that have one. */
  accent?: string;
  /** "document": the document's font instead of the template's. */
  font?: string;
}

interface Template {
  id: string;
  name: string;
    about: string;
  /** Its heading in the gallery. */
  group: "Simple" | "With a design" | "Above the text";
  /** The colours it starts with; `accent` only if it has a second one. */
  color?: string;
  accent?: string;
  /** It has a font of its own. */
  ownFont?: boolean;
  /** The logo has a fixed place, or there is none to choose. */
  fixedLogo?: boolean;
  kind?: { en: string; da: string };
  institution?: { en: string; da: string };
}

/** Documents from before Scrift 1.0 can have "thesis-b5", which is now the
 * thesis template on B5 paper. */
const currentId = (id: string) => (id === "thesis-b5" ? "thesis" : id);

const THESIS = { en: "Master's thesis", da: "Speciale" };
const REPORT = { en: "Report", da: "Rapport" };
const ASSIGNMENT = { en: "Assignment", da: "Opgave" };
const DESIGN = { group: "With a design", ownFont: true } as const;

/** The same templates, in the same order, with the same colours, as
 * core/src/frontpage.rs. */
export const FRONT_TEMPLATES: Template[] = [
  {
    id: "thesis",
        name: "Thesis",
    group: "Simple",

    about: "Institution and logo at the top, the title in the middle, supervisors and date at the bottom. Fits A4 and B5 paper (Layout → Paper).",
    kind: THESIS,
    institution: { en: "University of …\nFaculty of …\nDepartment of …", da: "… Universitet\n… Fakultet\nInstitut for …" },
  },
  { id: "plain", name: "Classic", group: "Simple", about: "Everything centred, like a LaTeX title page." },
  { id: "report", name: "Report", group: "Simple", about: "A coloured band across the top with the title.", kind: REPORT },
  { id: "modern", name: "Modern", group: "Simple", about: "A coloured bar down the side and a large title." },
  { id: "article", name: "Journal article", group: "Above the text", fixedLogo: true, about: "A title block at the top of the first page, with the text below it. No page of its own." },
  { id: "assignment", name: "Assignment", group: "Above the text", color: "#26364d", accent: "#d9683c", fixedLogo: true, about: "A heading for a short paper: course or institution, title, and your name, with the text below it. No page of its own.", kind: ASSIGNMENT },
  { id: "frame", name: "Frame", ...DESIGN, color: "#6b2737", accent: "#b8903f", about: "A double frame with corner pieces, and everything centred.", kind: THESIS },
  { id: "overview", name: "Overview", ...DESIGN, color: "#0f5257", accent: "#c8452f", about: "A large title at the top and the details in a ruled list at the bottom.", kind: THESIS },
  { id: "notebook", name: "Notebook", ...DESIGN, color: "#2f6f5e", accent: "#1d3a36", fixedLogo: true, about: "A dotted cover with a spine, and a label with the title and details.", kind: ASSIGNMENT },
  { id: "panel", name: "Side panel", ...DESIGN, color: "#40305e", accent: "#f08a5d", fixedLogo: true, about: "The logo and details on a coloured panel beside a large title.", kind: THESIS },
  { id: "waves", name: "Waves", ...DESIGN, color: "#12355b", accent: "#3aa6b9", about: "The title over layered waves, with the details on the lowest one.", kind: REPORT },
  { id: "tiles", name: "Tiles", ...DESIGN, color: "#1f3c88", accent: "#ee6f57", fixedLogo: true, about: "A pattern of geometric tiles above the title. With a picture there are fewer tiles.", kind: THESIS },
  { id: "photo", name: "Photo", ...DESIGN, color: "#22404a", accent: "#e9a23b", fixedLogo: true, about: "Your picture across the top, with the title on a panel over its edge. Until you choose a picture there is a drawn landscape.", kind: REPORT },
  { id: "poster", name: "Poster", ...DESIGN, color: "#ffc629", accent: "#1b1e24", about: "The whole page in colour, with a very large title.", kind: REPORT },

];

const FIELDS: [keyof FrontFields, string, string, boolean][] = [
  ["kind", "Type", "Such as Master's thesis, PhD thesis, Report", false],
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
    for (const s of v as SavedTemplate[]) {
      if (s?.template) s.template = currentId(s.template);
      if (s?.fields && !s.fields.color && s.template === "thesis") s.fields.color = OLD_THESIS_COLOR;
    }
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
  return FRONT_TEMPLATES.find((t) => t.id === currentId(id))?.name ?? "Classic";
}

/** The colour of templates that name none (core/src/frontpage.rs). */
const COLOR = "#3f4a5a";
/** What thesis front pages made before Scrift 1.0 have when none was chosen. */
const OLD_THESIS_COLOR = "#7d2a35";

/** Typesets a front page; resolves to an object URL of the SVG. */
async function picture(template: string, fields: FrontFields): Promise<string> {
  const svg = await invoke<string>("front_page_preview", {
    block: { type: "frontPage", attrs: { template, fields: JSON.stringify(fields) } },
  });
  return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
}

/** What the dialog needs from the rest of the app. */
export interface FrontContext {
  lang: string;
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
  let template = currentId(start?.template ?? "thesis");
  const fields: FrontFields = { ...(start?.fields ?? {}), ...(prefill ?? {}) };
  if (!start) {
    const t = FRONT_TEMPLATES.find((x) => x.id === template)!;
    fields.kind ??= t.kind?.[lang.startsWith("da") ? "da" : "en"] ?? "";
    fields.institution ??= t.institution?.[lang.startsWith("da") ? "da" : "en"] ?? "";
    fields.date ??= today(lang);
  }
    const templateOf = (id: string) => FRONT_TEMPLATES.find((t) => t.id === id);

  const oldThesis = !!start && currentId(start.template) === "thesis" && !start.fields.color;
  /** The colour a template has when none was chosen. */
  const templateColor = (id: string) => (oldThesis && id === "thesis" ? OLD_THESIS_COLOR : (templateOf(id)?.color ?? COLOR));
  const withColor = (id: string, f: FrontFields): FrontFields => {
    const accent = templateOf(id)?.accent;
    return { ...f, color: f.color || templateColor(id), ...(accent ? { accent: f.accent || accent } : {}) };
  };
  // A template's own colours are not a choice: another template brings its own.
  if (fields.color === templateColor(template)) delete fields.color;
  if (fields.accent === templateOf(template)?.accent) delete fields.accent;
  const startJson = JSON.stringify({ template, fields });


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
    const section = (name: string) => gallery.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: name }));
  const groups = ["Simple", "With a design", "Above the text"] as const;
  const builtIn = groups.flatMap((g) => FRONT_TEMPLATES.filter((t) => t.group === g)).map((t, i, all) => {
    if (t.group !== all[i - 1]?.group) section(t.group);

    const { b, img } = tile(t.name, t.about, () => pick(t.id));
    tiles.set(t.id, b);
    return [t, img] as const;
  });
  const mine = savedTemplates();
  if (mine.length) section("My templates");
  for (const s of mine) {
    const del = Object.assign(document.createElement("span"), { className: "fp-del", textContent: "×", title: "Delete this template" });
    del.onclick = async (e) => {
      e.stopPropagation();
      if (!(await sure(`Delete your template “${s.name}”?`, "Delete"))) return;
      // By name: the places change when another one is deleted.
      const all = savedTemplates().filter((x) => x.name !== s.name);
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
      const f = { ...sampleFields(), logo: fields.logo, color: fields.color, accent: fields.accent, font: fields.font };
      if (!fields.kind && t.kind) f.kind = t.kind[lang.startsWith("da") ? "da" : "en"];
      try {
        const u = await picture(t.id, withColor(t.id, f));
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
    if (fields.logo && !t.fixedLogo) {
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
    grid.append(Object.assign(document.createElement("label"), { textContent: "Picture", title: template === "photo" ? "The picture across the top of the page" : "A picture in the middle of the front page" }), picRow);
    // Colour
    const colourRow = document.createElement("div");
    colourRow.className = "fp-row";
    const colourInput = (key: "color" | "accent", own: string, title: string) => {
      const input = Object.assign(document.createElement("input"), { type: "color", value: fields[key] || own, title });
      input.setAttribute("aria-label", title);
      input.oninput = () => {
        fields[key] = input.value;
        reset.disabled = false;
        changed(false);
      };
      return input;
    };
    const reset = Object.assign(document.createElement("button"), {
      className: "small",
      textContent: t.accent ? "Template's colours" : "Template's colour",
      disabled: !fields.color && !(t.accent && fields.accent),
    });
    reset.onclick = () => {
      delete fields.color;
      delete fields.accent;
      drawForm();
      changed();
    };
    colourRow.append(colourInput("color", templateColor(template), "Main colour"));
    if (t.accent) colourRow.append(colourInput("accent", t.accent, "Second colour"));
    colourRow.append(reset);
    if (template !== "plain") grid.append(Object.assign(document.createElement("label"), { textContent: t.accent ? "Colours" : "Colour" }), colourRow);
    if (t.ownFont) {
      const font = document.createElement("select");
      for (const [v, l] of [["", "Template's font"], ["document", "Same as the document"]]) font.append(new Option(l, v, false, (fields.font ?? "") === v));
      font.onchange = () => {
        if (font.value) fields.font = font.value;
        else delete fields.font;
        changed();
      };
      grid.append(Object.assign(document.createElement("label"), { textContent: "Font" }), font);
    }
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
  const tryClose = async () => {
    if (JSON.stringify({ template, fields }) !== startJson && !(await sure("Close without saving the front page?", "Close without saving"))) return;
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
  remove.onclick = async () => {
    if (!(await sure("Remove the front page from the document? (Undo brings it back.)", "Remove"))) return;
    close();
    onRemove?.();
  };
  saveMine.onclick = async () => {
    const name = await askText("Save as my template", fields.institution?.split("\n")[0] || templateName(template));
    if (!name) return;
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
      accent: withColor(template, fields).accent,
      font: fields.font,

    };
    const all = savedTemplates().filter((s) => s.name !== name);
    all.push({ name, template, fields: keep });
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
