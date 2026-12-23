// Pane sizes and editor zoom: the bar between the editor and the preview
// (and the edge of the navigation pane) can be dragged, and the editor page
// zooms with Ctrl+wheel, Ctrl+plus/minus or the slider in the status bar.
// Both are remembered for the user, not saved in documents.

import { mod } from "./platform";
const store = {
  get(key: string) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  },
  set(key: string, value: string | null) {
    try {
      if (value == null) localStorage.removeItem(key);
      else localStorage.setItem(key, value);
    } catch {
      /* not kept */
    }
  },
};

/** Lets a bar resize the pane next to it. `size(x)` turns the pointer's x into the pane's width. */
function splitter(bar: HTMLElement, pane: HTMLElement, opts: { key: string; size: (x: number) => number; min: number; max: () => number }) {
  const apply = (px: number | null) => {
    if (px == null) {
      pane.style.removeProperty("flex");
      pane.style.removeProperty("width");
      return;
    }
    const w = Math.round(Math.min(opts.max(), Math.max(opts.min, px)));
    pane.style.flex = `0 0 ${w}px`;
    pane.style.width = `${w}px`;
  };
  const saved = () => {
    const v = Number(store.get(opts.key));
    return Number.isFinite(v) && v > 0 ? v : null;
  };
  // Stored as a share of the window, so it fits other screens too.
  const restore = () => {
    const share = saved();
    apply(share == null ? null : share * window.innerWidth);
  };
  restore();
  window.addEventListener("resize", restore);
  bar.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    bar.setPointerCapture(e.pointerId);
    bar.classList.add("dragging");
    document.body.classList.add("resizing");
    const move = (ev: PointerEvent) => apply(opts.size(ev.clientX));
    const up = () => {
      bar.removeEventListener("pointermove", move);
      bar.classList.remove("dragging");
      document.body.classList.remove("resizing");
      store.set(opts.key, String(pane.getBoundingClientRect().width / window.innerWidth));
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up, { once: true });
  });
  // Double-click: back to the standard size.
  bar.addEventListener("dblclick", () => {
    store.set(opts.key, null);
    apply(null);
  });
}

export function setupSplitters() {
  const panes = document.querySelector<HTMLElement>("#panes")!;
  const preview = document.querySelector<HTMLElement>("#preview")!;
  const nav = document.querySelector<HTMLElement>("#nav")!;
  const previewBar = document.querySelector<HTMLElement>('.splitter[data-split="preview"]')!;
  const navBar = document.querySelector<HTMLElement>('.splitter[data-split="nav"]')!;
  splitter(previewBar, preview, {
    key: "scrift-preview-width",
    size: (x) => panes.getBoundingClientRect().right - x,
    min: 240,
    // The editor keeps at least 320 px.
    max: () => panes.getBoundingClientRect().width - 320 - (nav.hidden ? 0 : nav.getBoundingClientRect().width),
  });
  splitter(navBar, nav, {
    key: "scrift-nav-width",
    size: (x) => x - nav.getBoundingClientRect().left,
    min: 160,
    max: () => 480,
  });
}

/** The least width of the text and of the preview (also in style.css). */
const TEXT_MIN = 340;
const PREVIEW_MIN = 200;

/**
 * Keeps room for the text: when the navigation, image, comment and issue panes
 * don't all fit, the one just opened stays and the others close (the
 * navigation pane first). `close` closes each pane.
 */
export function setupSidePanes(close: { nav: () => void; library: () => void; comments: () => void; issues: () => void }) {
  const panes = document.querySelector<HTMLElement>("#panes")!;
  const editor = document.querySelector<HTMLElement>(".editor-pane")!;
  const side = (["nav", "library", "issues", "comments"] as const).map((id) => ({ id, el: document.querySelector<HTMLElement>(`#${id}`)! }));
  const shown = (el: HTMLElement) => el.getClientRects().length > 0;
  const buttons = { nav: "nav", library: "library", comments: "toggleComments", issues: "issues" };
  const makeRoom = (opened?: HTMLElement) => {
    // No text on screen (Preview only, or the window is minimised).
    if (!shown(editor) || !panes.clientWidth) return;
    const need = () =>
      TEXT_MIN + (panes.classList.contains("view-split") ? PREVIEW_MIN : 0) + side.reduce((sum, { el }) => sum + (shown(el) ? parseFloat(getComputedStyle(el).minWidth) || 0 : 0), 0);
    for (const { id, el } of side) {
      if (need() <= panes.clientWidth) return;
      if (el !== opened && shown(el)) close[id]();
    }
  };
  new MutationObserver((records) => {
    for (const { id, el } of side) {
      document.querySelectorAll(`.ribbon [data-cmd="${buttons[id]}"]`).forEach((b) => b.classList.toggle("active", !el.hidden));
    }
    const opened = records.map((r) => r.target as HTMLElement).filter((el) => !el.hidden).pop();
    if (opened) makeRoom(opened);
  }).observe(panes, { subtree: true, attributeFilter: ["hidden"] });
  new ResizeObserver(() => makeRoom()).observe(panes);
  // A narrow page has narrower margins, so the lines stay readable.
  new ResizeObserver(() => editor.classList.toggle("narrow", editor.clientWidth < 460)).observe(editor);
}

const ZOOMS = [50, 60, 70, 75, 80, 90, 100, 110, 125, 150, 175, 200];

/** Zoom of the editor page (not the preview). */
export function setupZoom(onChange?: () => void) {
  const page = document.querySelector<HTMLElement>("#editor")!;
  const pane = document.querySelector<HTMLElement>(".editor-pane")!;
  const slider = document.querySelector<HTMLInputElement>("#zoom-slider")!;
  const label = document.querySelector<HTMLButtonElement>("#zoom-label")!;
  let zoom = Number(store.get("scrift-zoom")) || 85;

  const set = (z: number, keepCenter = true) => {
    z = Math.round(Math.min(200, Math.max(50, z)));
    // Keep the same text in the middle of the pane.
    const mid = (pane.scrollTop + pane.clientHeight / 2) / Math.max(1, pane.scrollHeight);
    zoom = z;
    page.style.setProperty("zoom", String(z / 100));
    slider.value = String(z);
    label.textContent = `${z}%`;
    store.set("scrift-zoom", String(z));
    if (keepCenter) pane.scrollTop = mid * pane.scrollHeight - pane.clientHeight / 2;
    onChange?.();
  };
  const step = (dir: 1 | -1) => {
    const next = dir > 0 ? ZOOMS.find((v) => v > zoom) : [...ZOOMS].reverse().find((v) => v < zoom);
    set(next ?? zoom);
  };
  set(zoom, false);

  slider.addEventListener("input", () => set(Number(slider.value)));
  label.addEventListener("click", () => set(100));
  document.querySelector("#zoom-out")!.addEventListener("click", () => step(-1));
  document.querySelector("#zoom-in")!.addEventListener("click", () => step(1));
  pane.addEventListener(
    "wheel",
    (e) => {
      if (!mod(e)) return;
      e.preventDefault();
      step(e.deltaY < 0 ? 1 : -1);
    },
    { passive: false },
  );
  window.addEventListener("keydown", (e) => {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    if (e.key === "+" || e.key === "=" || e.code === "NumpadAdd") {
      e.preventDefault();
      step(1);
    } else if (e.key === "-" || e.code === "NumpadSubtract") {
      e.preventDefault();
      step(-1);
    }
  });
}
