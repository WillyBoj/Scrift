// Insert → Drawing: flowcharts such as a STROBE or CONSORT participant
// flow, drawn here and typeset by Typst as a vector figure in the
// document's font (core/src/drawing.rs). The drawing is kept as JSON on
// its figure, so it has a caption, a number and cross-references like any
// other figure, and can be opened and changed again at any time.
//
// Lengths are points. Arrows stick to the boxes they join: their paths
// are worked out here (route) whenever something moves, and saved, so the
// PDF draws exactly what the editor shows.

import { sure } from "./ui";

export type Kind = "box" | "ellipse" | "diamond" | "text";
export type Side = "top" | "bottom" | "left" | "right";
type Pt = [number, number];

/** A piece of a box's text with its own formatting (Shape.rich). */
export interface Run {
  text: string;
  b?: boolean;
  i?: boolean;
  /** pt */
  size?: number;
  color?: string;
  /** highlight colour */
  hl?: string;
}

export interface Shape {
  id: string;
  kind: Kind;
  x: number;
  y: number;
  w: number;
  h: number;
  text: string;
  /** The text formatted in parts; `text` then holds the same words, plain. */
  rich?: Run[];
  size?: number;
  bold?: boolean;
  italic?: boolean;
  align?: "left" | "center" | "right";
  fill?: string;
  stroke?: string;
  color?: string;
  line?: number;
  radius?: number;
  dash?: boolean;
}

export interface Link {
  id: string;
  /** A shape, or another arrow (the arrow starts at its middle). */
  from?: string;
  to?: string;
  /** Free ends, when not attached. */
  a?: Pt;
  b?: Pt;
  fromSide?: Side;
  toSide?: Side;
  head?: "none" | "end" | "start" | "both";
  stroke?: string;
  line?: number;
  dash?: boolean;
  text?: string;
  size?: number;
  pts?: Pt[];
}

export interface Drawing {
  w: number;
  h: number;
  shapes: Shape[];
  links: Link[];
}

const SVG = "http://www.w3.org/2000/svg";
const newId = (p: string) => p + Math.random().toString(36).slice(2, 8);
const num = (v: unknown, d: number) => (typeof v === "number" && isFinite(v) ? v : d);

/** A drawing from its stored JSON; anything odd is dropped or defaulted. */
export function parseDrawing(json: string): Drawing | null {
  try {
    const v = JSON.parse(json);
    if (!v || !Array.isArray(v.shapes)) return null;
    const shapes: Shape[] = v.shapes
      .filter((s: Shape) => s && typeof s === "object")
      .map((s: Shape) => ({ ...s, id: String(s.id ?? newId("s")), kind: (["box", "ellipse", "diamond", "text"].includes(s.kind) ? s.kind : "box") as Kind, x: num(s.x, 0), y: num(s.y, 0), w: num(s.w, 120), h: num(s.h, 40), text: String(s.text ?? "") }));
    const links: Link[] = (Array.isArray(v.links) ? v.links : []).filter((l: Link) => l && typeof l === "object").map((l: Link) => ({ ...l, id: String(l.id ?? newId("l")) }));
    return { w: num(v.w, 440), h: num(v.h, 300), shapes, links };
  } catch {
    return null;
  }
}

// ---------------------------------------------------------------- routing

const isVertical = (s: Side) => s === "top" || s === "bottom";
const centre = (s: Shape): Pt => [s.x + s.w / 2, s.y + s.h / 2];

function anchor(s: Shape, side: Side): Pt {
  const [cx, cy] = centre(s);
  return side === "top" ? [cx, s.y] : side === "bottom" ? [cx, s.y + s.h] : side === "left" ? [s.x, cy] : [s.x + s.w, cy];
}

function autoSides(s: Shape, t: Shape): [Side, Side] {
  if (t.y >= s.y + s.h - 1) return ["bottom", "top"];
  if (t.y + t.h <= s.y + 1) return ["top", "bottom"];
  if (t.x >= s.x + s.w) return ["right", "left"];
  return ["left", "right"];
}

/** Drops repeated points and middle points of straight runs. */
function tidy(pts: Pt[]): Pt[] {
  const out: Pt[] = [];
  for (const p of pts) {
    const last = out[out.length - 1];
    if (last && Math.abs(last[0] - p[0]) < 0.01 && Math.abs(last[1] - p[1]) < 0.01) continue;
    out.push(p);
  }
  for (let i = out.length - 2; i > 0; i--) {
    const [a, b, c] = [out[i - 1], out[i], out[i + 1]];
    if ((Math.abs(a[0] - b[0]) < 0.01 && Math.abs(b[0] - c[0]) < 0.01) || (Math.abs(a[1] - b[1]) < 0.01 && Math.abs(b[1] - c[1]) < 0.01)) out.splice(i, 1);
  }
  return out.length >= 2 ? out : [pts[0], pts[pts.length - 1]];
}

function shapeToShape(s: Shape, t: Shape, fs?: Side, ts?: Side): Pt[] {
  const auto = autoSides(s, t);
  const a = fs ?? auto[0];
  const b = ts ?? auto[1];
  const p = anchor(s, a);
  const q = anchor(t, b);
  const boxes = s.kind !== "ellipse" && s.kind !== "diamond" && t.kind !== "ellipse" && t.kind !== "diamond";
  if (isVertical(a) && isVertical(b)) {
    // Overlapping boxes get a straight arrow through the overlap.
    const lo = Math.max(s.x, t.x) + 6;
    const hi = Math.min(s.x + s.w, t.x + t.w) - 6;
    if (boxes && !fs && !ts && lo <= hi && Math.abs(p[0] - q[0]) > 0.5) {
      const x = Math.min(Math.max((p[0] + q[0]) / 2, lo), hi);
      return [[x, p[1]], [x, q[1]]];
    }
    const my = (p[1] + q[1]) / 2;
    return tidy([p, [p[0], my], [q[0], my], q]);
  }
  if (!isVertical(a) && !isVertical(b)) {
    const lo = Math.max(s.y, t.y) + 6;
    const hi = Math.min(s.y + s.h, t.y + t.h) - 6;
    if (boxes && !fs && !ts && lo <= hi && Math.abs(p[1] - q[1]) > 0.5) {
      const y = Math.min(Math.max((p[1] + q[1]) / 2, lo), hi);
      return [[p[0], y], [q[0], y]];
    }
    const mx = (p[0] + q[0]) / 2;
    return tidy([p, [mx, p[1]], [mx, q[1]], q]);
  }
  return tidy(isVertical(a) ? [p, [p[0], q[1]], q] : [p, [q[0], p[1]], q]);
}

function pointToShape(p: Pt, t: Shape, side?: Side): Pt[] {
  const box = t.kind === "box" || t.kind === "text";
  if (!side) {
    if (box && p[1] >= t.y && p[1] <= t.y + t.h && (p[0] < t.x || p[0] > t.x + t.w)) {
      return [p, [p[0] < t.x ? t.x : t.x + t.w, p[1]]];
    }
    if (box && p[0] >= t.x && p[0] <= t.x + t.w && (p[1] < t.y || p[1] > t.y + t.h)) {
      return [p, [p[0], p[1] < t.y ? t.y : t.y + t.h]];
    }
    const [cx, cy] = centre(t);
    if (p[1] < t.y || p[1] > t.y + t.h) return tidy([p, [cx, p[1]], [cx, p[1] < t.y ? t.y : t.y + t.h]]);
    return tidy([p, [p[0], cy], [p[0] < cx ? t.x : t.x + t.w, cy]]);
  }
  const q = anchor(t, side);
  return tidy(isVertical(side) ? [p, [q[0], p[1]], q] : [p, [p[0], q[1]], q]);
}

/** The point halfway along a path. */
export function midpoint(pts: Pt[]): Pt {
  const lens = pts.slice(1).map((p, i) => Math.hypot(p[0] - pts[i][0], p[1] - pts[i][1]));
  let rest = lens.reduce((a, b) => a + b, 0) / 2;
  for (let i = 0; i < lens.length; i++) {
    if (rest <= lens[i] && lens[i] > 0) {
      const t = rest / lens[i];
      return [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * t, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * t];
    }
    rest -= lens[i];
  }
  return pts[Math.floor(pts.length / 2)];
}

/** Works out the path of every arrow from what it joins. */
export function route(d: Drawing) {
  const shapes = new Map(d.shapes.map((s) => [s.id, s]));
  const links = new Map(d.links.map((l) => [l.id, l]));
  const done = new Set<string>();
  const busy = new Set<string>();
  const end = (ref: string | undefined, free: Pt | undefined): Shape | Pt | null => {
    if (ref && shapes.has(ref)) return shapes.get(ref)!;
    if (ref && links.has(ref)) {
      const parent = links.get(ref)!;
      const pts = solve(parent);
      if (pts) return midpoint(pts);
    }
    return free ?? null;
  };
  const solve = (l: Link): Pt[] | null => {
    if (done.has(l.id)) return l.pts ?? null;
    if (busy.has(l.id)) return l.pts ?? null; // arrows joined in a ring
    busy.add(l.id);
    const s = end(l.from, l.a);
    const t = end(l.to, l.b);
    let pts: Pt[] | null = null;
    const isShape = (v: Shape | Pt | null): v is Shape => !!v && !Array.isArray(v);
    if (isShape(s) && isShape(t)) pts = s === t ? null : shapeToShape(s, t, l.fromSide, l.toSide);
    else if (s && isShape(t)) pts = pointToShape(s as Pt, t, l.toSide);
    else if (isShape(s) && t) pts = pointToShape(t as Pt, s, l.fromSide).reverse();
    else if (s && t) pts = [s as Pt, t as Pt];
    if (pts) l.pts = pts.map(([x, y]) => [Math.round(x * 100) / 100, Math.round(y * 100) / 100] as Pt);
    busy.delete(l.id);
    done.add(l.id);
    return l.pts ?? null;
  };
  for (const l of d.links) solve(l);
}

// ---------------------------------------------------------------- drawing it

function el<K extends keyof SVGElementTagNameMap>(tag: K, attrs: Record<string, string | number>, parent?: Element): SVGElementTagNameMap[K] {
  const e = document.createElementNS(SVG, tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, String(v));
  parent?.append(e);
  return e;
}

/** The triangle of an arrow head at `tip`, coming from `from`; as in the PDF. */
function head(tip: Pt, from: Pt, line: number): { tri: Pt[]; inner: Pt } | null {
  const len = Math.min(5 + line * 2.5, 14);
  const half = len * 0.42;
  const dx = tip[0] - from[0];
  const dy = tip[1] - from[1];
  const d = Math.hypot(dx, dy);
  if (d < 0.01) return null;
  const [ux, uy] = [dx / d, dy / d];
  const base: Pt = [tip[0] - ux * len, tip[1] - uy * len];
  return {
    tri: [tip, [base[0] - uy * half, base[1] + ux * half], [base[0] + uy * half, base[1] - ux * half]],
    inner: [tip[0] - ux * len * 0.7, tip[1] - uy * len * 0.7],
  };
}

/**
 * Text is laid out 4× larger and scaled down: browsers space letters badly
 * when text a few pixels high is laid out and then enlarged.
 */
const TEXT_SCALE = 4;

/** Spans for formatted text, sizes multiplied by `k`. */
export function runSpans(runs: Run[], k: number): HTMLElement[] {
  return runs.map((r) => {
    const span = document.createElement("span");
    span.textContent = r.text;
    if (r.b) span.style.fontWeight = "700";
    if (r.i) span.style.fontStyle = "italic";
    if (r.size) {
      span.style.fontSize = `${r.size * k}px`;
      span.dataset.size = String(r.size);
    }
    if (r.color) span.style.color = r.color;
    if (r.hl) span.style.backgroundColor = r.hl;
    return span;
  });
}

function textBlock(parent: Element, x: number, y: number, w: number, h: number, text: string | Run[], style: Partial<CSSStyleDeclaration>, cls = "dz-text") {
  const k = TEXT_SCALE;
  const holder = el("g", { transform: `translate(${x} ${y}) scale(${1 / k})` }, parent);
  const fo = el("foreignObject", { x: 0, y: 0, width: Math.max(w, 1) * k, height: Math.max(h, 1) * k }, holder);
  if (style.fontSize) style = { ...style, fontSize: `${parseFloat(style.fontSize) * k}px` };
  const div = document.createElement("div");
  div.className = cls;
  Object.assign(div.style, style);
  if (Array.isArray(text)) {
    // One block holding the pieces, so they flow as lines of text.
    const lines = document.createElement("div");
    lines.append(...runSpans(text, k));
    div.append(lines);
  }
  else if (cls === "dz-label") div.append(Object.assign(document.createElement("span"), { textContent: text }));
  else div.textContent = text;
  fo.append(div);
  return holder;
}

/** Draws a drawing into `g` (an SVG group). `hit` adds wide invisible lines so arrows are easy to click. */
export function drawInto(g: SVGGElement, d: Drawing, hit = false) {
  for (const l of d.links) {
    if (!l.pts || l.pts.length < 2) continue;
    const grp = el("g", { "data-id": l.id, class: "dz-link" }, g);
    const line = l.line ?? 0.8;
    const paint = l.stroke || "#000000";
    const pts = l.pts.map((p) => [...p] as Pt);
    const tris: Pt[][] = [];
    const n = pts.length;
    if (l.head === undefined || l.head === "end" || l.head === "both") {
      const h = head(pts[n - 1], pts[n - 2], line);
      if (h) (tris.push(h.tri), (pts[n - 1] = h.inner));
    }
    if (l.head === "start" || l.head === "both") {
      const h = head(pts[0], pts[1], line);
      if (h) (tris.push(h.tri), (pts[0] = h.inner));
    }
    const list = pts.map((p) => p.join(",")).join(" ");
    if (hit) el("polyline", { points: l.pts.map((p) => p.join(",")).join(" "), fill: "none", stroke: "transparent", "stroke-width": 9, class: "dz-hit" }, grp);
    el("polyline", { points: list, fill: "none", stroke: paint, "stroke-width": line, "stroke-dasharray": l.dash ? `${line * 3},${line * 2.2}` : "none", "stroke-linejoin": "miter" }, grp);
    for (const t of tris) el("polygon", { points: t.map((p) => p.join(",")).join(" "), fill: paint }, grp);
    if (l.text?.trim()) {
      const [mx, my] = midpoint(l.pts);
      const size = l.size ?? 9;
      textBlock(grp, mx - 100, my - size, 200, size * 2, l.text.trim(), { fontSize: `${size}px` }, "dz-label");
    }
  }
  for (const s of d.shapes) {
    const grp = el("g", { "data-id": s.id, class: "dz-shape" }, g);
    const line = s.kind === "text" ? 0 : (s.line ?? 0.8);
    const stroke = line > 0 ? s.stroke || "#000000" : "none";
    const fill = s.fill || "transparent";
    const common = { fill, stroke, "stroke-width": line, "stroke-dasharray": s.dash ? `${line * 3},${line * 2.2}` : "none" };
    if (s.kind === "ellipse") el("ellipse", { cx: s.x + s.w / 2, cy: s.y + s.h / 2, rx: s.w / 2, ry: s.h / 2, ...common }, grp);
    else if (s.kind === "diamond") el("polygon", { points: `${s.x + s.w / 2},${s.y} ${s.x + s.w},${s.y + s.h / 2} ${s.x + s.w / 2},${s.y + s.h} ${s.x},${s.y + s.h / 2}`, ...common }, grp);
    else el("rect", { x: s.x, y: s.y, width: s.w, height: s.h, rx: s.radius ?? 0, ...common, ...(s.kind === "text" ? { stroke: "none" } : {}) }, grp);
    const size = s.size ?? 10;
    const inset = Math.min(Math.max(size * 0.5, 2), 10);
    const [tx, tw] = s.kind === "diamond" ? [s.x + s.w * 0.2, s.w * 0.6] : [s.x + inset, s.w - 2 * inset];
    const [ty, th] = s.kind === "diamond" ? [s.y, s.h] : [s.y + inset, s.h - 2 * inset];
    textBlock(grp, tx, ty, tw, th, s.rich?.length ? s.rich : s.text, {
      fontSize: `${size}px`,
      fontWeight: s.bold ? "700" : "400",
      fontStyle: s.italic ? "italic" : "normal",
      textAlign: s.align ?? "center",
      color: s.color || "#000000",
    });
  }
}

/** A finished picture of a drawing, for the figure card in the text. */
export function drawingPicture(d: Drawing): SVGSVGElement {
  const svg = el("svg", { viewBox: `0 0 ${d.w} ${d.h}`, class: "dz-picture" });
  svg.style.aspectRatio = `${d.w} / ${d.h}`;
  svg.style.width = `min(100%, ${Math.round(d.w * 1.333)}px)`;
  drawInto(el("g", {}, svg), d);
  return svg;
}

// ---------------------------------------------------------------- templates

const B = (id: string, x: number, y: number, w: number, h: number, text: string, more: Partial<Shape> = {}): Shape => ({ id, kind: "box", x, y, w, h, text, ...more });
const side = (id: string, x: number, y: number, w: number, h: number, text: string): Shape => B(id, x, y, w, h, text, { align: "left", size: 9 });
const L = (id: string, from: string, to: string, more: Partial<Link> = {}): Link => ({ id, from, to, head: "end", ...more });

export const TEMPLATES: [string, string, () => Drawing][] = [
  ["Blank", "An empty canvas", () => ({ w: 440, h: 260, shapes: [], links: [] })],
  [
    "STROBE cohort",
    "Participant flow for an observational study: who was assessed, excluded, lost and analysed",
    () => ({
      w: 450,
      h: 330,
      shapes: [
        B("a", 10, 10, 220, 44, "Individuals assessed for eligibility\n(n = …)"),
        side("x1", 260, 62, 180, 62, "Excluded (n = …)\n• Reason 1 (n = …)\n• Reason 2 (n = …)"),
        B("b", 10, 140, 220, 44, "Included in the study population\n(n = …)"),
        side("x2", 260, 192, 180, 62, "Lost to follow-up (n = …)\n• Emigrated (n = …)\n• Died (n = …)"),
        B("c", 10, 270, 220, 44, "Included in the analysis\n(n = …)"),
      ],
      links: [L("l1", "a", "b"), L("l2", "b", "c"), L("l3", "l1", "x1"), L("l4", "l2", "x2")],
    }),
  ],
  [
    "CONSORT trial",
    "Participant flow for a randomised trial with two arms",
    () => ({
      w: 480,
      h: 450,
      shapes: [
        B("a", 140, 10, 200, 40, "Assessed for eligibility (n = …)"),
        side("x", 300, 62, 175, 60, "Excluded (n = …)\n• Not meeting criteria (n = …)\n• Declined (n = …)"),
        B("r", 140, 140, 200, 32, "Randomised (n = …)", { bold: true }),
        side("i1", 10, 210, 215, 60, "Allocated to intervention (n = …)\n• Received it (n = …)\n• Did not receive it (n = …)"),
        side("c1", 255, 210, 215, 60, "Allocated to control (n = …)\n• Received it (n = …)\n• Did not receive it (n = …)"),
        side("i2", 10, 300, 215, 50, "Lost to follow-up (n = …)\nDiscontinued (n = …)"),
        side("c2", 255, 300, 215, 50, "Lost to follow-up (n = …)\nDiscontinued (n = …)"),
        side("i3", 10, 380, 215, 50, "Analysed (n = …)\nExcluded from analysis (n = …)"),
        side("c3", 255, 380, 215, 50, "Analysed (n = …)\nExcluded from analysis (n = …)"),
      ],
      links: [
        L("l1", "a", "r"),
        L("l2", "l1", "x"),
        L("l3", "r", "i1"),
        L("l4", "r", "c1"),
        L("l5", "i1", "i2"),
        L("l6", "c1", "c2"),
        L("l7", "i2", "i3"),
        L("l8", "c2", "c3"),
      ],
    }),
  ],
  [
    "Flowchart",
    "Start, steps, a decision and an end",
    () => ({
      w: 400,
      h: 330,
      shapes: [
        { id: "s", kind: "ellipse", x: 90, y: 10, w: 140, h: 40, text: "Start" },
        B("p", 90, 80, 140, 44, "Do something", { radius: 4 }),
        { id: "q", kind: "diamond", x: 90, y: 155, w: 140, h: 76, text: "Is it done?" },
        { id: "e", kind: "ellipse", x: 90, y: 270, w: 140, h: 40, text: "End" },
        B("f", 270, 172, 110, 42, "Fix it", { radius: 4 }),
      ],
      links: [
        L("l1", "s", "p"),
        L("l2", "p", "q"),
        L("l3", "q", "e", { text: "Yes" }),
        L("l4", "q", "f", { text: "No" }),
        L("l5", "f", "p", { fromSide: "top", toSide: "right" }),
      ],
    }),
  ],
];

// ---------------------------------------------------------------- the editor

type Tool = "select" | "box" | "rounded" | "ellipse" | "diamond" | "text" | "arrow" | "line";

const ICONS: Record<Tool, string> = {
  select: '<path d="M5 3l14 8-6 1.5L10 19z"/>',
  box: '<rect x="3" y="6" width="18" height="12"/>',
  rounded: '<rect x="3" y="6" width="18" height="12" rx="4"/>',
  ellipse: '<ellipse cx="12" cy="12" rx="9" ry="6"/>',
  diamond: '<path d="M12 3l9 9-9 9-9-9z"/>',
  text: '<path d="M5 6h14M12 6v13"/>',
  arrow: '<path d="M4 20L19 5M19 5h-7M19 5v7"/>',
  line: '<path d="M4 20L20 4"/>',
};
const TOOL_NAMES: [Tool, string, string][] = [
  ["select", "Select and move (V)", "V"],
  ["box", "Box (B)", "B"],
  ["rounded", "Rounded box (R)", "R"],
  ["ellipse", "Ellipse (E)", "E"],
  ["diamond", "Decision diamond (D)", "D"],
  ["text", "Text (T)", "T"],
  ["arrow", "Arrow: drag from one shape to another (A)", "A"],
  ["line", "Line (L)", "L"],
];

const LINE_WIDTHS = ["0", "0.5", "0.8", "1", "1.5", "2", "3"];

/**
 * Opens the drawing editor. `onSave` gets the finished drawing as JSON;
 * nothing is called if the person cancels.
 */
export function openDrawingEditor(initial: string | null, onSave: (json: string) => void) {
  let d: Drawing = (initial && parseDrawing(initial)) || TEMPLATES[0][2]();
  route(d);
  let startJson = "";
  let sel = new Set<string>();
  let tool: Tool = "select";
  let zoom = 1.4;
  let snap = true;
  const undo: string[] = [];
  const redo: string[] = [];
  let clipboard: { shapes: Shape[]; links: Link[] } | null = null;

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop tdz-backdrop";
  const box = document.createElement("div");
  box.className = "modal drawing-editor";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Drawing");
  box.tabIndex = -1;
  backdrop.append(box);

  const head = document.createElement("div");
  head.className = "modal-head";
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close without saving" });
  head.append(Object.assign(document.createElement("strong"), { textContent: "Drawing" }), x);

  const main = document.createElement("div");
  main.className = "dz-main";
  const gallery = document.createElement("div");
  gallery.className = "dz-gallery";
  const middle = document.createElement("div");
  middle.className = "dz-middle";
  const props = document.createElement("div");
  props.className = "dz-props tdz-settings";
  main.append(gallery, middle, props);

  // ---- Toolbar ----
  const bar = document.createElement("div");
  bar.className = "dz-bar";
  const toolBtns = new Map<Tool, HTMLButtonElement>();
  for (const [t, title] of TOOL_NAMES) {
    const b = document.createElement("button");
    b.className = "small dz-tool";
    b.title = title;
    b.innerHTML = `<svg viewBox="0 0 24 24" class="dz-icon">${ICONS[t]}</svg>`;
    b.onclick = () => setTool(t);
    toolBtns.set(t, b);
    bar.append(b);
  }
  const sep = () => bar.append(Object.assign(document.createElement("span"), { className: "dz-sep" }));
  const btn = (label: string, title: string, fn: () => void) => {
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: label, title });
    b.onclick = () => (fn(), box.focus());
    bar.append(b);
    return b;
  };
  sep();
  const undoBtn = btn("Undo", "Undo (Ctrl+Z)", () => doUndo());
  const redoBtn = btn("Redo", "Redo (Ctrl+Y)", () => doRedo());
  sep();
  btn("Delete", "Delete what is selected (Del)", () => removeSelected());
  btn("Duplicate", "Duplicate what is selected (Ctrl+D)", () => duplicate());
  sep();
  btn("−", "Zoom out", () => setZoom(zoom / 1.2));
  const zoomLabel = Object.assign(document.createElement("span"), { className: "dz-zoom" });
  bar.append(zoomLabel);
  btn("+", "Zoom in", () => setZoom(zoom * 1.2));
  btn("Fit", "Zoom to show the whole drawing", () => fitZoom());

  const stage = document.createElement("div");
  stage.className = "dz-stage";
  const paper = document.createElement("div");
  paper.className = "dz-paper";
  stage.append(paper);
  const svg = el("svg", { class: "dz-canvas" });
  paper.append(svg);
  const defs = el("defs", {}, svg);
  const pattern = el("pattern", { id: "dz-grid", width: 10, height: 10, patternUnits: "userSpaceOnUse" }, defs);
  el("circle", { cx: 0.5, cy: 0.5, r: 0.45, fill: "#d6d1ca" }, pattern);
  const bg = el("rect", { x: 0, y: 0, fill: "#fff" }, svg);
  const grid = el("rect", { x: 0, y: 0, fill: "url(#dz-grid)", class: "dz-gridrect" }, svg);
  const layer = el("g", {}, svg);
  const overlay = el("g", { class: "dz-overlay" }, svg);
  const hint = Object.assign(document.createElement("div"), { className: "dz-hint" });
  middle.append(bar, stage, hint);

  const foot = document.createElement("div");
  foot.className = "modal-foot dz-foot";
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel" });
  const save = Object.assign(document.createElement("button"), { className: "primary", textContent: initial ? "Save drawing" : "Insert drawing" });
  foot.append(cancel, save);
  box.append(head, main, foot);
  document.body.append(backdrop);

  // ---- Templates ----
  const galleryTitle = Object.assign(document.createElement("div"), { className: "tdz-section", textContent: "Start from" });
  gallery.append(galleryTitle);
  for (const [name, about, make] of TEMPLATES) {
    const tile = document.createElement("button");
    tile.className = "dz-tile";
    tile.title = about;
    const t = make();
    route(t);
    const pic = drawingPicture(t);
    pic.style.width = "100%";
    tile.append(pic, Object.assign(document.createElement("span"), { textContent: name }));
    tile.onclick = async () => {
      if ((d.shapes.length || d.links.length) && !(await sure(`Replace the drawing with “${name}”? (Undo brings it back.)`, "Replace"))) return;
      record();
      d = make();
      sel.clear();
      changed();
      fitZoom();
    };
    gallery.append(tile);
  }
  gallery.append(Object.assign(document.createElement("p"), { className: "dz-note", textContent: "Change the text in the boxes to your own numbers. Arrows stay attached when you move boxes." }));

  // ---- Helpers ----
  const shapeById = (id: string) => d.shapes.find((s) => s.id === id);
  const linkById = (id: string) => d.links.find((l) => l.id === id);
  const g = (v: number) => (snap ? Math.round(v / 5) * 5 : Math.round(v * 2) / 2);
  const toUnits = (e: MouseEvent): Pt => {
    const r = svg.getBoundingClientRect();
    return [(e.clientX - r.left) / zoom, (e.clientY - r.top) / zoom];
  };
  const shapeAt = (p: Pt, except?: string) =>
    [...d.shapes].reverse().find((s) => s.id !== except && p[0] >= s.x - 3 && p[0] <= s.x + s.w + 3 && p[1] >= s.y - 3 && p[1] <= s.y + s.h + 3);
  const linkAt = (p: Pt, except?: string) =>
    d.links.find((l) => {
      if (l.id === except || !l.pts) return false;
      return l.pts.slice(1).some((q, i) => distToSeg(p, l.pts![i], q) < 5);
    });

  function record() {
    undo.push(JSON.stringify(d));
    if (undo.length > 200) undo.shift();
    redo.length = 0;
  }
  function doUndo() {
    const prev = undo.pop();
    if (!prev) return;
    redo.push(JSON.stringify(d));
    d = JSON.parse(prev);
    sel = new Set([...sel].filter((id) => shapeById(id) || linkById(id)));
    changed();
  }
  function doRedo() {
    const next = redo.pop();
    if (!next) return;
    undo.push(JSON.stringify(d));
    d = JSON.parse(next);
    sel = new Set([...sel].filter((id) => shapeById(id) || linkById(id)));
    changed();
  }

  /** After any change: reroute, grow the page if needed, redraw, refresh the panel. */
  function changed(panel = true) {
    route(d);
    let maxX = 0;
    let maxY = 0;
    for (const s of d.shapes) (maxX = Math.max(maxX, s.x + s.w), (maxY = Math.max(maxY, s.y + s.h)));
    for (const l of d.links) for (const p of l.pts ?? []) (maxX = Math.max(maxX, p[0]), (maxY = Math.max(maxY, p[1])));
    d.w = Math.max(d.w, Math.ceil(maxX + 10));
    d.h = Math.max(d.h, Math.ceil(maxY + 10));
    render();
    if (panel) showProps();
    undoBtn.disabled = !undo.length;
    redoBtn.disabled = !redo.length;
  }

  function setZoom(z: number) {
    zoom = Math.min(Math.max(z, 0.3), 4);
    render();
  }
  function fitZoom() {
    const w = stage.clientWidth - 40;
    const h = stage.clientHeight - 40;
    setZoom(Math.min(w / d.w, h / d.h, 2));
  }
  function setTool(t: Tool) {
    tool = t;
    for (const [k, b] of toolBtns) b.classList.toggle("on", k === t);
    svg.style.cursor = t === "select" ? "default" : "crosshair";
    hint.textContent =
      t === "select"
        ? "Click to select, drag to move. Double-click a shape to write in it. Shift+click selects more. Drag on empty space to select an area."
        : t === "arrow" || t === "line"
          ? "Drag from a shape (or an arrow, for a side branch) to another shape. The ends stay attached when shapes move."
          : "Click on the page for a shape of the usual size, or drag to draw it.";
  }

  function render() {
    zoomLabel.textContent = `${Math.round(zoom * 100)}%`;
    svg.setAttribute("viewBox", `0 0 ${d.w} ${d.h}`);
    svg.style.width = `${d.w * zoom}px`;
    svg.style.height = `${d.h * zoom}px`;
    for (const r of [bg, grid]) (r.setAttribute("width", String(d.w)), r.setAttribute("height", String(d.h)));
    grid.style.display = snap ? "" : "none";
    layer.replaceChildren();
    drawInto(layer, d, true);
    drawOverlay();
  }

  function drawOverlay() {
    overlay.replaceChildren();
    const k = 1 / zoom;
    for (const id of sel) {
      const s = shapeById(id);
      if (s) {
        el("rect", { x: s.x - 2 * k, y: s.y - 2 * k, width: s.w + 4 * k, height: s.h + 4 * k, fill: "none", stroke: "#2f6fde", "stroke-width": 1.2 * k, "stroke-dasharray": `${4 * k},${3 * k}`, "pointer-events": "none" }, overlay);
        if (sel.size === 1) {
          const hs = 7 * k;
          const pos: [string, number, number][] = [
            ["nw", s.x, s.y], ["n", s.x + s.w / 2, s.y], ["ne", s.x + s.w, s.y], ["e", s.x + s.w, s.y + s.h / 2],
            ["se", s.x + s.w, s.y + s.h], ["s", s.x + s.w / 2, s.y + s.h], ["sw", s.x, s.y + s.h], ["w", s.x, s.y + s.h / 2],
          ];
          for (const [name, hx, hy] of pos) {
            const r = el("rect", { x: hx - hs / 2, y: hy - hs / 2, width: hs, height: hs, fill: "#fff", stroke: "#2f6fde", "stroke-width": 1.2 * k, "data-handle": name }, overlay);
            r.style.cursor = `${name}-resize`;
          }
        }
      }
      const l = linkById(id);
      if (l?.pts) {
        el("polyline", { points: l.pts.map((p) => p.join(",")).join(" "), fill: "none", stroke: "#2f6fde", "stroke-width": 3 * k, opacity: 0.35, "pointer-events": "none" }, overlay);
        if (sel.size === 1) {
          for (const [end, p] of [["a", l.pts[0]], ["b", l.pts[l.pts.length - 1]]] as const) {
            const c = el("circle", { cx: p[0], cy: p[1], r: 4.5 * k, fill: "#fff", stroke: "#2f6fde", "stroke-width": 1.2 * k, "data-end": end }, overlay);
            c.style.cursor = "move";
          }
        }
      }
    }
  }

  // ---- Mouse ----
  type Drag =
    | { kind: "move"; start: Pt; orig: Map<string, Pt>; freeOrig: Map<string, [Pt | undefined, Pt | undefined]>; moved: boolean; snapshot: string }
    | { kind: "resize"; handle: string; id: string; orig: Shape; snapshot: string; moved: boolean }
    | { kind: "band"; start: Pt; now: Pt; base: Set<string> }
    | { kind: "create"; start: Pt; now: Pt }
    | { kind: "connect"; start: Pt; from?: string; now: Pt }
    | { kind: "end"; id: string; end: "a" | "b"; snapshot: string; moved: boolean };
  let drag: Drag | null = null;
  let editing: HTMLElement | null = null;

  svg.addEventListener("mousedown", (e) => {
    if (e.button !== 0) return;
    finishEditing();
    e.preventDefault();
    box.focus();
    const p = toUnits(e);
    const target = e.target as Element;
    if (tool === "select") {
      const handle = target.getAttribute("data-handle");
      const end = target.getAttribute("data-end") as "a" | "b" | null;
      if (handle && sel.size === 1) {
        const s = shapeById([...sel][0]);
        if (s) drag = { kind: "resize", handle, id: s.id, orig: { ...s }, snapshot: JSON.stringify(d), moved: false };
        return;
      }
      if (end && sel.size === 1) {
        drag = { kind: "end", id: [...sel][0], end, snapshot: JSON.stringify(d), moved: false };
        return;
      }
      const hitId = target.closest("[data-id]")?.getAttribute("data-id") ?? shapeAt(p)?.id ?? null;
      if (hitId) {
        if (e.shiftKey) {
          if (sel.has(hitId)) sel.delete(hitId);
          else sel.add(hitId);
        } else if (!sel.has(hitId)) sel = new Set([hitId]);
        const orig = new Map<string, Pt>();
        const freeOrig = new Map<string, [Pt | undefined, Pt | undefined]>();
        for (const id of sel) {
          const s = shapeById(id);
          if (s) orig.set(id, [s.x, s.y]);
          const l = linkById(id);
          if (l) freeOrig.set(id, [l.a ? [...l.a] : undefined, l.b ? [...l.b] : undefined]);
        }
        drag = { kind: "move", start: p, orig, freeOrig, moved: false, snapshot: JSON.stringify(d) };
      } else {
        if (!e.shiftKey) sel.clear();
        drag = { kind: "band", start: p, now: p, base: new Set(sel) };
      }
      drawOverlay();
      showProps();
      return;
    }
    if (tool === "arrow" || tool === "line") {
      const s = shapeAt(p);
      const l = s ? undefined : linkAt(p);
      drag = { kind: "connect", start: [g(p[0]), g(p[1])], from: s?.id ?? l?.id, now: p };
      return;
    }
    drag = { kind: "create", start: [g(p[0]), g(p[1])], now: p };
  });

  window.addEventListener("mousemove", onMove);
  window.addEventListener("mouseup", onUp);

  function onMove(e: MouseEvent) {
    if (!drag) return;
    const p = toUnits(e);
    if (drag.kind === "move") {
      const dx = p[0] - drag.start[0];
      const dy = p[1] - drag.start[1];
      if (!drag.moved && Math.hypot(dx, dy) * zoom < 3) return;
      drag.moved = true;
      for (const [id, [ox, oy]] of drag.orig) {
        const s = shapeById(id)!;
        s.x = Math.max(0, g(ox + dx));
        s.y = Math.max(0, g(oy + dy));
      }
      for (const [id, [a, b]] of drag.freeOrig) {
        const l = linkById(id)!;
        if (a) l.a = [Math.max(0, g(a[0] + dx)), Math.max(0, g(a[1] + dy))];
        if (b) l.b = [Math.max(0, g(b[0] + dx)), Math.max(0, g(b[1] + dy))];
      }
      changed(false);
    } else if (drag.kind === "resize") {
      drag.moved = true;
      const s = shapeById(drag.id)!;
      const o = drag.orig;
      const hd = drag.handle;
      let [x1, y1, x2, y2] = [o.x, o.y, o.x + o.w, o.y + o.h];
      if (hd.includes("w")) x1 = Math.min(g(p[0]), x2 - 10);
      if (hd.includes("e")) x2 = Math.max(g(p[0]), x1 + 10);
      if (hd.includes("n")) y1 = Math.min(g(p[1]), y2 - 10);
      if (hd.includes("s")) y2 = Math.max(g(p[1]), y1 + 10);
      Object.assign(s, { x: Math.max(0, x1), y: Math.max(0, y1), w: x2 - Math.max(0, x1), h: y2 - Math.max(0, y1) });
      changed(false);
    } else if (drag.kind === "end") {
      drag.moved = true;
      const l = linkById(drag.id)!;
      const pt: Pt = [g(p[0]), g(p[1])];
      if (drag.end === "a") (delete l.from, delete l.fromSide, (l.a = pt));
      else (delete l.to, delete l.toSide, (l.b = pt));
      changed(false);
      const over = shapeAt(p);
      if (over) el("rect", { x: over.x, y: over.y, width: over.w, height: over.h, fill: "rgba(47,111,222,0.12)", stroke: "#2f6fde", "pointer-events": "none" }, overlay);
    } else {
      drag.now = p;
      drawOverlay();
      if (drag.kind === "band") {
        const [x1, y1] = [Math.min(drag.start[0], p[0]), Math.min(drag.start[1], p[1])];
        const [x2, y2] = [Math.max(drag.start[0], p[0]), Math.max(drag.start[1], p[1])];
        sel = new Set(drag.base);
        for (const s of d.shapes) if (s.x >= x1 && s.y >= y1 && s.x + s.w <= x2 && s.y + s.h <= y2) sel.add(s.id);
        for (const l of d.links) if (l.pts?.every(([px, py]) => px >= x1 && px <= x2 && py >= y1 && py <= y2)) sel.add(l.id);
        drawOverlay();
        el("rect", { x: x1, y: y1, width: x2 - x1, height: y2 - y1, fill: "rgba(47,111,222,0.08)", stroke: "#2f6fde", "stroke-width": 1 / zoom, "pointer-events": "none" }, overlay);
      } else if (drag.kind === "create") {
        const [x1, y1] = [Math.min(drag.start[0], g(p[0])), Math.min(drag.start[1], g(p[1]))];
        el("rect", { x: x1, y: y1, width: Math.abs(g(p[0]) - drag.start[0]), height: Math.abs(g(p[1]) - drag.start[1]), fill: "none", stroke: "#2f6fde", "stroke-dasharray": "4,3", "stroke-width": 1 / zoom }, overlay);
      } else if (drag.kind === "connect") {
        const over = shapeAt(p, drag.from);
        if (over) el("rect", { x: over.x, y: over.y, width: over.w, height: over.h, fill: "rgba(47,111,222,0.12)", stroke: "#2f6fde", "pointer-events": "none" }, overlay);
        el("line", { x1: drag.start[0], y1: drag.start[1], x2: p[0], y2: p[1], stroke: "#2f6fde", "stroke-width": 1.5 / zoom, "stroke-dasharray": "4,3" }, overlay);
      }
    }
  }

  function onUp(e: MouseEvent) {
    if (!drag) return;
    const dr = drag;
    drag = null;
    const p = toUnits(e);
    if ((dr.kind === "move" || dr.kind === "resize" || dr.kind === "end") && dr.moved) {
      if (dr.kind === "end") {
        const l = linkById(dr.id);
        const over = shapeAt(p);
        if (l && over) {
          if (dr.end === "a" && over.id !== l.to) (delete l.a, (l.from = over.id));
          if (dr.end === "b" && over.id !== l.from) (delete l.b, (l.to = over.id));
        }
      }
      undo.push(dr.snapshot);
      redo.length = 0;
      changed();
      return;
    }
    if (dr.kind === "create") {
      const kind: Kind = tool === "rounded" ? "box" : (tool as Kind);
      const size = { box: [160, 44], ellipse: [140, 44], diamond: [130, 70], text: [140, 24] }[kind];
      const [x2, y2] = [g(p[0]), g(p[1])];
      let w = Math.abs(x2 - dr.start[0]);
      let h = Math.abs(y2 - dr.start[1]);
      let [x, y] = [Math.min(dr.start[0], x2), Math.min(dr.start[1], y2)];
      if (w < 10 || h < 10) [w, h, x, y] = [size[0], size[1], g(dr.start[0] - size[0] / 2), g(dr.start[1] - size[1] / 2)];
      record();
      const s: Shape = { id: newId("s"), kind, x: Math.max(0, x), y: Math.max(0, y), w, h, text: "" };
      if (tool === "rounded") s.radius = 6;
      d.shapes.push(s);
      sel = new Set([s.id]);
      setTool("select");
      changed();
      startEditing(s.id);
      return;
    }
    if (dr.kind === "connect") {
      const over = shapeAt(p, dr.from);
      const far = Math.hypot(p[0] - dr.start[0], p[1] - dr.start[1]) > 8;
      if (!over && !far) return drawOverlay();
      record();
      const l: Link = { id: newId("l"), head: tool === "line" ? "none" : "end" };
      if (dr.from) l.from = dr.from;
      else l.a = dr.start;
      if (over) l.to = over.id;
      else l.b = [g(p[0]), g(p[1])];
      d.links.push(l);
      sel = new Set([l.id]);
      setTool("select");
      changed();
      return;
    }
    drawOverlay();
    showProps();
  }

  svg.addEventListener("dblclick", (e) => {
    const p = toUnits(e);
    const id = (e.target as Element).closest("[data-id]")?.getAttribute("data-id") ?? shapeAt(p)?.id;
    if (id) startEditing(id);
  });

  // ---- Writing in a shape or on an arrow ----
  function startEditing(id: string) {
    finishEditing();
    const s = shapeById(id);
    const l = linkById(id);
    if (!s && !l?.pts) return;
    if (s) return startRichEditing(s);
    sel = new Set([id]);
    drawOverlay();
    const ta = document.createElement("textarea");
    ta.className = "dz-edit";
    let rect: [number, number, number, number];
    let size: number;
    // An arrow's label (shapes use startRichEditing).
    {
      const [mx, my] = midpoint(l!.pts!);
      rect = [mx - 70, my - 14, 140, 28];
      size = l!.size ?? 9;
      ta.value = l!.text ?? "";
      ta.style.textAlign = "center";
      ta.placeholder = "Label";
    }
    Object.assign(ta.style, {
      left: `${rect[0] * zoom}px`,
      top: `${rect[1] * zoom}px`,
      width: `${Math.max(rect[2], 60) * zoom}px`,
      height: `${Math.max(rect[3], 22) * zoom}px`,
      fontSize: `${size * zoom}px`,
    });
    // Hide the text being changed, and keep the typing centred in the box.
    const shown = layer.querySelector(`[data-id="${CSS.escape(id)}"] foreignObject`)?.parentElement as SVGElement | null | undefined;
    if (shown) shown.style.opacity = "0";
    const centreText = () => {
      const lines = Math.max(1, ta.value.split("\n").length);
      const free = Math.max(rect[3], 22) * zoom - lines * size * zoom * 1.25 - 4;
      ta.style.paddingTop = `${Math.max(2, free / 2)}px`;
    };
    ta.addEventListener("input", centreText);
    const before = JSON.stringify(d);
    const commit = () => {
      if (editing !== ta) return;
      editing = null;
      ta.remove();
      const text = ta.value.replace(/\s+$/, "");
      if (l && text !== (l.text ?? "")) (undo.push(before), (redo.length = 0), (l.text = text));
      changed();
      box.focus();
    };
    ta.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape" || (e.key === "Enter" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        commit();
      }
    });
    ta.addEventListener("blur", commit);
    paper.append(ta);
    centreText();
    editing = ta;
    ta.focus();
    ta.select();
  }
  function finishEditing() {
    editing?.blur();
  }

  /**
   * Writing in a shape: the text can be formatted in parts (Ctrl+B, Ctrl+I
   * or the bar above the box: size, colour, highlight).
   */
  function startRichEditing(s: Shape) {
    sel = new Set([s.id]);
    drawOverlay();
    const base = s.size ?? 10;
    const ed = document.createElement("div");
    ed.className = "dz-edit dz-rich";
    ed.contentEditable = "true";
    ed.spellcheck = true;
    if (s.rich?.length) ed.append(...runSpans(s.rich, zoom));
    else ed.textContent = s.text;
    const rect = [s.x, s.y, Math.max(s.w, 60), Math.max(s.h, 22)];
    Object.assign(ed.style, {
      left: `${rect[0] * zoom}px`,
      top: `${rect[1] * zoom}px`,
      width: `${rect[2] * zoom}px`,
      minHeight: `${rect[3] * zoom}px`,
      fontSize: `${base * zoom}px`,
      textAlign: s.align ?? "center",
      fontWeight: s.bold ? "700" : "400",
      fontStyle: s.italic ? "italic" : "normal",
      color: s.color || "#000000",
    });

    // The bar above the box.
    const bar = document.createElement("div");
    bar.className = "dz-format";
    // Above the box, or below it when the box is at the top of the page.
    const above = rect[1] * zoom - 38;
    Object.assign(bar.style, { left: `${rect[0] * zoom}px`, top: `${above >= 0 ? above : (rect[1] + rect[3]) * zoom + 6}px` });
    let saved: Range | null = null;
    const remember = () => {
      const r = window.getSelection()?.rangeCount ? window.getSelection()!.getRangeAt(0) : null;
      if (r && ed.contains(r.commonAncestorContainer)) saved = r.cloneRange();
    };
    const restore = () => {
      ed.focus();
      if (saved) {
        const sel = window.getSelection()!;
        sel.removeAllRanges();
        sel.addRange(saved);
      }
    };
    const exec = (cmd: string, value?: string) => {
      restore();
      document.execCommand("styleWithCSS", false, "true");
      document.execCommand(cmd, false, value);
      remember();
      centre();
    };
    const button = (label: string, title: string, fn: () => void, cls = "") => {
      const b = Object.assign(document.createElement("button"), { className: `small ${cls}`, innerHTML: label, title });
      b.addEventListener("mousedown", (e) => e.preventDefault());
      b.onclick = fn;
      bar.append(b);
    };
    button("<b>B</b>", "Bold (Ctrl+B)", () => exec("bold"));
    button("<i>I</i>", "Italic (Ctrl+I)", () => exec("italic"));
    const sizeSel = document.createElement("select");
    sizeSel.title = "Size of the selected text";
    sizeSel.append(new Option("Size", ""));
    for (const pt of [7, 8, 9, 10, 11, 12, 14, 16, 18, 20, 24]) sizeSel.append(new Option(`${pt} pt`, String(pt)));
    sizeSel.addEventListener("change", () => {
      const pt = Number(sizeSel.value);
      sizeSel.value = "";
      if (!pt) return;
      restore();
      // Mark the selection, then turn the marks into sized spans.
      document.execCommand("styleWithCSS", false, "false");
      document.execCommand("fontSize", false, "7");
      ed.querySelectorAll('font[size="7"]').forEach((f) => {
        const span = document.createElement("span");
        span.dataset.size = String(pt);
        span.style.fontSize = `${pt * zoom}px`;
        span.append(...Array.from(f.childNodes));
        span.querySelectorAll<HTMLElement>("[data-size]").forEach((inner) => {
          delete inner.dataset.size;
          inner.style.fontSize = "";
        });
        f.replaceWith(span);
      });
      remember();
      centre();
    });
    bar.append(sizeSel);
    const colour = Object.assign(document.createElement("input"), { type: "color", value: "#901a1e", title: "Colour of the selected text" });
    colour.addEventListener("input", () => exec("foreColor", colour.value));
    bar.append(colour);
    for (const [c, name] of [
      ["#fff59d", "yellow"],
      ["#c8e6c9", "green"],
      ["#bbdefb", "blue"],
      ["#f8bbd0", "pink"],
    ]) {
      const b = document.createElement("button");
      b.className = "small dz-hl";
      b.style.background = c;
      b.title = `Highlight the selected text ${name}`;
      b.addEventListener("mousedown", (e) => e.preventDefault());
      b.onclick = () => exec("hiliteColor", c);
      bar.append(b);
    }
    button("✕", "Take the formatting off the selected text", () => {
      exec("removeFormat");
      exec("hiliteColor", "transparent");
    });

    const shown = layer.querySelector(`[data-id="${CSS.escape(s.id)}"] foreignObject`)?.parentElement as SVGElement | null | undefined;
    if (shown) shown.style.opacity = "0";
    const centre = () => {
      ed.style.paddingTop = "2px";
      const free = rect[3] * zoom - ed.scrollHeight;
      ed.style.paddingTop = `${Math.max(2, free / 2)}px`;
    };
    const before = JSON.stringify(d);
    const commit = () => {
      if (editing !== ed) return;
      editing = null;
      ed.remove();
      bar.remove();
      const runs = domToRuns(ed, s, zoom);
      const text = runs.map((r) => r.text).join("").replace(/\s+$/, "");
      const plain = runs.every((r) => Object.keys(r).length === 1);
      const next = plain || !text ? undefined : trimRuns(runs);
      if (text !== s.text || JSON.stringify(next) !== JSON.stringify(s.rich)) {
        undo.push(before);
        redo.length = 0;
        s.text = text;
        if (next) s.rich = next;
        else delete s.rich;
      }
      changed();
      box.focus();
    };
    ed.addEventListener("keydown", (e) => {
      e.stopPropagation();
      if (e.key === "Escape" || (e.key === "Enter" && (e.ctrlKey || e.metaKey))) {
        e.preventDefault();
        commit();
      }
    });
    ed.addEventListener("input", centre);
    for (const ev of ["keyup", "mouseup"]) ed.addEventListener(ev, remember);
    ed.addEventListener("blur", (e) => {
      // Using the bar (a size or colour) is not leaving the box.
      if (e.relatedTarget instanceof Node && bar.contains(e.relatedTarget)) return;
      setTimeout(() => {
        if (document.activeElement && bar.contains(document.activeElement)) return;
        commit();
      }, 0);
    });
    for (const c of [sizeSel, colour]) c.addEventListener("blur", () => setTimeout(() => !ed.contains(document.activeElement) && !bar.contains(document.activeElement) && commit(), 0));
    paper.append(ed, bar);
    centre();
    editing = ed;
    ed.focus();
    const range = document.createRange();
    range.selectNodeContents(ed);
    window.getSelection()?.removeAllRanges();
    window.getSelection()?.addRange(range);
    remember();
  }

  // ---- Editing commands ----
  function removeSelected() {
    if (!sel.size) return;
    record();
    const gone = new Set(sel);
    d.shapes = d.shapes.filter((s) => !gone.has(s.id));
    // Arrows to or from what is gone go too (and branches from them).
    let more = true;
    while (more) {
      more = false;
      for (const l of d.links) {
        if (gone.has(l.id)) continue;
        if ((l.from && gone.has(l.from)) || (l.to && gone.has(l.to))) (gone.add(l.id), (more = true));
      }
    }
    d.links = d.links.filter((l) => !gone.has(l.id));
    sel.clear();
    changed();
  }

  function copySelected() {
    const shapes = d.shapes.filter((s) => sel.has(s.id));
    const ids = new Set(shapes.map((s) => s.id));
    // Arrows come along when what they join comes along.
    const links = d.links.filter((l) => sel.has(l.id) || ((!l.from || ids.has(l.from)) && (!l.to || ids.has(l.to)) && (l.from || l.to)));
    clipboard = JSON.parse(JSON.stringify({ shapes, links }));
  }
  function paste(offset = 15) {
    if (!clipboard) return;
    record();
    const map = new Map<string, string>();
    for (const s of clipboard.shapes) map.set(s.id, newId("s"));
    for (const l of clipboard.links) map.set(l.id, newId("l"));
    const shapes = clipboard.shapes.map((s) => ({ ...s, id: map.get(s.id)!, x: s.x + offset, y: s.y + offset }));
    const links = clipboard.links.map((l) => {
      const c: Link = { ...l, id: map.get(l.id)! };
      for (const key of ["from", "to"] as const) {
        const ref = l[key];
        if (ref && map.has(ref)) c[key] = map.get(ref);
        else if (ref && !shapeById(ref) && !linkById(ref)) delete c[key];
      }
      if (c.a) c.a = [c.a[0] + offset, c.a[1] + offset];
      if (c.b) c.b = [c.b[0] + offset, c.b[1] + offset];
      return c;
    });
    d.shapes.push(...shapes);
    d.links.push(...links);
    sel = new Set([...shapes.map((s) => s.id), ...links.map((l) => l.id)]);
    changed();
  }
  function duplicate() {
    copySelected();
    paste();
  }

  function selectedShapes() {
    return d.shapes.filter((s) => sel.has(s.id));
  }
  function align(how: string) {
    const ss = selectedShapes();
    if (ss.length < 2) return;
    record();
    const minX = Math.min(...ss.map((s) => s.x));
    const maxX = Math.max(...ss.map((s) => s.x + s.w));
    const minY = Math.min(...ss.map((s) => s.y));
    const maxY = Math.max(...ss.map((s) => s.y + s.h));
    for (const s of ss) {
      if (how === "left") s.x = minX;
      if (how === "right") s.x = maxX - s.w;
      if (how === "center") s.x = Math.round((minX + maxX) / 2 - s.w / 2);
      if (how === "top") s.y = minY;
      if (how === "bottom") s.y = maxY - s.h;
      if (how === "middle") s.y = Math.round((minY + maxY) / 2 - s.h / 2);
      if (how === "width") s.w = ss[0].w;
      if (how === "height") s.h = ss[0].h;
    }
    if (how === "vspace" || how === "hspace") {
      const v = how === "vspace";
      const sorted = [...ss].sort((a, b) => (v ? a.y - b.y : a.x - b.x));
      const total = sorted.reduce((t, s) => t + (v ? s.h : s.w), 0);
      const span = v ? maxY - minY : maxX - minX;
      const gap = (span - total) / (sorted.length - 1);
      let at = v ? minY : minX;
      for (const s of sorted) {
        if (v) s.y = Math.round(at);
        else s.x = Math.round(at);
        at += (v ? s.h : s.w) + gap;
      }
    }
    changed();
  }

  function fitToContent() {
    if (!d.shapes.length && !d.links.length) return;
    record();
    route(d);
    let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const s of d.shapes) [minX, minY, maxX, maxY] = [Math.min(minX, s.x), Math.min(minY, s.y), Math.max(maxX, s.x + s.w), Math.max(maxY, s.y + s.h)];
    for (const l of d.links) for (const [px, py] of l.pts ?? []) [minX, minY, maxX, maxY] = [Math.min(minX, px), Math.min(minY, py), Math.max(maxX, px), Math.max(maxY, py)];
    const [dx, dy] = [4 - minX, 4 - minY];
    for (const s of d.shapes) (s.x += dx), (s.y += dy);
    for (const l of d.links) {
      if (l.a) l.a = [l.a[0] + dx, l.a[1] + dy];
      if (l.b) l.b = [l.b[0] + dx, l.b[1] + dy];
    }
    d.w = Math.ceil(maxX - minX + 8);
    d.h = Math.ceil(maxY - minY + 8);
    changed();
  }

  /** The whole drawing `k` times as large: page, shapes, arrows, text and lines. */
  function scaleAll(k: number) {
    record();
    const r = (v: number) => Math.round(v * k * 100) / 100;
    const pt = (p: Pt): Pt => [r(p[0]), r(p[1])];
    [d.w, d.h] = [r(d.w), r(d.h)].map((v) => Math.min(2000, Math.max(40, v)));
    for (const s of d.shapes) {
      [s.x, s.y, s.w, s.h] = [r(s.x), r(s.y), r(s.w), r(s.h)];
      s.size = r(s.size ?? 10);
      s.line = r(s.line ?? 0.8);
      if (s.radius) s.radius = r(s.radius);
      for (const run of s.rich ?? []) if (run.size) run.size = r(run.size);
    }
    for (const l of d.links) {
      if (l.a) l.a = pt(l.a);
      if (l.b) l.b = pt(l.b);
      if (l.pts) l.pts = l.pts.map(pt);
      l.size = r(l.size ?? 9);
      l.line = r(l.line ?? 0.8);
    }
    changed();
    fitZoom();
  }

  // ---- Properties ----
  function field(parent: HTMLElement, label: string, input: HTMLElement, wide = false) {
    const lab = Object.assign(document.createElement("label"), { textContent: label });
    if (wide) {
      lab.className = "tdz-span";
      input.classList.add("tdz-span");
    }
    parent.append(lab, input);
    return input;
  }
  function section(title: string) {
    props.append(Object.assign(document.createElement("div"), { className: "tdz-section", textContent: title }));
    const grid = document.createElement("div");
    grid.className = "se-grid";
    props.append(grid);
    return grid;
  }
  function sel_(values: [string, string][], value: string, on: (v: string) => void) {
    const s = document.createElement("select");
    for (const [v, l] of values) s.append(new Option(l, v, false, v === value));
    // A line width that isn't one of the choices, after scaling the drawing.
    if (Number(value) > 0 && !values.some(([v]) => v === value)) s.append(new Option(`${value} pt`, value, false, true));
    s.onchange = () => on(s.value);
    return s;
  }
  function numIn(value: number, min: number, max: number, step: number, on: (v: number) => void) {
    const i = Object.assign(document.createElement("input"), { type: "number", value: String(Math.round(value * 10) / 10), min: String(min), max: String(max), step: String(step) });
    i.onchange = () => {
      const v = Number(i.value);
      if (isFinite(v)) on(Math.min(Math.max(v, min), max));
    };
    return i;
  }
  function check(label: string, value: boolean, on: (v: boolean) => void) {
    const lab = Object.assign(document.createElement("label"), { className: "tdz-check" });
    const c = Object.assign(document.createElement("input"), { type: "checkbox", checked: value });
    c.onchange = () => on(c.checked);
    lab.append(c, document.createTextNode(label));
    return lab;
  }
  function colour(value: string | undefined, allowNone: boolean, on: (v: string) => void) {
    const wrap = document.createElement("span");
    wrap.className = "dz-colour";
    const c = Object.assign(document.createElement("input"), { type: "color", value: value && /^#[0-9a-f]{6}$/i.test(value) ? value : "#ffffff" });
    c.oninput = () => on(c.value);
    wrap.append(c);
    if (allowNone) {
      const none = Object.assign(document.createElement("button"), { className: "small", textContent: "None", title: "No fill" });
      none.classList.toggle("on", !value);
      none.onclick = () => on("");
      wrap.append(none);
    }
    return wrap;
  }
  /** Changes every selected shape (or arrow) and records it once. */
  function setAll<T extends Shape | Link>(items: T[], fn: (t: T) => void) {
    record();
    for (const it of items) fn(it);
    changed();
  }
  const SIDES: [string, string][] = [["", "Automatic"], ["top", "Top"], ["bottom", "Bottom"], ["left", "Left"], ["right", "Right"]];

  function showProps() {
    const scroll = props.scrollTop;
    props.replaceChildren();
    const ss = selectedShapes();
    const ls = d.links.filter((l) => sel.has(l.id));
    if (!ss.length && !ls.length) {
      const g1 = section("Drawing");
      field(g1, "Width (pt)", numIn(d.w, 40, 2000, 5, (v) => (record(), (d.w = v), changed())));
      field(g1, "Height (pt)", numIn(d.h, 40, 2000, 5, (v) => (record(), (d.h = v), changed())));
      const fit = Object.assign(document.createElement("button"), { className: "small", textContent: "Fit page to content", title: "Trim the empty space around the drawing" });
      fit.onclick = fitToContent;
      field(g1, "", fit, true);
      const scale = Object.assign(document.createElement("select"), { title: "Make the whole drawing larger or smaller: shapes, text and lines" });
      scale.append(new Option("Choose…", ""));
      for (const p of [50, 75, 90, 110, 125, 150, 200]) scale.append(new Option(`${p}%`, String(p / 100)));
      scale.onchange = () => scale.value && scaleAll(Number(scale.value));
      field(g1, "Scale everything", scale);
      field(g1, "", check("Snap to grid (5 pt)", snap, (v) => ((snap = v), render())), true);
      props.append(Object.assign(document.createElement("p"), { className: "dz-note", textContent: `Text is in the document's body font. A drawing is scaled down if it is wider than the text, so text keeps the size set here (body text is ${bodySize()} pt) unless you pick another width on the figure.` }));
      return;
    }
    if (ss.length) {
      const s = ss[0];
      const g1 = section(ss.length > 1 ? `${ss.length} shapes` : s.kind === "text" ? "Text" : s.kind === "ellipse" ? "Ellipse" : s.kind === "diamond" ? "Diamond" : "Box");
      if (ss.length === 1) {
        const ta = Object.assign(document.createElement("textarea"), { className: "tdz-notes", rows: 3, value: s.text });
        ta.onchange = () =>
          setAll(ss, (x) => {
            x.text = ta.value.replace(/\s+$/, "");
            delete x.rich;
          });
        field(g1, "Text", ta, true);
        if (s.rich?.length) {
          props.append(Object.assign(document.createElement("p"), { className: "dz-note", textContent: "Parts of this text are formatted. Double-click the box to change them; typing here makes the text plain again." }));
        }
      }
      field(g1, "Kind", sel_([["box", "Box"], ["ellipse", "Ellipse"], ["diamond", "Diamond"], ["text", "Text only"]], s.kind, (v) => setAll(ss, (x) => (x.kind = v as Kind))));
      field(g1, "Text size", numIn(s.size ?? 10, 5, 40, 0.5, (v) => setAll(ss, (x) => (x.size = v))));
      field(g1, "Alignment", sel_([["center", "Centred"], ["left", "Left"], ["right", "Right"]], s.align ?? "center", (v) => setAll(ss, (x) => (x.align = v as Shape["align"]))));
      const styles = document.createElement("div");
      styles.className = "dz-row";
      styles.append(check("Bold", !!s.bold, (v) => setAll(ss, (x) => (x.bold = v))), check("Italic", !!s.italic, (v) => setAll(ss, (x) => (x.italic = v))));
      field(g1, "Style", styles);
      field(g1, "Text colour", colour(s.color || "#000000", false, (v) => setAll(ss, (x) => (x.color = v))));
      if (s.kind !== "text") {
        const g2 = section("Outline and fill");
        field(g2, "Fill", colour(s.fill, true, (v) => setAll(ss, (x) => (x.fill = v || undefined))));
        field(g2, "Border", colour(s.stroke || "#000000", false, (v) => setAll(ss, (x) => (x.stroke = v))));
        field(g2, "Border width", sel_(LINE_WIDTHS.map((w) => [w, w === "0" ? "None" : `${w} pt`]), String(s.line ?? 0.8), (v) => setAll(ss, (x) => (x.line = Number(v)))));
        field(g2, "", check("Dashed border", !!s.dash, (v) => setAll(ss, (x) => (x.dash = v))), true);
        if (s.kind === "box") field(g2, "Rounded corners", numIn(s.radius ?? 0, 0, 40, 1, (v) => setAll(ss, (x) => (x.radius = v))));
      }
      const g3 = section("Position (pt)");
      if (ss.length === 1) {
        field(g3, "Left", numIn(s.x, 0, 2000, 1, (v) => setAll(ss, (x) => (x.x = v))));
        field(g3, "Top", numIn(s.y, 0, 2000, 1, (v) => setAll(ss, (x) => (x.y = v))));
      }
      field(g3, "Width", numIn(s.w, 10, 2000, 1, (v) => setAll(ss, (x) => (x.w = v))));
      field(g3, "Height", numIn(s.h, 10, 2000, 1, (v) => setAll(ss, (x) => (x.h = v))));
      if (ss.length > 1) {
        const g4 = section("Line up");
        const row = document.createElement("div");
        row.className = "dz-aligns tdz-span";
        const ab = (label: string, title: string, how: string) => {
          const b = Object.assign(document.createElement("button"), { className: "small", textContent: label, title });
          b.onclick = () => align(how);
          row.append(b);
        };
        ab("Left", "Line up the left edges", "left");
        ab("Centre", "Line up the centres, one above the other", "center");
        ab("Right", "Line up the right edges", "right");
        ab("Top", "Line up the top edges", "top");
        ab("Middle", "Line up the middles, side by side", "middle");
        ab("Bottom", "Line up the bottom edges", "bottom");
        ab("Same width", "Give all the width of the first", "width");
        ab("Same height", "Give all the height of the first", "height");
        if (ss.length > 2) {
          ab("Space down", "Even space between them, top to bottom", "vspace");
          ab("Space across", "Even space between them, left to right", "hspace");
        }
        g4.append(row);
      }
    }
    if (ls.length) {
      const l = ls[0];
      const g5 = section(ls.length > 1 ? `${ls.length} arrows` : "Arrow");
      field(g5, "Heads", sel_([["end", "At the end →"], ["start", "At the start ←"], ["both", "Both ends ↔"], ["none", "None (a line)"]], l.head ?? "end", (v) => setAll(ls, (x) => (x.head = v as Link["head"]))));
      field(g5, "Width", sel_(LINE_WIDTHS.slice(1).map((w) => [w, `${w} pt`]), String(l.line ?? 0.8), (v) => setAll(ls, (x) => (x.line = Number(v)))));
      field(g5, "Colour", colour(l.stroke || "#000000", false, (v) => setAll(ls, (x) => (x.stroke = v))));
      field(g5, "", check("Dashed", !!l.dash, (v) => setAll(ls, (x) => (x.dash = v))), true);
      if (ls.length === 1) {
        const label = Object.assign(document.createElement("input"), { value: l.text ?? "", placeholder: "Such as Yes or No" });
        label.onchange = () => setAll(ls, (x) => (x.text = label.value));
        field(g5, "Label", label);
        if (l.from && shapeById(l.from)) field(g5, "Leaves from", sel_(SIDES, l.fromSide ?? "", (v) => setAll(ls, (x) => (v ? (x.fromSide = v as Side) : delete x.fromSide))));
        if (l.to && shapeById(l.to)) field(g5, "Arrives at", sel_(SIDES, l.toSide ?? "", (v) => setAll(ls, (x) => (v ? (x.toSide = v as Side) : delete x.toSide))));
      }
    }
    props.scrollTop = scroll;
  }

  // ---- Keys ----
  box.addEventListener("keydown", (e) => {
    const inField = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement;
    if (e.key === "Escape") {
      e.preventDefault();
      if (inField) return box.focus();
      if (drag) return ((drag = null), changed());
      if (sel.size) return ((sel = new Set()), drawOverlay(), showProps());
      return tryClose();
    }
    if (inField) return;
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (mod && k === "z" && !e.shiftKey) return (e.preventDefault(), doUndo());
    if (mod && (k === "y" || (k === "z" && e.shiftKey))) return (e.preventDefault(), doRedo());
    if (mod && k === "a") return (e.preventDefault(), (sel = new Set([...d.shapes.map((s) => s.id), ...d.links.map((l) => l.id)])), drawOverlay(), showProps());
    if (mod && k === "d") return (e.preventDefault(), duplicate());
    if (mod && k === "c") return (e.preventDefault(), copySelected());
    if (mod && k === "x") return (e.preventDefault(), copySelected(), removeSelected());
    if (mod && k === "v") return (e.preventDefault(), paste());
    if (mod && k === "s") return (e.preventDefault(), finish());
    if (e.key === "Delete" || e.key === "Backspace") return (e.preventDefault(), removeSelected());
    if (e.key === "Enter" && sel.size === 1) return (e.preventDefault(), startEditing([...sel][0]));
    if (e.key.startsWith("Arrow") && sel.size) {
      e.preventDefault();
      const step = e.shiftKey ? 10 : 1;
      const [dx, dy] = { ArrowLeft: [-step, 0], ArrowRight: [step, 0], ArrowUp: [0, -step], ArrowDown: [0, step] }[e.key] ?? [0, 0];
      record();
      for (const s of selectedShapes()) (s.x = Math.max(0, s.x + dx)), (s.y = Math.max(0, s.y + dy));
      return changed();
    }
    if (!mod && !e.altKey) {
      const t = TOOL_NAMES.find(([, , key]) => key.toLowerCase() === k);
      if (t) (e.preventDefault(), setTool(t[0]));
    }
  });

  // ---- Closing ----
  const close = () => {
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
    window.removeEventListener("resize", onResize);
    backdrop.remove();
  };
  async function tryClose() {
    finishEditing();
    if (JSON.stringify(d) !== startJson && !(await sure("Close without saving the drawing?", "Close without saving"))) return box.focus();
    close();
  }
  function finish() {
    finishEditing();
    route(d);
    if (!d.shapes.length && !d.links.length) {
      hint.textContent = "The drawing is empty. Add a shape, or pick a starting point on the left.";
      return;
    }
    close();
    onSave(JSON.stringify(d));
  }
  x.onclick = tryClose;
  cancel.onclick = tryClose;
  save.onclick = finish;
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && tryClose());
  const onResize = () => render();
  window.addEventListener("resize", onResize);

  setTool("select");
  changed();
  // What "no changes" means, now the page has its final size.
  startJson = JSON.stringify(d);
  requestAnimationFrame(() => {
    fitZoom();
    box.focus();
  });
}

/** The body text size of the open document, in points. */
function bodySize() {
  const v = Number(getComputedStyle(document.documentElement).getPropertyValue("--doc-size"));
  return v > 0 ? Math.round(v * 10) / 10 : 11;
}

/** A CSS colour as #rrggbb, or undefined for none/transparent. */
function hexColour(c: string): string | undefined {
  if (/^#[0-9a-f]{6}$/i.test(c)) return c.toLowerCase();
  const m = /rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?/.exec(c);
  if (!m || (m[4] !== undefined && Number(m[4]) === 0)) return undefined;
  return "#" + [m[1], m[2], m[3]].map((v) => Math.round(Number(v)).toString(16).padStart(2, "0")).join("");
}

/** The text of the rich editor as runs, formatting relative to the shape's own. */
function domToRuns(root: HTMLElement, s: Shape, zoom: number): Run[] {
  const runs: Run[] = [];
  type Style = Omit<Run, "text">;
  const same = (a: Style, b: Style) => a.b === b.b && a.i === b.i && a.size === b.size && a.color === b.color && a.hl === b.hl;
  const push = (text: string, st: Style) => {
    if (!text) return;
    const last = runs[runs.length - 1];
    if (last && same(last, st)) last.text += text;
    else runs.push({ text, ...st });
  };
  const ownColour = hexColour(s.color || "#000000");
  const walk = (node: Node, st: Style) => {
    node.childNodes.forEach((child) => {
      if (child.nodeType === Node.TEXT_NODE) return push(child.nodeValue ?? "", st);
      if (!(child instanceof HTMLElement)) return;
      if (child.tagName === "BR") return push("\n", st);
      const block = child.tagName === "DIV" || child.tagName === "P";
      const all = runs.map((r) => r.text).join("");
      if (block && all && !all.endsWith("\n")) push("\n", st);
      const next: Style = { ...st };
      const cs = child.style;
      const tag = child.tagName;
      if (tag === "B" || tag === "STRONG" || cs.fontWeight === "bold" || Number(cs.fontWeight) >= 600) next.b = true;
      else if (cs.fontWeight === "normal" || cs.fontWeight === "400") next.b = false;
      if (tag === "I" || tag === "EM" || cs.fontStyle === "italic") next.i = true;
      else if (cs.fontStyle === "normal") next.i = false;
      if (child.dataset.size) next.size = Number(child.dataset.size);
      else if (cs.fontSize && zoom > 0 && child.tagName === "SPAN" && /px$/.test(cs.fontSize)) next.size = Math.round((parseFloat(cs.fontSize) / zoom) * 2) / 2;
      const col = hexColour(cs.color || child.getAttribute("color") || "");
      if (col) next.color = col;
      const hl = cs.backgroundColor ? hexColour(cs.backgroundColor) : undefined;
      if (hl) next.hl = hl;
      else if (cs.backgroundColor === "transparent") delete next.hl;
      walk(child, next);
    });
  };
  walk(root, {});
  // Only what differs from the shape's own look is kept.
  return runs.map((r) => {
    const out: Run = { text: r.text };
    if (r.b !== undefined && r.b !== !!s.bold) out.b = r.b;
    if (r.i !== undefined && r.i !== !!s.italic) out.i = r.i;
    if (r.size && r.size !== (s.size ?? 10)) out.size = r.size;
    if (r.color && r.color !== ownColour) out.color = r.color;
    if (r.hl) out.hl = r.hl;
    return out;
  });
}

/** Without trailing blank lines, and neighbouring runs that look the same joined. */
function trimRuns(runs: Run[]): Run[] {
  const out: Run[] = [];
  for (const r of runs) {
    const last = out[out.length - 1];
    const { text: _a, ...ka } = r;
    if (last) {
      const { text: _b, ...kb } = last;
      if (JSON.stringify(ka) === JSON.stringify(kb)) {
        last.text += r.text;
        continue;
      }
    }
    out.push({ ...r });
  }
  while (out.length && /^\s*$/.test(out[out.length - 1].text)) out.pop();
  if (out.length) out[out.length - 1].text = out[out.length - 1].text.replace(/\s+$/, "");
  return out;
}

function distToSeg(p: Pt, a: Pt, b: Pt) {
  const [dx, dy] = [b[0] - a[0], b[1] - a[1]];
  const len = dx * dx + dy * dy;
  const t = len ? Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len)) : 0;
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dy));
}
