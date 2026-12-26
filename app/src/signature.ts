// Signatures (Insert → Signature): a picture of your signature over a
// line, with your name and an optional role, place and date under it, for
// co-author declarations, letters and a thesis preface. The picture comes
// from a file or is drawn with the mouse or a pen, and is kept in Scrift's
// own settings on this computer so the next signature is one click. It is
// a picture of a signature, not a digital (certificate) signature.

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { NodeSelection } from "@tiptap/pm/state";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { loadThumbnail } from "./extensions";
import { base64Bytes, button, check, dialog, field, numberInput, section, select, textAttribute, textInput, withUnit } from "./ui";
import { placeBelow } from "./below";

type Saved = { data: string; kind: string; name: string; role: string; place: string };
type Status = (text: string, error?: boolean) => void;

declare module "@tiptap/core" {
  interface Commands<ReturnType> {
    signature: {
      insertSignature: (attrs: Record<string, unknown>) => ReturnType;
    };
  }
}

export const Signature = Node.create({
  name: "signature",
  group: "block",
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return {
      src: { default: "" },
      name: textAttribute("name"),
      role: textAttribute("role"),
      place: textAttribute("place"),
      date: textAttribute("date"),
      align: { default: "left" },
      width: { default: 5 },
      line: { default: true },
    };
  },
  parseHTML: () => [{ tag: "div[data-signature]" }],
  renderHTML: ({ HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-signature": "", class: "signature-card" })],
  addNodeView() {
    return ({ node }) => {
      let current = node;
      let url: string | null = null;
      const dom = document.createElement("div");
      dom.className = "signature-card";
      dom.contentEditable = "false";
      dom.title = "A signature (a picture, not a digital signature). Double-click to change it.";
      const pic = document.createElement("div");
      pic.className = "signature-pic";
      const rule = document.createElement("div");
      rule.className = "signature-line";
      const lines = document.createElement("div");
      lines.className = "signature-text";
      dom.append(pic, rule, lines);
      const load = async () => {
        const next = current.attrs.src ? await loadThumbnail(current.attrs.src) : null;
        if (url) URL.revokeObjectURL(url);
        url = next;
        pic.replaceChildren();
        if (url) pic.append(Object.assign(document.createElement("img"), { src: url, alt: "Signature" }));
        else pic.textContent = current.attrs.src ? "" : "(no picture: signed by hand on paper)";
      };
      const show = () => {
        dom.dataset.align = current.attrs.align;
        dom.style.setProperty("--sig-width", `${Number(current.attrs.width) * 37.8 * 0.6}px`);
        rule.hidden = current.attrs.line === false;
        const when = [current.attrs.place, current.attrs.date].filter((x: string) => x?.trim()).join(", ");
        lines.replaceChildren(
          ...[current.attrs.name, current.attrs.role, when]
            .filter((x: string) => x?.trim())
            .map((t: string) => Object.assign(document.createElement("div"), { textContent: t })),
        );
      };
      show();
      void load();
      return {
        dom,
        update: (updated) => {
          if (updated.type.name !== "signature") return false;
          const srcChanged = updated.attrs.src !== current.attrs.src;
          current = updated;
          show();
          if (srcChanged) void load();
          return true;
        },
        destroy: () => {
          if (url) URL.revokeObjectURL(url);
        },
      };
    };
  },
  addCommands() {
    return {
      insertSignature:
        (attrs) =>
        ({ chain }) =>
          chain()
            .command(placeBelow)
            .insertContent([{ type: this.name, attrs }, { type: "paragraph" }])
            .run(),
    };
  },
});

function today(lang: string) {
  return new Date().toLocaleDateString(lang === "da" ? "da-DK" : "en-GB", { day: "numeric", month: "long", year: "numeric" });
}

/** A pad to draw a signature on with the mouse, a pen or a finger. */
function drawPad() {
  const wrap = document.createElement("div");
  wrap.className = "sig-pad";
  const canvas = document.createElement("canvas");
  const W = 640;
  const H = 220;
  canvas.width = W * 2;
  canvas.height = H * 2;
  canvas.style.width = `${W}px`;
  canvas.style.height = `${H}px`;
  const ctx = canvas.getContext("2d")!;
  ctx.scale(2, 2);
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  ctx.strokeStyle = "#1a1f3a";
  let drawing = false;
  let used = false;
  let last: { x: number; y: number; w: number } | null = null;
  const at = (e: PointerEvent) => {
    const r = canvas.getBoundingClientRect();
    // A pen's pressure makes the line thicker; a mouse draws an even line.
    const p = e.pointerType === "pen" && e.pressure > 0 ? e.pressure : 0.5;
    return { x: ((e.clientX - r.left) / r.width) * W, y: ((e.clientY - r.top) / r.height) * H, w: 1.2 + p * 2.6 };
  };
  canvas.addEventListener("pointerdown", (e) => {
    drawing = true;
    used = true;
    canvas.setPointerCapture(e.pointerId);
    last = at(e);
    ctx.beginPath();
    ctx.arc(last.x, last.y, last.w / 2, 0, Math.PI * 2);
    ctx.fillStyle = ctx.strokeStyle;
    ctx.fill();
  });
  canvas.addEventListener("pointermove", (e) => {
    if (!drawing || !last) return;
    for (const ev of e.getCoalescedEvents?.() ?? [e]) {
      const p = at(ev);
      ctx.lineWidth = (last.w + p.w) / 2;
      ctx.beginPath();
      ctx.moveTo(last.x, last.y);
      ctx.lineTo(p.x, p.y);
      ctx.stroke();
      last = p;
    }
  });
  const end = () => {
    drawing = false;
    last = null;
  };
  canvas.addEventListener("pointerup", end);
  canvas.addEventListener("pointercancel", end);
  const base = document.createElement("div");
  base.className = "sig-pad-base";
  base.textContent = "Sign above the line";
  const clear = button("Clear", () => {
    ctx.clearRect(0, 0, W, H);
    used = false;
  });
  clear.className = "small";
  wrap.append(canvas, base, clear);
  /** The drawing cut down to what was drawn, as PNG base64; null if empty. */
  const png = (): string | null => {
    if (!used) return null;
    const { data, width, height } = ctx.getImageData(0, 0, canvas.width, canvas.height);
    let [x0, y0, x1, y1] = [width, height, -1, -1];
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (data[(y * width + x) * 4 + 3] > 8) {
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
      }
    }
    if (x1 < 0) return null;
    const pad = 8;
    x0 = Math.max(0, x0 - pad);
    y0 = Math.max(0, y0 - pad);
    x1 = Math.min(width - 1, x1 + pad);
    y1 = Math.min(height - 1, y1 + pad);
    const out = document.createElement("canvas");
    out.width = x1 - x0 + 1;
    out.height = y1 - y0 + 1;
    out.getContext("2d")!.drawImage(canvas, x0, y0, out.width, out.height, 0, 0, out.width, out.height);
    return out.toDataURL("image/png").split(",")[1] ?? null;
  };
  return { el: wrap, png };
}

/** Insert → Signature, or (with `pos`) change the signature there. */
export async function signatureDialog(editor: Editor, opts: { lang: string; status: Status; pos?: number }) {
  const existing = opts.pos !== undefined ? editor.state.doc.nodeAt(opts.pos) : null;
  const saved = await invoke<Saved | null>("get_signature").catch(() => null);
  const a = existing?.attrs ?? {};
  const d = dialog(existing ? "Signature" : "Insert signature", {
    className: "signature-dialog",
    note: "A picture of your signature, not a digital (certificate) signature. It stays on this computer.",
    onClose: () => editor.commands.focus(),
  });

  // The picture: the one kept, a file, or drawn here.
  let picture: { data: string; kind: string } | null = null;
  let mode: "keep" | "saved" | "draw" | "file" | "none" = existing ? "keep" : saved ? "saved" : "draw";
  const preview = document.createElement("div");
  preview.className = "sig-preview";
  const pad = drawPad();
  const showPicture = (data: string | null, kind = "png") => {
    preview.replaceChildren();
    if (!data) return;
    const type = kind === "svg" ? "image/svg+xml" : kind === "jpg" ? "image/jpeg" : "image/png";
    const img = document.createElement("img");
    img.src = URL.createObjectURL(new Blob([base64Bytes(data)], { type }));
    img.alt = "Signature";
    preview.append(img);
  };
  const choices = document.createElement("div");
  choices.className = "modal-tabs";
  const tab = (m: typeof mode, label: string, hidden = false) => {
    const b = button(label, () => setMode(m));
    b.classList.add("small");
    b.dataset.mode = m;
    b.hidden = hidden;
    choices.append(b);
  };
  tab("keep", "Keep this picture", !existing?.attrs.src);
  tab("saved", "My saved signature", !saved);
  tab("draw", "Draw");
  tab("file", "From a file…");
  tab("none", "No picture");
  const setMode = async (m: typeof mode) => {
    if (m === "file") {
      const path = await open({ multiple: false, title: "A picture of your signature", filters: [{ name: "Picture", extensions: ["png", "jpg", "jpeg", "svg"] }] });
      if (typeof path !== "string") return;
      try {
        const s = await invoke<Saved>("read_signature_file", { path });
        picture = { data: s.data, kind: s.kind };
      } catch (e) {
        opts.status(String(e), true);
        return;
      }
    }
    mode = m;
    choices.querySelectorAll<HTMLButtonElement>("button").forEach((b) => b.classList.toggle("active", b.dataset.mode === m));
    pad.el.hidden = m !== "draw";
    preview.hidden = m === "draw" || m === "none";
    if (m === "saved" && saved) showPicture(saved.data, saved.kind);
    if (m === "file" && picture) showPicture(picture.data, picture.kind);
    if (m === "keep" && existing?.attrs.src) {
      preview.replaceChildren();
      const url = await loadThumbnail(existing.attrs.src);
      if (url) preview.append(Object.assign(document.createElement("img"), { src: url, alt: "Signature" }));
    }
  };

  const name = textInput(a.name ?? saved?.name ?? "", "Your name");
  const role = textInput(a.role ?? saved?.role ?? "", "Optional, e.g. PhD student");
  const place = textInput(a.place ?? saved?.place ?? "", "Optional, such as the city");
  const date = textInput(a.date ?? today(opts.lang), "Optional");
  const align = select(
    [
      ["left", "Left"],
      ["center", "Centre"],
      ["right", "Right"],
    ],
    a.align ?? "left",
  );
  const width = numberInput(Number(a.width ?? 5), 2, 12, 0.5);
  const line = check("A line under the signature", a.line !== false);
  const remember = check("Keep this signature on this computer for next time", true);
  d.body.append(
    section("Signature"),
    choices,
    preview,
    pad.el,
    field("Name", name),
    field("Role or title", role),
    field("Place", place),
    field("Date", date),
    field("Position", align),
    field("Width", withUnit(width, "cm")),
    line.label,
    remember.label,
  );

  const insert = async () => {
    let data: { data: string; kind: string } | null = null;
    if (mode === "saved" && saved) data = { data: saved.data, kind: saved.kind };
    if (mode === "file") data = picture;
    if (mode === "draw") {
      const png = pad.png();
      if (!png) {
        opts.status("Draw your signature in the box, or choose another way.", true);
        return;
      }
      data = { data: png, kind: "png" };
    }
    let src = mode === "keep" ? String(a.src ?? "") : "";
    try {
      if (data) {
        const fig = await invoke<{ src: string }>("import_figure_bytes", { name: `signature.${data.kind}`, data: data.data });
        src = fig.src;
      }
      if (remember.input.checked && (data || saved)) {
        await invoke("set_signature", {
          signature: { data: data?.data ?? saved!.data, kind: data?.kind ?? saved!.kind, name: name.value.trim(), role: role.value.trim(), place: place.value.trim() },
        });
      }
    } catch (e) {
      opts.status(String(e), true);
      return;
    }
    const w = Number(width.value);
    const attrs = {
      src,
      name: name.value.trim(),
      role: role.value.trim(),
      place: place.value.trim(),
      date: date.value.trim(),
      align: align.value,
      width: Number.isFinite(w) ? Math.min(12, Math.max(2, w)) : 5,
      line: line.input.checked,
    };
    d.close();
    if (existing && opts.pos !== undefined) {
      editor.view.dispatch(editor.state.tr.setNodeMarkup(opts.pos, undefined, attrs));
    } else {
      editor.chain().focus().insertSignature(attrs).run();
    }
    opts.status(src ? "Signature inserted. It is a picture, not a digital signature." : "Signature line inserted, to sign by hand.");
  };
  const forget = button(
    "Forget saved signature",
    async () => {
      await invoke("set_signature", { signature: null }).catch(() => {});
      forget.hidden = true;
      choices.querySelector<HTMLButtonElement>('[data-mode="saved"]')!.hidden = true;
      if (mode === "saved") void setMode("draw");
      opts.status("Your saved signature was removed from this computer.");
    },
    false,
    "Remove the signature kept on this computer (signatures already in documents stay)",
  );
  forget.hidden = !saved;
  d.buttons.append(forget, button("Cancel", d.close), button(existing ? "Save" : "Insert", () => void insert(), true));
  void setMode(mode);
}

/** Selects the signature under a double-click and opens its dialog. */
export function signatureAt(editor: Editor, target: HTMLElement): number | null {
  const card = target.closest(".signature-card");
  if (!card) return null;
  const pos = editor.view.posAtDOM(card, 0);
  const at = [pos, pos - 1].find((p) => editor.state.doc.nodeAt(p)?.type.name === "signature");
  if (at === undefined) return null;
  editor.view.dispatch(editor.state.tr.setSelection(NodeSelection.create(editor.state.doc, at)));
  return at;
}
