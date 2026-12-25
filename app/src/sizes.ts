// How wide figures and tables are: the choices in their Width menus, and
// "Other size…", a share of the text width or a width in centimetres. The
// widths are read by core/src/convert.rs.

import { button, dialog, field, numberInput, select } from "./ui";

/** The value of the "Other size…" item. It is never stored. */
export const OTHER = "other";

export const FIGURE_WIDTHS: [string, string][] = [
  ["100%", "Full width"],
  ["75%", "75%"],
  ["67%", "Two thirds"],
  ["50%", "Half"],
  ["33%", "Third"],
  ["25%", "Quarter"],
  ["span", "Across all columns"],
];

export const TABLE_WIDTHS: [string, string][] = [
  ["natural", "Fit content"],
  ["full", "Full width"],
  ["75", "75% width"],
  ["67", "Two thirds"],
  ["50", "Half width"],
  ["33", "Third"],
  ["span", "Across columns"],
];

/** Fills a Width menu; a size that isn't one of the choices gets an item of its own. */
export function fillWidths(menu: HTMLSelectElement, choices: [string, string][], value: string) {
  const items = [...choices];
  if (!items.some(([v]) => v === value)) items.push([value, sizeName(value)]);
  items.push([OTHER, "Other size…"]);
  menu.replaceChildren(...items.map(([v, label]) => new Option(label, v, false, v === value)));
  menu.value = value;
}

/** "8.5cm" → "8.5 cm", "60" and "60%" → "60%". */
function sizeName(value: string) {
  const n = parseFloat(value);
  return !Number.isFinite(n) ? value : value.endsWith("cm") ? `${n} cm` : `${n}%`;
}

/** "Other size…": asks for a width, and gives it as "60%" or "8.5cm". */
export function sizeDialog(title: string, value: string, note: string, done: (width: string) => void) {
  const start = parseFloat(value);
  const dlg = dialog(title, { className: "size-dialog", note });
  const unit = select([["%", "% of the text width"], ["cm", "cm"]], value.endsWith("cm") ? "cm" : "%");
  const width = numberInput(Number.isFinite(start) ? start : 100, 1, 100, 1);
  const limits = () => {
    const cm = unit.value === "cm";
    [width.min, width.max, width.step] = cm ? ["1", "60", "0.5"] : ["10", "100", "5"];
  };
  limits();
  unit.addEventListener("change", limits);
  const pair = document.createElement("span");
  pair.className = "lf-unit";
  pair.append(width, unit);
  const apply = () => {
    const n = Number(width.value.replace(",", "."));
    if (!(n > 0)) return width.focus();
    dlg.close();
    done(`${Math.round(Math.min(Number(width.max), Math.max(Number(width.min), n)) * 100) / 100}${unit.value}`);
  };
  dlg.body.append(field("Width", pair));
  dlg.buttons.append(button("Cancel", dlg.close), button("Set width", apply, true));
  dlg.box.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target === width) {
      e.preventDefault();
      apply();
    }
  });
  width.focus();
  width.select();
}
