// Equations: inline (in the text) or on their own line (numbered or not).
// They are built in a dialog with buttons and a visual field (MathLive),
// or written or pasted as LaTeX or as Typst's own math notation, with a
// live preview. The document keeps Typst math, and the editor shows it
// exactly as Typst sets it. An equation Typst cannot read is kept, marked in
// red, and leaves the rest of the document alone.

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";
import { placeBelow } from "./below";

const cache = new Map<string, Promise<string>>();

/** The equation as SVG (cached); rejects with Typst's error message. */
export function renderMath(math: string, display: boolean): Promise<string> {
  const key = `${display ? "D" : "I"}${math}`;
  let p = cache.get(key);
  if (!p) {
    p = invoke<string>("render_math", { math, display });
    cache.set(key, p);
    p.catch(() => cache.delete(key));
    if (cache.size > 500) cache.delete(cache.keys().next().value!);
  }
  return p;
}

function svgUrl(svg: string) {
  return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
}

/** Shows the equation in `host`, or a red note if Typst cannot read it. */
function paint(host: HTMLElement, math: string, display: boolean) {
  host.dataset.math = math;
  if (!math.trim()) {
    host.textContent = "Empty equation";
    host.classList.add("math-error");
    return;
  }
  renderMath(math, display)
    .then((svg) => {
      if (host.dataset.math !== math) return;
      const img = document.createElement("img");
      img.src = svgUrl(svg);
      img.alt = math;
      img.draggable = false;
      img.onload = () => URL.revokeObjectURL(img.src);
      host.classList.remove("math-error");
      host.replaceChildren(img);
    })
    .catch((e) => {
      if (host.dataset.math !== math) return;
      host.classList.add("math-error");
      host.textContent = math;
      host.title = `This equation has an error: ${e}. Click to fix it.`;
    });
}

export const MathInline = Node.create({
  name: "mathInline",
  group: "inline",
  inline: true,
  atom: true,
  selectable: true,
  addAttributes() {
    return { math: { default: "", rendered: false }, valid: { default: true, rendered: false } };
  },
  parseHTML: () => [{ tag: "span[data-math-inline]", getAttrs: (el) => ({ math: (el as HTMLElement).getAttribute("data-math-inline") ?? "" }) }],
  renderHTML: ({ node, HTMLAttributes }) => ["span", mergeAttributes(HTMLAttributes, { "data-math-inline": node.attrs.math, class: "math-inline" })],
  renderText: ({ node }) => node.attrs.math,
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("span");
      dom.className = "math-inline";
      dom.title = "Equation: click to edit";
      paint(dom, node.attrs.math, false);
      return {
        dom,
        update: (n) => {
          if (n.type.name !== "mathInline") return false;
          if (n.attrs.math !== dom.dataset.math) paint(dom, n.attrs.math, false);
          return true;
        },
      };
    };
  },
});

export const MathBlock = Node.create({
  name: "mathBlock",
  group: "block",
  atom: true,
  selectable: true,
  draggable: true,
  addAttributes() {
    return {
      math: { default: "", rendered: false },
      numbered: {
        default: true,
        parseHTML: (el) => el.getAttribute("data-numbered") !== "false",
        renderHTML: (attrs) => (attrs.numbered === false ? { "data-numbered": "false" } : {}),
      },
      label: {
        default: null,
        parseHTML: (el) => el.getAttribute("data-label"),
        renderHTML: (attrs) => (attrs.label ? { "data-label": attrs.label } : {}),
      },
      valid: { default: true, rendered: false },
    };
  },
  parseHTML: () => [{ tag: "div[data-math-block]", getAttrs: (el) => ({ math: (el as HTMLElement).getAttribute("data-math-block") ?? "" }) }],
  renderHTML: ({ node, HTMLAttributes }) => ["div", mergeAttributes(HTMLAttributes, { "data-math-block": node.attrs.math, class: "math-block" })],
  addNodeView() {
    return ({ node }) => {
      const dom = document.createElement("div");
      dom.className = "math-block";
      dom.title = "Equation: click to edit";
      const body = document.createElement("div");
      body.className = "math-body";
      dom.append(body);
      const set = (n: typeof node) => {
        dom.toggleAttribute("data-numbered", n.attrs.numbered !== false);
        paint(body, n.attrs.math, true);
      };
      set(node);
      return {
        dom,
        update: (n) => {
          if (n.type.name !== "mathBlock") return false;
          dom.toggleAttribute("data-numbered", n.attrs.numbered !== false);
          if (n.attrs.math !== body.dataset.math) paint(body, n.attrs.math, true);
          return true;
        },
      };
    };
  },
});

/**
 * Buttons in the dialog: label, Typst, LaTeX, hint. In the LaTeX, `#@` is
 * the selection (or an empty box) and `#?` an empty box to fill in.
 */
type Button = [string, string, string, string];
const STRUCTURES: Button[] = [
  ["a⁄b", "(a)/(b)", "\\frac{#@}{#?}", "Fraction"],
  ["x²", "^(2)", "#@^{#?}", "Superscript"],
  ["xᵢ", "_(i)", "#@_{#?}", "Subscript"],
  ["√", "sqrt(x)", "\\sqrt{#@}", "Square root"],
  ["ⁿ√", "root(3, x)", "\\sqrt[#?]{#@}", "Root"],
  ["∑", "sum_(i=1)^n ", "\\sum_{#?}^{#?}", "Sum"],
  ["∏", "product_(i=1)^n ", "\\prod_{#?}^{#?}", "Product"],
  ["∫", "integral_a^b ", "\\int_{#?}^{#?}", "Integral"],
  ["lim", "lim_(x -> 0) ", "\\lim_{#?}", "Limit"],
  ["log", "log ", "\\log ", "Logarithm"],
  ["ln", "ln ", "\\ln ", "Natural logarithm"],
  ["( )", "lr(( ))", "\\left(#@\\right)", "Brackets that grow"],
  ["[ ]", "lr([ ])", "\\left[#@\\right]", "Square brackets that grow"],
  ["| |", "abs(x)", "\\left|#@\\right|", "Absolute value"],
  ["x̂", "hat(x)", "\\hat{#@}", "Hat (estimate)"],
  ["x̄", "macron(x)", "\\bar{#@}", "Bar (mean)"],
  ["{", 'cases(1 "if" x > 0, 0 "otherwise")', "\\begin{cases} #? & #? \\\\ #? & #? \\end{cases}", "Cases"],
  ["text", '"text"', "\\text{text}", "Words inside an equation"],
];
const SYMBOLS: Button[] = [
  ["≤", "<= ", "\\le ", "Less or equal"],
  ["≥", ">= ", "\\ge ", "Greater or equal"],
  ["≠", "!= ", "\\ne ", "Not equal"],
  ["≈", "approx ", "\\approx ", "Approximately"],
  ["∼", "tilde.op ", "\\sim ", "Distributed as"],
  ["∝", "prop ", "\\propto ", "Proportional to"],
  ["±", "plus.minus ", "\\pm ", "Plus or minus"],
  ["×", "times ", "\\times ", "Times"],
  ["·", "dot ", "\\cdot ", "Dot"],
  ["→", "-> ", "\\to ", "Arrow"],
  ["∈", "in ", "\\in ", "In"],
  ["∩", "inter ", "\\cap ", "And (intersection)"],
  ["∪", "union ", "\\cup ", "Or (union)"],
  ["∣", "| ", "\\mid ", "Given"],
  ["⊥", "perp ", "\\perp ", "Independent of"],
  ["∂", "partial ", "\\partial ", "Partial derivative"],
  ["∞", "infinity ", "\\infty ", "Infinity"],
  ["…", "dots.c ", "\\cdots ", "And so on"],
];
const GREEK: Button[] = (
  [
    ["α", "alpha"], ["β", "beta"], ["γ", "gamma"], ["δ", "delta"], ["ε", "epsilon", "varepsilon"], ["θ", "theta"], ["κ", "kappa"], ["λ", "lambda"],
    ["μ", "mu"], ["π", "pi"], ["ρ", "rho"], ["σ", "sigma"], ["τ", "tau"], ["φ", "phi", "varphi"], ["χ", "chi"], ["ω", "omega"],
    ["Γ", "Gamma"], ["Δ", "Delta"], ["Λ", "Lambda"], ["Σ", "Sigma"], ["Φ", "Phi"], ["Ω", "Omega"],
  ] as [string, string, string?][]
).map(([sign, name, latex]) => [sign, `${name} `, `\\${latex ?? name} `, name]);

/** Brackets around a matrix: label, Typst's delim, LaTeX environment. */
const MATRICES: [string, string, string][] = [
  ["( )", "", "pmatrix"],
  ["[ ]", 'delim: "[", ', "bmatrix"],
  ["| |", 'delim: "|", ', "vmatrix"],
];

/** How the equation is written in the dialog; the last choice is remembered. */
type Mode = "visual" | "latex" | "typst";
const STORE_MODE = "scrift-equation-mode";
const MODES: [Mode, string, string][] = [
  ["visual", "Visual", "Build the equation with the buttons and the keyboard"],
  ["latex", "LaTeX", "Write or paste LaTeX"],
  ["typst", "Typst", "Typst's math notation, which is what the document keeps"],
];

type Field = import("mathlive").MathfieldElement;

/** The visual field, loaded the first time it is used. */
async function visualField(): Promise<Field> {
  const [{ MathfieldElement }] = await Promise.all([import("mathlive"), import("mathlive/fonts.css")]);
  // The fonts come with the app, and it makes no sounds.
  MathfieldElement.fontsDirectory = null;
  MathfieldElement.soundsDirectory = null;
  MathfieldElement.plonkSound = null;
  const field = new MathfieldElement();
  field.mathVirtualKeyboardPolicy = "manual";
  return field;
}

/** Shortcuts that change ordinary letters into something else (dx, ii, ee). */
const SURPRISING = /exponentialE|differentialD|imaginaryI|imaginaryJ/;

let labelCounter = 0;

/** Typst's error, with advice for the mistakes people make most. */
function explain(error: string) {
  const unknown = /unknown variable: (\w+)/.exec(error);
  if (unknown) {
    const w = unknown[1];
    return `“${w}” is not a symbol Typst knows. For letters multiplied together write ${w.split("").join(" ")}; for a word write "${w}" in quotes.`;
  }
  if (/unclosed delimiter/.test(error)) return "A bracket is opened but not closed.";
  if (/unexpected closing/.test(error)) return "There is a closing bracket without an opening one.";
  return error;
}

/**
 * The equation dialog. With `pos`, edits the equation there; otherwise
 * inserts one: on its own line in an empty paragraph, else in the text.
 */
export function equationDialog(editor: Editor, pos?: number) {
  const existing = pos !== undefined ? editor.state.doc.nodeAt(pos) : null;
  const { $from, empty } = editor.state.selection;
  const emptyParagraph = $from.parent.type.name === "paragraph" && $from.parent.content.size === 0;
  let display = existing ? existing.type.name === "mathBlock" : emptyParagraph;
  let numbered = existing?.type.name === "mathBlock" ? existing.attrs.numbered !== false : true;
  const selectedText = !existing && !empty ? editor.state.doc.textBetween(editor.state.selection.from, editor.state.selection.to) : "";

  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop";
  const box = document.createElement("div");
  box.className = "modal equation-dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "Equation");
  box.innerHTML = `
    <div class="modal-head"><strong></strong><button type="button" class="small icon-x" title="Close (Esc)">×</button></div>
    <div class="modal-tabs"></div>
    <div class="eq-palette"></div>
    <div class="eq-palette eq-symbols"></div>
    <div class="eq-visual"></div>
    <textarea class="eq-input" rows="3" spellcheck="false"></textarea>
    <p class="eq-note modal-note" hidden></p>
    <div class="eq-preview" aria-live="polite"></div>
    <div class="eq-options">
      <label><input type="checkbox" class="eq-display"> On its own line</label>
      <label><input type="checkbox" class="eq-numbered"> Numbered, so it can be referred to</label>
      <a class="eq-help" href="#">How to write equations</a>
    </div>
    <div class="modal-foot"><p class="modal-note eq-hint"></p><div class="row-tight"></div></div>`;
  box.querySelector("strong")!.textContent = existing ? "Edit equation" : "Insert equation";
  const visual = box.querySelector<HTMLDivElement>(".eq-visual")!;
  const input = box.querySelector<HTMLTextAreaElement>(".eq-input")!;
  const note = box.querySelector<HTMLElement>(".eq-note")!;
  const hint = box.querySelector<HTMLElement>(".eq-hint")!;
  const preview = box.querySelector<HTMLDivElement>(".eq-preview")!;
  const displayBox = box.querySelector<HTMLInputElement>(".eq-display")!;
  const numberedBox = box.querySelector<HTMLInputElement>(".eq-numbered")!;
  displayBox.checked = display;
  numberedBox.checked = numbered;
  const syncOptions = () => {
    numberedBox.closest("label")!.hidden = !displayBox.checked;
  };
  syncOptions();

  // The equation as the document will keep it. It changes only when the
  // user changes something, so opening and saving leaves it as it was.
  let math: string = existing?.attrs.math ?? selectedText;
  let mode: Mode = "typst";
  let field: Field | null = null;
  /** What is wrong with the LaTeX, if it can't be read. */
  let problem = "";
  let reading = 0;
  /** Something was typed, pasted or built since this way of writing was chosen. */
  let touched = false;

  /** LaTeX was typed, pasted or built: the equation follows. */
  const readLatex = async (latex: string) => {
    touched = true;
    const turn = ++reading;
    let next = "";
    let unknown: string[] = [];
    problem = "";
    if (latex.trim()) {
      try {
        ({ math: next, unknown } = await invoke<{ math: string; unknown: string[] }>("latex_to_math", { latex }));
      } catch (e) {
        if (turn === reading) problem = String(e);
      }
    }
    if (turn !== reading) return;
    if (!problem) math = next;
    note.hidden = !unknown.length;
    note.textContent = unknown.length ? `Not known, so kept as words: ${unknown.join(", ")}` : "";
    void update();
  };

  const tabs = box.querySelector(".modal-tabs")!;
  const tabButtons = MODES.map(([m, label, title]) => {
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: label, title, type: "button" });
    b.onclick = () => {
      localStorage.setItem(STORE_MODE, m);
      void setMode(m);
    };
    tabs.append(b);
    return b;
  });

  /** Shows the equation in the chosen way. What LaTeX can't say is shown as Typst. */
  const setMode = async (wanted: Mode) => {
    // What was typed in the last moment comes along.
    if (touched && mode === "latex") {
      window.clearTimeout(timer);
      await readLatex(input.value);
    }
    const latex = wanted === "typst" ? "" : math.trim() ? await invoke<string | null>("math_to_latex", { math }).catch(() => null) : "";
    if (wanted === "visual" && latex !== null && !field) {
      field = await visualField().catch(() => null);
      if (field) {
        visual.replaceChildren(field);
        field.menuItems = [];
        field.inlineShortcuts = Object.fromEntries(Object.entries(field.inlineShortcuts).filter(([, v]) => !SURPRISING.test(typeof v === "string" ? v : JSON.stringify(v))));
        field.addEventListener("input", () => void readLatex(field!.value));
      } else {
        wanted = "latex";
      }
    }
    if (!box.isConnected && !document.body.contains(backdrop)) return;
    const asTypst = latex === null;
    mode = asTypst ? "typst" : wanted;
    touched = false;
    problem = "";
    note.hidden = !asTypst;
    note.textContent = asTypst ? "This equation uses something only Typst has, or has a mistake in it, so it is shown as Typst code." : "";
    tabButtons.forEach((b, i) => b.classList.toggle("active", MODES[i][0] === mode));
    visual.hidden = mode !== "visual";
    input.hidden = mode === "visual";
    if (mode === "visual") {
      field!.setValue(latex!, { silenceNotifications: true });
      field!.focus();
      hint.textContent = "Tab goes to the next empty box. Type names such as alpha, sum or sqrt, / for a fraction, ^ and _ for super- and subscript. Ctrl+Enter to finish.";
    } else {
      input.value = mode === "latex" ? latex! : math;
      input.placeholder = mode === "latex" ? "Write or paste LaTeX, e.g.  y = \\beta_0 + \\beta_1 x + \\varepsilon" : "e.g.  y = beta_0 + beta_1 x + epsilon";
      hint.innerHTML = mode === "latex" ? "Ctrl+Enter to finish." : "Ctrl+Enter to finish. Letters next to each other need a space: <code>a b</code>, not <code>ab</code>.";
      input.focus();
    }
    void update();
  };

  const insert = ([, typst, latex]: Button | [string, string, string]) => {
    if (mode === "visual" && field) {
      field.insert(latex, { selectionMode: "placeholder", focus: true });
      void readLatex(field.value);
      return;
    }
    const { selectionStart: a, selectionEnd: z, value } = input;
    const before = value.slice(0, a);
    let snippet = typst;
    if (mode === "latex") {
      snippet = latex.replace("#@", value.slice(a, z)).replace(/#[?@]/g, "");
    }
    // Typst needs a space between a word and the next symbol name.
    const pad = before && /[\w)]$/.test(before) && /^[a-z]/i.test(snippet) ? " " : "";
    input.value = before + pad + snippet + value.slice(z);
    // LaTeX: the cursor goes into the first empty brackets.
    const gap = mode === "latex" ? snippet.indexOf("{}") : -1;
    const caret = a + pad.length + (gap >= 0 ? gap + 1 : snippet.length);
    input.setSelectionRange(caret, caret);
    input.focus();
    changed();
  };
  const paletteButton = (b: Button) => {
    const el = Object.assign(document.createElement("button"), { textContent: b[0], title: b[3], type: "button" });
    // The field keeps the cursor and the selection.
    el.onmousedown = (e) => e.preventDefault();
    el.onclick = () => insert(b);
    return el;
  };
  const [structures, symbols] = box.querySelectorAll(".eq-palette");
  const matrix = matrixButton((rows, cols, [, delim, env]) => {
    const row = (cell: (r: number, c: number) => string, r: number, sep: string) => Array.from({ length: cols }, (_, c) => cell(r, c)).join(sep);
    const all = (cell: (r: number, c: number) => string, sep: string, end: string) => Array.from({ length: rows }, (_, r) => row(cell, r, sep)).join(end);
    insert(["", `mat(${delim}${all((r, c) => `a_(${r + 1}${c + 1})`, ", ", "; ")})`, `\\begin{${env}} ${all(() => "#?", " & ", " \\\\ ")} \\end{${env}}`]);
  });
  structures.append(...STRUCTURES.map(paletteButton));
  // Beside the sums and integrals.
  structures.insertBefore(matrix, structures.children[9]);
  symbols.append(...SYMBOLS.map(paletteButton), ...GREEK.map(paletteButton));

  let valid = true;
  let timer: number | undefined;
  const update = async () => {
    const shown = math;
    if (problem) {
      preview.className = "eq-preview error";
      preview.textContent = problem;
      valid = false;
      return;
    }
    if (!math.trim()) {
      preview.className = "eq-preview empty";
      preview.textContent = "The equation appears here as you type.";
      valid = false;
      return;
    }
    try {
      const svg = await renderMath(math, displayBox.checked);
      if (math !== shown || problem) return;
      const img = document.createElement("img");
      img.src = svgUrl(svg);
      img.alt = math;
      preview.className = "eq-preview";
      preview.replaceChildren(img);
      valid = true;
    } catch (e) {
      if (math !== shown || problem) return;
      preview.className = "eq-preview error";
      preview.textContent = explain(String(e));
      valid = false;
    }
  };
  const schedule = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void update(), 180);
  };
  function changed() {
    touched = true;
    if (mode === "latex") {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void readLatex(input.value), 180);
    } else {
      math = input.value;
      schedule();
    }
  }
  input.addEventListener("input", changed);
  // LaTeX pasted among the Typst code is read as LaTeX.
  input.addEventListener("paste", (e) => {
    const text = e.clipboardData?.getData("text/plain") ?? "";
    if (mode !== "typst" || input.value.trim() || !/\\[a-zA-Z]{2,}|^\s*\$/.test(text)) return;
    e.preventDefault();
    math = "";
    void setMode("latex").then(() => {
      input.value = text.trim();
      void readLatex(input.value);
    });
  });
  displayBox.addEventListener("change", () => {
    syncOptions();
    schedule();
  });
  box.querySelector(".eq-help")!.addEventListener("click", (e) => {
    e.preventDefault();
    void invoke("open_math_help");
  });

  const close = () => {
    backdrop.remove();
    editor.commands.focus();
  };
  const finish = async () => {
    // What was typed in the last moment counts too.
    window.clearTimeout(timer);
    if (touched && mode !== "typst") await readLatex(mode === "visual" ? field!.value : input.value);
    if (problem) return;
    math = math.trim();
    display = displayBox.checked;
    numbered = numberedBox.checked;
    backdrop.remove();
    if (!math) {
      if (existing && pos !== undefined) editor.chain().focus().deleteRange({ from: pos, to: pos + existing.nodeSize }).run();
      else editor.commands.focus();
      return;
    }
    const label = existing?.attrs.label ?? `eq:${Date.now().toString(36)}${(labelCounter++).toString(36)}`;
    const node = display
      ? { type: "mathBlock", attrs: { math, numbered, label, valid } }
      : { type: "mathInline", attrs: { math, valid } };
    if (existing && pos !== undefined) {
      editor.chain().focus().insertContentAt({ from: pos, to: pos + existing.nodeSize }, node).run();
    } else if (display && emptyParagraph) {
      editor.chain().focus().insertContentAt({ from: $from.before(), to: $from.after() }, node).run();
    } else if (display) {
      editor.chain().focus().command(placeBelow).insertContent(node).run();
    } else {
      editor.chain().focus().insertContent(node).run();
    }
  };

  const buttons = box.querySelector(".modal-foot .row-tight")!;
  if (existing) {
    const del = Object.assign(document.createElement("button"), { textContent: "Delete equation", type: "button" });
    del.onclick = () => {
      backdrop.remove();
      if (pos !== undefined) editor.chain().focus().deleteRange({ from: pos, to: pos + existing.nodeSize }).run();
    };
    buttons.append(del);
  }
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel", type: "button" });
  cancel.onclick = close;
  box.querySelector<HTMLButtonElement>(".modal-head .icon-x")!.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: existing ? "Save" : "Insert", type: "button" });
  ok.onclick = () => void finish();
  buttons.append(cancel, ok);
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") close();
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      e.stopPropagation();
      void finish();
    }
  }, true);
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  backdrop.append(box);
  document.body.append(backdrop);
  const last = localStorage.getItem(STORE_MODE) as Mode | null;
  void setMode(last && MODES.some(([m]) => m === last) ? last : "visual");
}

/** The Matrix button: a grid to choose the size from, and the brackets. */
function matrixButton(pick: (rows: number, cols: number, brackets: (typeof MATRICES)[number]) => void) {
  const wrap = document.createElement("span");
  wrap.className = "eq-matrix";
  const open = Object.assign(document.createElement("button"), { textContent: "▦ ▾", title: "Matrix", type: "button" });
  const pop = document.createElement("div");
  pop.className = "eq-matrix-pop";
  pop.hidden = true;
  let brackets = MATRICES[0];
  const kinds = document.createElement("div");
  kinds.className = "row-tight";
  const kindButtons = MATRICES.map((m) => {
    const b = Object.assign(document.createElement("button"), { className: "small", textContent: m[0], type: "button", title: "Brackets around the matrix" });
    b.onclick = () => {
      brackets = m;
      kindButtons.forEach((x, i) => x.classList.toggle("active", MATRICES[i] === m));
    };
    return b;
  });
  kindButtons[0].classList.add("active");
  kinds.append(...kindButtons);
  const grid = document.createElement("div");
  grid.className = "eq-matrix-grid";
  const size = Object.assign(document.createElement("div"), { className: "eq-matrix-size", textContent: "Choose a size" });
  const cells: HTMLButtonElement[] = [];
  for (let r = 1; r <= 5; r++) {
    for (let c = 1; c <= 6; c++) {
      const cell = Object.assign(document.createElement("button"), { type: "button", title: `${r} × ${c}`, ariaLabel: `${r} rows, ${c} columns` });
      const mark = () => {
        cells.forEach((x, i) => x.classList.toggle("on", Math.floor(i / 6) < r && i % 6 < c));
        size.textContent = `${r} × ${c}`;
      };
      cell.addEventListener("mouseenter", mark);
      cell.addEventListener("focus", mark);
      cell.onclick = () => {
        pop.hidden = true;
        pick(r, c, brackets);
      };
      cells.push(cell);
    }
  }
  grid.append(...cells);
  pop.append(kinds, grid, size);
  open.onclick = () => (pop.hidden = !pop.hidden);
  wrap.addEventListener("mousedown", (e) => e.preventDefault());
  wrap.addEventListener("focusout", (e) => {
    if (!wrap.contains(e.relatedTarget as globalThis.Node | null)) pop.hidden = true;
  });
  wrap.append(open, pop);
  return wrap;
}
