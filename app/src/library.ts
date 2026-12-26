// The image library: a side panel listing every image in the document's
// assets folder, with thumbnails, where each is used, and actions to
// insert, update from the original, replace, rename, show and delete.

import { panelsOf } from "./references";
import { invoke } from "@tauri-apps/api/core";
import { ask, open, save } from "@tauri-apps/plugin-dialog";
import { openCropDialog, type Crop } from "./crop";
import { helpDialog } from "./help";
import { parseFields } from "./frontpage";
import type { Editor } from "@tiptap/core";

export type AssetInfo = {
  name: string;
  src: string;
  kind: string;
  bytes: number;
  modified: number;
  source: string | null;
  source_status: "none" | "linked" | "changed" | "missing";
  /** left, top, right, bottom as fractions; the file itself is uncut. */
  crop: Crop | null;
};
type ImportedFigure = { src: string; label: string };

export const IMAGE_TYPES = ["pdf", "svg", "png", "jpg", "jpeg", "gif", "webp"];
export const DRAG_TYPE = "application/x-scrift-src";

const thumbUrls = new Map<string, { stamp: number; url: string }>();

/** A thumbnail URL for an image, rendered by Typst and cached per version. */
export async function thumbnailUrl(name: string, stamp: number): Promise<string | null> {
  const cached = thumbUrls.get(name);
  if (cached && cached.stamp === stamp) return cached.url;
  try {
    const svg = await invoke<string>("asset_thumbnail", { name });
    if (cached) URL.revokeObjectURL(cached.url);
    const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
    thumbUrls.set(name, { stamp, url });
    return url;
  } catch {
    return null;
  }
}

/** Stand for a place that is not a figure (see usage). */
const SIGNATURE = 0;
const FRONT_PAGE = -1;

/** The logo and the picture of a front page. */
function frontPictures(fields: string): string[] {
  const f = parseFields(fields);
  return [f.logo, f.image].filter((s): s is string => !!s);
}

/** Where each image is used: figure numbers in document order. */
function usage(editor: Editor): Map<string, number[]> {
  const used = new Map<string, number[]>();
  let n = 0;
  const note = (src: string, fig: number) => {
    const list = used.get(src) ?? [];
    if (!list.includes(fig)) list.push(fig);
    used.set(src, list);
  };
  editor.state.doc.descendants((node) => {
    if (node.type.name === "figure") {
      n++;
      note(node.attrs.src, n);
      // Pictures used as panels of a figure.
      for (const p of panelsOf(node.attrs)?.panels ?? []) if (p.src) note(p.src, n);
    }
    // A signature's picture is in the library too, and the front page's.
    if (node.type.name === "signature" && node.attrs.src) note(node.attrs.src, SIGNATURE);
    if (node.type.name === "frontPage") for (const src of frontPictures(node.attrs.fields)) note(src, FRONT_PAGE);
  });
  return used;
}

/** Points everything using `oldSrc` at `newSrc` (after rename/replace). */
function retarget(editor: Editor, oldSrc: string, newSrc: string) {
  if (oldSrc === newSrc) return;
  const tr = editor.state.tr;
  editor.state.doc.descendants((node, pos) => {
    const set = (attrs: object) => tr.setNodeMarkup(pos, undefined, { ...node.attrs, ...attrs });
    if (node.type.name === "figure") {
      const p = panelsOf(node.attrs);
      if (p?.panels.some((x) => x.src === oldSrc)) {
        for (const x of p.panels) if (x.src === oldSrc) x.src = newSrc;
        set({ panels: JSON.stringify(p) });
      } else if (node.attrs.src === oldSrc) set({ src: newSrc });
    }
    if (node.type.name === "signature" && node.attrs.src === oldSrc) set({ src: newSrc });
    if (node.type.name === "frontPage" && frontPictures(node.attrs.fields).includes(oldSrc)) {
      const f = parseFields(node.attrs.fields);
      if (f.logo === oldSrc) f.logo = newSrc;
      if (f.image === oldSrc) f.image = newSrc;
      set({ fields: JSON.stringify(f) });
    }
  });
  // The file has its new name for good, so Undo leaves this alone.
  if (tr.docChanged) editor.view.dispatch(tr.setMeta("addToHistory", false));
}

/** Pictures renamed since the document was opened: old path → new path. */
const renamed = new Map<string, string>();

function noteRename(oldSrc: string, newSrc: string) {
  if (oldSrc === newSrc) return;
  for (const [from, to] of renamed) if (to === oldSrc) renamed.set(from, newSrc);
  renamed.set(oldSrc, newSrc);
  renamed.delete(newSrc);
}

/** Undo can bring back a figure from before its picture got another name. */
async function followRenames(editor: Editor) {
  if (!renamed.size) return;
  const used = usage(editor);
  if (![...renamed.keys()].some((src) => used.has(src))) return;
  const assets = await invoke<AssetInfo[]>("list_assets").catch(() => null);
  if (!assets) return;
  for (const [from, to] of [...renamed]) {
    // A new picture may have been given the old name.
    if (assets.some((a) => a.src === from)) renamed.delete(from);
    else retarget(editor, from, to);
  }
}

/** Reads a dropped/pasted file and adds it to the library. */
export async function importFile(file: File): Promise<ImportedFigure> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return invoke<ImportedFigure>("import_figure_bytes", { name: file.name || "pasted-image.png", data: btoa(binary) });
}

export function isImageFile(file: File) {
  const ext = file.name.split(".").pop()?.toLowerCase() ?? "";
  return IMAGE_TYPES.includes(ext) || file.type.startsWith("image/");
}

export class ImageLibrary {
  private list: HTMLElement;
  private updateAllBtn: HTMLButtonElement;
  private assets: AssetInfo[] = [];
  private timer: number | undefined;
  /** The picture picked out with a figure's Image library button. */
  private picked: string | null = null;

  constructor(
    private root: HTMLElement,
    private editor: Editor,
    private setStatus: (text: string, isError?: boolean) => void,
    /** Called after images change on disk, so the preview is redrawn. */
    private onFilesChanged: () => void,
  ) {
    root.innerHTML = `
      <div class="library-head pane-head">
        <span class="pane-title">Images</span>
        <div class="spacer"></div>
        <button class="small" data-act="import" title="Add images to the library without inserting them">Import</button>
        <button class="small icon-x" data-act="close" title="Close the images pane" aria-label="Close the images pane">×</button>
      </div>
      <button class="small update-all" hidden>Update all</button>
      <div class="library-list"></div>
      <p class="library-hint">Drag an image into the text, or click Insert. Images imported here remember their original file, so a new version from R or Stata can be brought in with Update.</p>
      <p class="library-hint">Pictures can be PDF, SVG, PNG, JPG, GIF or WebP. <button class="link-btn" data-act="formats">All file formats</button></p>`;
    this.list = root.querySelector(".library-list")!;
    this.updateAllBtn = root.querySelector(".update-all")!;
    root.querySelector('[data-act="import"]')!.addEventListener("click", () => this.importDialog());
    root.querySelector('[data-act="close"]')!.addEventListener("click", () => this.toggle(false));
    root.querySelector('[data-act="formats"]')!.addEventListener("click", () => helpDialog(setStatus, "files-you-can-import-into-a-document"));
    this.updateAllBtn.addEventListener("click", () => this.updateAll());

    // Files dropped on the panel are added to the library only.
    root.addEventListener("dragover", (e) => {
      if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
    });
    root.addEventListener("drop", async (e) => {
      const files = [...(e.dataTransfer?.files ?? [])].filter(isImageFile);
      if (!files.length) return;
      e.preventDefault();
      for (const f of files) await importFile(f).catch((err) => this.setStatus(String(err), true));
      await this.refresh();
    });

    editor.on("update", () => void followRenames(editor));

    // Notice new versions written by R/Stata when the user comes back.
    window.addEventListener("focus", () => this.visible && void this.refresh());
  }

  get visible() {
    return !this.root.hidden;
  }

  toggle(show = !this.visible) {
    this.root.hidden = !show;
    document.body.classList.toggle("library-open", show);
    window.clearInterval(this.timer);
    if (!show) this.picked = null;
    if (show) {
      void this.refresh();
      this.timer = window.setInterval(() => void this.refresh(), 10_000);
    }
  }

  /** Another document is open. */
  opened() {
    renamed.clear();
    if (this.visible) void this.refresh();
  }

  async refresh() {
    try {
      this.assets = await invoke<AssetInfo[]>("list_assets");
    } catch {
      this.assets = [];
    }
    this.render();
  }

  /** Opens the library with one picture picked out (from a figure's quick button). */
  async reveal(src: string) {
    this.picked = src;
    if (!this.visible) this.toggle(true);
    await this.refresh();
    const el = [...this.list.querySelectorAll<HTMLElement>(".asset")].find((a) => a.dataset.src === src);
    if (!el) {
      this.setStatus(`${src.split("/").pop()} is not in the image library`, true);
      return;
    }
    el.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }

  private render() {
    const used = usage(this.editor);
    const changed = this.assets.filter((a) => a.source_status === "changed");
    this.updateAllBtn.hidden = changed.length === 0;
    this.updateAllBtn.textContent = `Update all (${changed.length})`;

    if (!this.assets.length) {
      this.list.innerHTML = `<p class="library-empty">No images yet. Click Import or drop files here.</p>`;
      return;
    }
    this.list.replaceChildren(...this.assets.map((a) => this.item(a, used.get(a.src) ?? [])));
  }

  private item(a: AssetInfo, figures: number[]): HTMLElement {
    const el = document.createElement("div");
    el.className = "asset";
    el.dataset.src = a.src;
    el.classList.toggle("picked", a.src === this.picked);
    el.draggable = true;
    el.addEventListener("dragstart", (e) => {
      e.dataTransfer?.setData(DRAG_TYPE, a.src);
      e.dataTransfer?.setData("text/plain", a.src);
    });

    const thumb = document.createElement("div");
    thumb.className = "asset-thumb";
    thumb.textContent = a.kind.toUpperCase();
    void thumbnailUrl(a.name, a.modified).then((url) => {
      if (!url) return;
      const img = document.createElement("img");
      img.src = url;
      img.alt = a.name;
      thumb.replaceChildren(img);
    });

    const info = document.createElement("div");
    info.className = "asset-info";
    const name = document.createElement("div");
    name.className = "asset-name";
    name.textContent = a.name;
    name.title = a.source ? `Original: ${a.source}` : "Original file unknown (dropped or pasted)";
    const meta = document.createElement("div");
    meta.className = "asset-meta";
    const figs = figures.filter((f) => f > 0);
    const places = [
      ...(figs.length ? [figs.length === 1 ? `Figure ${figs[0]}` : `Figures ${figs.join(", ")}`] : []),
      ...(figures.includes(FRONT_PAGE) ? ["Front page"] : []),
      ...(figures.includes(SIGNATURE) ? ["Signature"] : []),
    ];
    meta.textContent = places.join(" · ") || "Not used";
    if (a.crop) meta.textContent += " · cropped";
    info.append(name, meta);

    if (a.source_status === "changed") {
      const badge = document.createElement("button");
      badge.className = "small badge-update";
      badge.textContent = "Update available";
      badge.title = `A newer version of ${a.source} exists. Click to bring it in.`;
      badge.onclick = () => this.update(a);
      info.append(badge);
    } else if (a.source_status === "missing") {
      const note = document.createElement("div");
      note.className = "asset-missing";
      note.textContent = "Original not found";
      note.title = `${a.source} is not on this computer`;
      info.append(note);
    }

    const actions = document.createElement("div");
    actions.className = "asset-actions";
    const btn = (label: string, title: string, fn: () => void, disabled = false) => {
      const b = document.createElement("button");
      b.className = "small";
      b.textContent = label;
      b.title = title;
      b.disabled = disabled;
      b.onclick = fn;
      actions.append(b);
    };
    btn("Insert", "Insert as a figure at the cursor", () => this.insert(a));
    btn("Replace", "Replace with another file; figures using it update", () => this.replace(a));
    btn("Rename", "Rename the image file", () => this.rename(a, name));
    btn("Crop", a.crop ? "Change or take away the crop" : "Cut the picture down; the file is not changed", () => void this.crop(a));
    const original = !!a.source && (a.source_status === "linked" || a.source_status === "changed");
    btn(
      original ? "Show original" : "Save a copy",
      original ? `Show the original file in its folder: ${a.source}` : "The original file isn't on this computer: save a copy of the picture from the document",
      () => this.show(a),
    );
    btn("Delete", figures.length ? "Used in the document; remove it there first" : "Delete from the library", () => this.remove(a), figures.length > 0);
    info.append(actions);

    el.append(thumb, info);
    return el;
  }

  private insert(a: AssetInfo) {
    const label = `fig:${a.name.replace(/\.[^.]+$/, "").toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
    this.editor.chain().focus().insertFigure({ src: a.src, label }).run();
  }

  private async importDialog() {
    const picked = await open({ multiple: true, filters: [{ name: "Images", extensions: IMAGE_TYPES }] });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    for (const path of paths) {
      await invoke("import_figure", { path }).catch((e) => this.setStatus(String(e), true));
    }
    if (paths.length) this.setStatus(`${paths.length} image${paths.length > 1 ? "s" : ""} added to the library`);
    await this.refresh();
  }

  private async update(a: AssetInfo) {
    try {
      await invoke("refresh_asset", { name: a.name });
      this.setStatus(`Updated ${a.name} from its original`);
      this.onFilesChanged();
    } catch (e) {
      this.setStatus(String(e), true);
    }
    await this.refresh();
  }

  private async updateAll() {
    const changed = this.assets.filter((x) => x.source_status === "changed");
    for (const a of changed) await invoke("refresh_asset", { name: a.name }).catch(() => {});
    this.setStatus(`Updated ${changed.length} image${changed.length > 1 ? "s" : ""}`);
    this.onFilesChanged();
    await this.refresh();
  }

  private async crop(a: AssetInfo) {
    const url = await thumbnailUrl(a.name, a.modified);
    if (!url) return this.setStatus(`${a.name} could not be shown`, true);
    openCropDialog(a.name, url, a.crop, (crop) => {
      void (async () => {
        try {
          await invoke("set_asset_crop", { name: a.name, crop });
          this.setStatus(crop ? `Cropped ${a.name}` : `Took the crop away from ${a.name}`);
          this.onFilesChanged();
        } catch (e) {
          this.setStatus(String(e), true);
        }
        await this.refresh();
      })();
    });
  }

  private async replace(a: AssetInfo) {
    const path = await open({ multiple: false, filters: [{ name: "Images", extensions: IMAGE_TYPES }] });
    if (typeof path !== "string") return;
    try {
      const newSrc = await invoke<string>("replace_asset", { name: a.name, path });
      noteRename(a.src, newSrc);
      retarget(this.editor, a.src, newSrc);
      this.setStatus(`Replaced ${a.name}`);
      this.onFilesChanged();
    } catch (e) {
      this.setStatus(String(e), true);
    }
    await this.refresh();
  }

  private rename(a: AssetInfo, nameEl: HTMLElement) {
    const input = document.createElement("input");
    const stem = a.name.replace(/\.[^.]+$/, "");
    input.value = stem;
    input.className = "asset-rename";
    nameEl.replaceChildren(input);
    input.focus();
    input.select();
    let done = false;
    const finish = async (save: boolean) => {
      if (done) return;
      done = true;
      if (save && input.value.trim() && input.value.trim() !== stem) {
        try {
          const newSrc = await invoke<string>("rename_asset", { name: a.name, newName: input.value.trim() });
          noteRename(a.src, newSrc);
          retarget(this.editor, a.src, newSrc);
          this.setStatus(`Renamed to ${newSrc.split("/").pop()}`);
        } catch (e) {
          this.setStatus(String(e), true);
        }
      }
      await this.refresh();
    };
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") void finish(true);
      if (e.key === "Escape") void finish(false);
    });
    input.addEventListener("blur", () => void finish(true));
  }

  /**
   * Shows the original file (an R or Stata figure, say) in its folder. A
   * picture with no original on this computer is saved as a copy instead:
   * the document's own copy lives inside the .scrift file.
   */
  private async show(a: AssetInfo) {
    if (a.source && (a.source_status === "linked" || a.source_status === "changed")) {
      await invoke("show_in_folder", { path: a.source }).catch((e) => this.setStatus(String(e), true));
      return;
    }
    const ext = a.name.split(".").pop() ?? "";
    const dest = await save({ title: "Save a copy of the picture", defaultPath: a.name, filters: ext ? [{ name: ext.toUpperCase(), extensions: [ext] }] : [] });
    if (!dest) return;
    try {
      await invoke("save_asset_copy", { relative: a.src, dest });
      this.setStatus(`Saved a copy as ${dest}`);
    } catch (e) {
      this.setStatus(String(e), true);
    }
  }

  private async remove(a: AssetInfo) {
    const ok = await ask(`Delete ${a.name} from the document's image library? This cannot be undone.`, {
      title: "Delete image",
      kind: "warning",
    });
    if (!ok) return;
    await invoke("delete_asset", { name: a.name }).catch((e) => this.setStatus(String(e), true));
    await this.refresh();
  }

  /** Re-render usage after document edits (cheap; no disk access). */
  private changeTimer = 0;
  /** Redrawn shortly after typing stops, not on every keystroke. */
  documentChanged() {
    if (!this.visible) return;
    window.clearTimeout(this.changeTimer);
    this.changeTimer = window.setTimeout(() => this.visible && this.render(), 400);
  }
}
