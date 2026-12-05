// Equations: inline (in the text) or on their own line (numbered or not).
// They are written in Typst's math notation in a dialog with a live
// preview and buttons for common symbols, and shown in the editor exactly
// as Typst sets them. An equation Typst cannot read is kept, marked in
// red, and leaves the rest of the document alone.

import { Node, mergeAttributes, type Editor } from "@tiptap/core";
import { invoke } from "@tauri-apps/api/core";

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
      numbered: { default: true, rendered: false },
      label: { default: null, rendered: false },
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

/** Buttons in the dialog: label, what is inserted, and a hint. */
const PALETTE: [string, string, string][] = [
  ["a/b", "(a)/(b)", "Fraction"],
  ["x²", "^(2)", "Superscript"],
  ["xᵢ", "_(i)", "Subscript"],
  ["√", "sqrt(x)", "Square root"],
  ["∑", "sum_(i=1)^n ", "Sum"],
  ["∏", "product_(i=1)^n ", "Product"],
  ["∫", "integral_a^b ", "Integral"],
  ["lim", "lim_(x -> 0) ", "Limit"],
  ["( )", "lr(( ))", "Brackets that grow"],
  ["x̂", "hat(x)", "Hat (estimate)"],
  ["x̄", "macron(x)", "Bar (mean)"],
  ["≤", "<= ", "Less or equal"],
  ["≥", ">= ", "Greater or equal"],
  ["≠", "!= ", "Not equal"],
  ["≈", "approx ", "Approximately"],
  ["±", "plus.minus ", "Plus or minus"],
  ["×", "times ", "Times"],
  ["·", "dot ", "Dot"],
  ["→", "-> ", "Arrow"],
  ["∞", "infinity ", "Infinity"],
  ["α", "alpha ", "alpha"],
  ["β", "beta ", "beta"],
  ["γ", "gamma ", "gamma"],
  ["δ", "delta ", "delta"],
  ["ε", "epsilon ", "epsilon"],
  ["θ", "theta ", "theta"],
  ["λ", "lambda ", "lambda"],
  ["μ", "mu ", "mu"],
  ["π", "pi ", "pi"],
  ["σ", "sigma ", "sigma"],
  ["χ²", "chi^2 ", "chi squared"],
  ["Δ", "Delta ", "Delta"],
  ["[ ]", "mat(a, b; c, d)", "Matrix"],
  ["{", 'cases(1 "if" x > 0, 0 "otherwise")', "Cases"],
  ["text", '"text"', "Words inside an equation"],
];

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
    <div class="modal-head"><strong></strong></div>
    <div class="eq-palette"></div>
    <textarea class="eq-input" rows="3" spellcheck="false" placeholder="e.g.  y = beta_0 + beta_1 x + epsilon"></textarea>
    <div class="eq-preview" aria-live="polite"></div>
    <div class="eq-options">
      <label><input type="checkbox" class="eq-display"> On its own line</label>
      <label><input type="checkbox" class="eq-numbered"> Numbered, so it can be referred to</label>
      <a class="eq-help" href="#">How to write equations</a>
    </div>
    <div class="modal-foot"><p class="modal-note">Ctrl+Enter to finish. Letters next to each other need a space: <code>a b</code>, not <code>ab</code>.</p><div class="row-tight"></div></div>`;
  box.querySelector("strong")!.textContent = existing ? "Edit equation" : "Insert equation";
  const input = box.querySelector<HTMLTextAreaElement>(".eq-input")!;
  const preview = box.querySelector<HTMLDivElement>(".eq-preview")!;
  const displayBox = box.querySelector<HTMLInputElement>(".eq-display")!;
  const numberedBox = box.querySelector<HTMLInputElement>(".eq-numbered")!;
  input.value = existing?.attrs.math ?? selectedText;
  displayBox.checked = display;
  numberedBox.checked = numbered;
  const syncOptions = () => {
    numberedBox.closest("label")!.hidden = !displayBox.checked;
  };
  syncOptions();

  const palette = box.querySelector(".eq-palette")!;
  for (const [label, snippet, title] of PALETTE) {
    const b = Object.assign(document.createElement("button"), { textContent: label, title: `${title}: ${snippet.trim()}`, type: "button" });
    b.onclick = () => {
      const { selectionStart: a, selectionEnd: z, value } = input;
      // Typst needs a space between a word and the next symbol name.
      const before = value.slice(0, a);
      const pad = before && /[\w)]$/.test(before) && /^[a-z]/i.test(snippet) ? " " : "";
      input.value = before + pad + snippet + value.slice(z);
      const caret = a + pad.length + snippet.length;
      input.setSelectionRange(caret, caret);
      input.focus();
      schedule();
    };
    palette.append(b);
  }

  let valid = true;
  let timer: number | undefined;
  const update = async () => {
    const math = input.value;
    if (!math.trim()) {
      preview.className = "eq-preview empty";
      preview.textContent = "The equation appears here as you type.";
      valid = false;
      return;
    }
    try {
      const svg = await renderMath(math, displayBox.checked);
      if (input.value !== math) return;
      const img = document.createElement("img");
      img.src = svgUrl(svg);
      img.alt = math;
      preview.className = "eq-preview";
      preview.replaceChildren(img);
      valid = true;
    } catch (e) {
      if (input.value !== math) return;
      preview.className = "eq-preview error";
      preview.textContent = explain(String(e));
      valid = false;
    }
  };
  const schedule = () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => void update(), 180);
  };
  input.addEventListener("input", schedule);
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
  const finish = () => {
    const math = input.value.trim();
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
    } else {
      editor.chain().focus().insertContent(node).run();
    }
  };

  const buttons = box.querySelector(".row-tight")!;
  if (existing) {
    const del = Object.assign(document.createElement("button"), { textContent: "Delete equation", type: "button" });
    del.onclick = () => {
      input.value = "";
      finish();
    };
    buttons.append(del);
  }
  const cancel = Object.assign(document.createElement("button"), { textContent: "Cancel", type: "button" });
  cancel.onclick = close;
  const ok = Object.assign(document.createElement("button"), { className: "primary", textContent: existing ? "Save" : "Insert", type: "button" });
  ok.onclick = finish;
  buttons.append(cancel, ok);
  box.addEventListener("keydown", (e) => {
    if (e.key === "Escape") close();
    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
      e.preventDefault();
      finish();
    }
  });
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  backdrop.append(box);
  document.body.append(backdrop);
  input.focus();
  input.select();
  void update();
}
