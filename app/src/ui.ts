// Small building blocks for the dialogs added in iteration 5 (links, text
// boxes, signatures, figure panels, Save as, document info): a modal with
// a head, a body and a row of buttons, and labelled fields.

import { ask } from "@tauri-apps/plugin-dialog";

export type Dialog = {
  box: HTMLElement;
  body: HTMLElement;
  note: HTMLElement;
  buttons: HTMLElement;
  close: () => void;
};

/** A modal dialog. `onClose` runs however it is closed. */
export function dialog(title: string, opts: { className?: string; note?: string; onClose?: () => void } = {}): Dialog {
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = `modal layout-dialog ${opts.className ?? ""}`.trim();
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", title);
  const head = document.createElement("div");
  head.className = "modal-head";
  const strong = Object.assign(document.createElement("strong"), { textContent: title });
  const x = Object.assign(document.createElement("button"), { className: "small icon-x", textContent: "×", title: "Close (Esc)" });
  head.append(strong, x);
  const body = document.createElement("div");
  body.className = "lf-list";
  const foot = document.createElement("div");
  foot.className = "modal-foot";
  const note = Object.assign(document.createElement("p"), { className: "modal-note", textContent: opts.note ?? "" });
  const buttons = document.createElement("div");
  buttons.className = "row-tight";
  foot.append(note, buttons);
  box.append(head, body, foot);
  backdrop.append(box);
  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    backdrop.remove();
    opts.onClose?.();
  };
  x.onclick = close;
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  });
  document.body.append(backdrop);
  // Esc works from the start, also where there is nothing to write in.
  box.tabIndex = -1;
  box.focus();
  return { box, body, note, buttons, close };
}

let asking = false;
/**
 * Asks before something is lost; true for yes. Use this and not `confirm()`:
 * Tauri makes that one answer later, so `if (!confirm(…))` never stops.
 */
export async function sure(question: string, yes: string, title = "Scrift"): Promise<boolean> {
  // Esc pressed twice asks once.
  if (asking) return false;
  asking = true;
  try {
    return await ask(question, { title, kind: "warning", okLabel: yes, cancelLabel: "Cancel" });
  } finally {
    asking = false;
  }
}

/** Asks for a name or another short text; null if cancelled or left empty. (`prompt()` does nothing on a Mac.) */
export function askText(title: string, value = "", label = "Name", ok = "Save"): Promise<string | null> {
  return new Promise((resolve) => {
    const before = document.activeElement as HTMLElement | null;
    let answer: string | null = null;
    const input = textInput(value);
    const d = dialog(title, {
      onClose: () => {
        window.removeEventListener("keydown", onKey, true);
        before?.focus();
        resolve(answer);
      },
    });
    const finish = () => {
      answer = input.value.trim() || null;
      d.close();
    };
    // Before the keys of the window this one lies on top of.
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" && !(e.key === "Enter" && e.target === input)) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Enter") finish();
      else d.close();
    };
    window.addEventListener("keydown", onKey, true);
    d.body.append(field(label, input));
    d.buttons.append(button("Cancel", d.close), button(ok, finish, true));
    input.focus();
    input.select();
  });
}

/** A button for a dialog's button row. */
export function button(text: string, onClick: () => void, primary = false, title = "") {
  const b = Object.assign(document.createElement("button"), { textContent: text, className: primary ? "primary" : "", title });
  b.type = "button";
  b.onclick = onClick;
  return b;
}

/** A label with a control beside it, laid out like the Layout dialogs. */
export function field(label: string, control: HTMLElement, title = "") {
  const l = document.createElement("label");
  l.className = "lf";
  if (title) l.title = title;
  l.append(Object.assign(document.createElement("span"), { textContent: label }), control);
  return l;
}

/** A tick box with its label. */
export function check(label: string, checked: boolean, onChange?: (on: boolean) => void, title = "") {
  const l = document.createElement("label");
  l.className = "lf lf-check";
  if (title) l.title = title;
  const input = Object.assign(document.createElement("input"), { type: "checkbox", checked });
  if (onChange) input.addEventListener("change", () => onChange(input.checked));
  l.append(input, Object.assign(document.createElement("span"), { textContent: label }));
  return { label: l, input };
}

export function textInput(value: string, placeholder = "") {
  const i = Object.assign(document.createElement("input"), { type: "text", value, placeholder });
  i.spellcheck = false;
  return i;
}

export function numberInput(value: number, min: number, max: number, step: number) {
  return Object.assign(document.createElement("input"), { type: "number", value: String(value), min: String(min), max: String(max), step: String(step) });
}

export function select(options: [string, string][], value: string) {
  const s = document.createElement("select");
  for (const [v, t] of options) s.append(new Option(t, v, false, v === value));
  return s;
}

/**
 * Sets a menu's choices and value. The choices are rebuilt only when they
 * differ: rebuilding them would disturb a menu that is open.
 */
export function setChoices(menu: HTMLSelectElement, choices: [string, string][], value: string) {
  const same = menu.options.length === choices.length && choices.every(([v, t], i) => menu.options[i].value === v && menu.options[i].text === t);
  if (!same) menu.replaceChildren(...choices.map(([v, t]) => new Option(t, v)));
  if (menu.value !== value) menu.value = value;
}

/** Whether an event is on a menu or on one of the choices in its open list. */
export function inMenu(target: EventTarget | null) {
  return target instanceof Element && !!target.closest("select");
}

/** A number input with its unit after it. */
export function withUnit(input: HTMLElement, unit: string) {
  const wrap = document.createElement("span");
  wrap.className = "lf-unit";
  wrap.append(input, document.createTextNode(unit));
  return wrap;
}

/** A small heading inside a dialog. */
export function section(text: string) {
  return Object.assign(document.createElement("div"), { className: "dlg-section", textContent: text });
}

/** Turns base64 into bytes for a Blob. */
export function base64Bytes(b64: string) {
  const bin = atob(b64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return bytes;
}

/** Bytes as base64, in pieces so large pictures don't overflow the stack. */
export function bytesBase64(bytes: Uint8Array) {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(binary);
}

/**
 * A setting of a block that is text. Without this, a caption or a date that
 * looks like a number ("2026") comes back as one when the block is copied
 * or moved, and is then lost.
 */
export function textAttribute(name: string, fallback = "") {
  return { default: fallback, parseHTML: (el: HTMLElement) => el.getAttribute(name) ?? fallback };
}
