// Appearance (the button at the top right): light, dark or follow Windows,
// and the colour of the app — ribbon, buttons, tabs and highlights. The
// page you write on and the PDF are never changed by it. Kept per PC.
// The colours themselves are worked out in public/theme-boot.js, which
// also applies them before the window is drawn.

declare global {
  interface Window {
    scriftAppearance?: () => void;
  }
}

export const MODES = ["system", "light", "dark"] as const;
export type Mode = (typeof MODES)[number];

/** The colours on offer. The first is Scrift's own. */
export const ACCENTS: [string, string][] = [
  ["#6b5e55", "Warm grey-brown"],
  ["#3f5f8a", "Blue"],
  ["#2f6f73", "Teal"],
  ["#4a6b45", "Green"],
  ["#6a4c7d", "Purple"],
  ["#8f4a4a", "Red"],
  ["#5c5f66", "Grey"],
];
const DEFAULT = ACCENTS[0][0];

function read(key: string) {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function write(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    /* not kept */
  }
}

export function currentMode(): Mode {
  const m = read("scrift-theme") as Mode | null;
  return m && MODES.includes(m) ? m : "system";
}
export function currentAccent(): string {
  const a = read("scrift-accent");
  return a && /^#[0-9a-f]{6}$/i.test(a) ? a.toLowerCase() : DEFAULT;
}

const modeName = (m: Mode) => (m === "system" ? "System" : m === "dark" ? "Dark" : "Light");

/** Applies the saved appearance and updates the button. */
export function applyAppearance() {
  window.scriftAppearance?.();
  const label = document.getElementById("theme-label");
  if (label) label.textContent = modeName(currentMode());
  const btn = document.getElementById("btn-theme");
  if (btn) {
    const name = ACCENTS.find(([c]) => c === currentAccent())?.[1] ?? "your own colour";
    btn.title = `Appearance: ${currentMode() === "system" ? "follows Windows" : modeName(currentMode()).toLowerCase()}, ${name.toLowerCase()}. Click to change.`;
  }
}

export function setMode(m: Mode) {
  write("scrift-theme", m);
  applyAppearance();
}
export function setAccent(c: string) {
  write("scrift-accent", c.toLowerCase() === DEFAULT ? null : c.toLowerCase());
  applyAppearance();
}

/** The Appearance panel, under the button at the top right. */
export function appearanceMenu(anchor: HTMLElement) {
  document.querySelectorAll(".appearance-pop").forEach((m) => m.remove());
  const pop = document.createElement("div");
  pop.className = "appearance-pop fmt-pop";
  pop.setAttribute("role", "dialog");
  pop.setAttribute("aria-label", "Appearance");

  const title = (text: string) => pop.append(Object.assign(document.createElement("div"), { className: "ap-title", textContent: text }));

  title("Mode");
  const modes = document.createElement("div");
  modes.className = "ap-modes";
  const modeBtns = MODES.map((m) => {
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: modeName(m), title: m === "system" ? "Follow the Windows setting" : `Always ${m}` });
    b.onclick = () => (setMode(m), refresh());
    modes.append(b);
    return [m, b] as const;
  });
  pop.append(modes);

  title("Colour");
  const swatches = document.createElement("div");
  swatches.className = "ap-swatches";
  const swatchBtns = ACCENTS.map(([c, name]) => {
    const b = document.createElement("button");
    b.className = "ap-swatch";
    b.title = name;
    b.setAttribute("aria-label", name);
    b.style.setProperty("--sw", c);
    b.onclick = () => (setAccent(c), refresh());
    swatches.append(b);
    return [c, b] as const;
  });
  // Any other colour, with the system colour picker.
  const own = document.createElement("label");
  own.className = "ap-swatch ap-own";
  own.title = "Choose your own colour";
  const picker = Object.assign(document.createElement("input"), { type: "color", value: currentAccent() });
  picker.oninput = () => (setAccent(picker.value), refresh());
  own.append(picker);
  swatches.append(own);
  pop.append(swatches);

  const name = Object.assign(document.createElement("div"), { className: "ap-name" });
  pop.append(name);
  pop.append(Object.assign(document.createElement("p"), { className: "ap-note", textContent: "Only the app changes colour. Your document and the PDF stay as they are." }));

  function refresh() {
    const m = currentMode();
    const a = currentAccent();
    for (const [k, b] of modeBtns) b.classList.toggle("on", k === m);
    let known = false;
    for (const [c, b] of swatchBtns) {
      b.classList.toggle("on", c === a);
      known ||= c === a;
    }
    own.classList.toggle("on", !known);
    own.style.setProperty("--sw", known ? "transparent" : a);
    name.textContent = ACCENTS.find(([c]) => c === a)?.[1] ?? `Your own colour (${a})`;
  }
  refresh();

  document.body.append(pop);
  const r = anchor.getBoundingClientRect();
  const w = pop.getBoundingClientRect().width;
  pop.style.left = `${Math.max(8, Math.min(r.right - w, window.innerWidth - w - 8))}px`;
  pop.style.top = `${r.bottom + 6}px`;

  const away = (e: Event) => !pop.contains(e.target as Node) && e.target !== anchor && !anchor.contains(e.target as Node) && close();
  const key = (e: KeyboardEvent) => e.key === "Escape" && close();
  function close() {
    pop.remove();
    document.removeEventListener("mousedown", away, true);
    document.removeEventListener("keydown", key, true);
  }
  setTimeout(() => {
    document.addEventListener("mousedown", away, true);
    document.addEventListener("keydown", key, true);
  });
  return close;
}
