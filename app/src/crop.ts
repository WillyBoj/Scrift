// Image library → Crop: drag the edges (or the corners) of the frame to cut
// a picture down; drag inside the frame to move it. The crop is kept as a
// setting on the picture, not by changing the file, so it can be changed or
// taken away later and survives Update from R or Stata.

export type Crop = [number, number, number, number]; // left, top, right, bottom (fractions)

const MAX = 0.45;
const MIN_KEEP = 0.1;

export function openCropDialog(name: string, pictureUrl: string, start: Crop | null, onApply: (crop: Crop | null) => void) {
  let [l, t, r, b] = start ?? [0, 0, 0, 0];

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal crop-dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", `Crop ${name}`);
  backdrop.append(box);

  const head = document.createElement("div");
  head.className = "modal-head";
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close without cropping" });
  head.append(Object.assign(document.createElement("strong"), { textContent: `Crop ${name}` }), x);

  const stage = document.createElement("div");
  stage.className = "crop-stage";
  const pic = document.createElement("div");
  pic.className = "crop-pic";
  const img = Object.assign(document.createElement("img"), { src: pictureUrl, alt: "", draggable: false });
  const shades = ["top", "bottom", "left", "right"].map((s) => {
    const d = document.createElement("div");
    d.className = `crop-shade crop-shade-${s}`;
    return d;
  });
  const frame = document.createElement("div");
  frame.className = "crop-frame";
  frame.dataset.drag = "move";
  for (const h of ["n", "s", "e", "w", "nw", "ne", "sw", "se"]) {
    const d = document.createElement("div");
    d.className = `crop-handle crop-${h}`;
    d.dataset.drag = h;
    frame.append(d);
  }
  pic.append(img, ...shades, frame);
  // As large as the dialog allows, whatever the picture's own size.
  img.addEventListener("load", () => {
    const w = img.naturalWidth || 1;
    const h = img.naturalHeight || 1;
    const scale = Math.min(Math.min(680, window.innerWidth * 0.86) / w, (window.innerHeight * 0.52) / h);
    img.style.width = `${Math.round(w * scale)}px`;
    img.style.height = `${Math.round(h * scale)}px`;
  });
  stage.append(pic);

  // The four sides as numbers, for exact crops.
  const fields = document.createElement("div");
  fields.className = "crop-fields";
  const inputs = (["Left", "Top", "Right", "Bottom"] as const).map((label, i) => {
    const input = Object.assign(document.createElement("input"), { type: "number", min: "0", max: String(MAX * 100), step: "1" });
    input.addEventListener("input", () => {
      const v = Math.min(Math.max(Number(input.value) / 100, 0), MAX);
      if (!Number.isFinite(v)) return;
      const c: Crop = [l, t, r, b];
      c[i] = v;
      [l, t, r, b] = fit(c);
      draw(false);
    });
    const lab = Object.assign(document.createElement("label"), { className: "crop-field" });
    lab.append(document.createTextNode(label), input, document.createTextNode("%"));
    fields.append(lab);
    return input;
  });

  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const note = Object.assign(document.createElement("p"), {
    className: "modal-note",
    textContent: "The picture file is not changed: the crop can be changed or taken away at any time, and it stays when a new version comes from R or Stata.",
  });
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  const reset = Object.assign(document.createElement("button"), { textContent: "No crop" });
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: "Crop" });
  buttons.append(reset, cancel, ok);
  foot.append(note, buttons);
  box.append(head, stage, fields, foot);
  document.body.append(backdrop);

  function fit(c: Crop): Crop {
    const out = c.map((v) => Math.min(Math.max(v, 0), MAX)) as Crop;
    // Keep at least MIN_KEEP of the picture each way.
    for (const [a, z] of [
      [0, 2],
      [1, 3],
    ]) {
      const over = out[a] + out[z] - (1 - MIN_KEEP);
      if (over > 0) out[z] -= over;
    }
    return out;
  }

  function draw(updateFields = true) {
    const pct = (v: number) => `${(v * 100).toFixed(2)}%`;
    Object.assign(frame.style, { left: pct(l), top: pct(t), right: pct(r), bottom: pct(b) });
    Object.assign(shades[0].style, { left: "0", right: "0", top: "0", height: pct(t) });
    Object.assign(shades[1].style, { left: "0", right: "0", bottom: "0", height: pct(b) });
    Object.assign(shades[2].style, { left: "0", top: pct(t), bottom: pct(b), width: pct(l) });
    Object.assign(shades[3].style, { right: "0", top: pct(t), bottom: pct(b), width: pct(r) });
    if (updateFields) [l, t, r, b].forEach((v, i) => (inputs[i].value = String(Math.round(v * 1000) / 10)));
  }

  // Dragging: a side moves that side, a corner two, the frame all four.
  let drag: { kind: string; x: number; y: number; start: Crop } | null = null;
  pic.addEventListener("pointerdown", (e) => {
    const kind = (e.target as HTMLElement).dataset.drag;
    if (!kind) return;
    e.preventDefault();
    pic.setPointerCapture(e.pointerId);
    drag = { kind, x: e.clientX, y: e.clientY, start: [l, t, r, b] };
  });
  pic.addEventListener("pointermove", (e) => {
    if (!drag) return;
    const rect = img.getBoundingClientRect();
    const dx = (e.clientX - drag.x) / rect.width;
    const dy = (e.clientY - drag.y) / rect.height;
    let [nl, nt, nr, nb] = drag.start;
    if (drag.kind === "move") {
      const w = 1 - nl - nr;
      const h = 1 - nt - nb;
      nl = Math.min(Math.max(nl + dx, 0), 1 - w);
      nt = Math.min(Math.max(nt + dy, 0), 1 - h);
      nr = 1 - w - nl;
      nb = 1 - h - nt;
      // Moving may push a side past the 45 % limit: then it stops.
      if ([nl, nt, nr, nb].some((v) => v > MAX)) return;
    } else {
      if (drag.kind.includes("w")) nl += dx;
      if (drag.kind.includes("e")) nr -= dx;
      if (drag.kind.includes("n")) nt += dy;
      if (drag.kind.includes("s")) nb -= dy;
    }
    [l, t, r, b] = fit([nl, nt, nr, nb]);
    draw();
  });
  const stop = () => (drag = null);
  pic.addEventListener("pointerup", stop);
  pic.addEventListener("pointercancel", stop);

  const close = () => {
    backdrop.remove();
    document.removeEventListener("keydown", onKey, true);
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === "Enter" && !(e.target instanceof HTMLInputElement)) {
      e.preventDefault();
      apply();
    }
  };
  const apply = () => {
    close();
    const none = [l, t, r, b].every((v) => v < 0.0005);
    onApply(none ? null : ([l, t, r, b].map((v) => Math.round(v * 10000) / 10000) as Crop));
  };
  document.addEventListener("keydown", onKey, true);
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  x.onclick = close;
  cancel.onclick = close;
  ok.onclick = apply;
  reset.onclick = () => {
    [l, t, r, b] = [0, 0, 0, 0];
    draw();
  };
  draw();
  ok.focus();
}
