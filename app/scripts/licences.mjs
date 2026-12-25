// Collects the licences of everything that ships inside Scrift, for the
// "Third-party licences" page: the Rust crates and npm packages it is built
// from, the fonts, and the texts in app/licences. Writes
// public/licences.json; runs before every build (npm run build), so the
// page always matches the versions that were built.
//
// The build stops if a package has no licence text and none can be made for
// it, so nothing is left out unnoticed.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const app = join(dirname(fileURLToPath(import.meta.url)), "..");
const root = join(app, "..");

/** The Typst version app/licences/Typst-NOTICE.txt was taken from. */
const TYPST_NOTICE = "0.15.1";

/** The systems Scrift is released for (as in deny.toml). */
const TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"];

const tidy = (s) => s.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").replace(/[ \t]+$/gm, "").replace(/^\n+|\n+$/g, "");
const read = (...path) => tidy(readFileSync(join(...path), "utf8"));
const own = (name) => read(app, "licences", name);

const texts = [];
const numbers = new Map();
/** The number of a text; the same text is stored once. */
function text(t) {
  if (!numbers.has(t)) numbers.set(t, texts.push(t) - 1);
  return numbers.get(t);
}

// ---- Licence texts ----

const MIT = `Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.`;

const isLicenceFile = (f) => /^(licen[sc]es?|copying|copyright|notice|unlicense)([-_.].*)?$/i.test(f) && !/\.(rs|js|ts|html|json)$/i.test(f);

/** The licence files of a package, by name. */
function licenceFiles(dir) {
  const out = [];
  for (const e of readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name))) {
    if (!isLicenceFile(e.name)) continue;
    if (e.isFile()) out.push([e.name, read(dir, e.name)]);
    else if (e.isDirectory()) {
      for (const f of readdirSync(join(dir, e.name), { withFileTypes: true })) if (f.isFile()) out.push([f.name, read(dir, e.name, f.name)]);
    }
  }
  return out.filter(([, t]) => t);
}

/** Where a package may be used under MIT, that licence is the one used, and
 * the others are left out. Notices are always kept. */
function chosen(files, licence) {
  const free = licence.split(/ OR |\//).map((s) => s.replace(/[()]/g, "").trim());
  if (!free.includes("MIT") || / AND /.test(licence)) return files;
  const isMit = ([name, t]) => /mit/i.test(name) || /Permission is hereby granted, free of charge/.test(t);
  const isOther = ([name]) => /apache|unlicen|zlib|bsd|cc0|0bsd|boost|bsl/i.test(name);
  return files.some(isMit) ? files.filter((f) => isMit(f) || !isOther(f)) : files;
}

/** Who holds the copyright, for packages that say so only in their repository. */
const COPYRIGHT = { "webview2-com": "2021 Bill Avery", "webview2-com-sys": "2021 Bill Avery", "webview2-com-macros": "2021 Bill Avery" };

/** The text for a package that has no licence file. */
function standard(p) {
  const by = COPYRIGHT[p.name] ?? (p.authors?.length ? p.authors.map((a) => a.replace(/\s*<[^>]*>/, "")).join(", ") : `the ${p.name} developers`);
  const has = (id) => p.license.split(/ OR | AND |\/|[()]/).map((s) => s.trim()).includes(id);
  if (has("MIT")) return [`MIT License\n\nCopyright (c) ${by}\n\n${MIT}`];
  if (has("Apache-2.0")) return [`Copyright (c) ${by}`, own("Apache-2.0.txt")];
  if (has("MPL-2.0")) return [own("MPL-2.0.txt")];
  // Asks for nothing, not even this.
  if (has("0BSD") || has("CC0-1.0")) return [`Copyright (c) ${by}\n\nLicensed under ${p.license}, which allows any use without conditions.`];
  throw new Error(`${p.name} ${p.version} (${p.license}) has no licence text. Add one to app/licences and to app/scripts/licences.mjs.`);
}

function licencesOf(p, dir, siblings = []) {
  let files = licenceFiles(dir);
  // A crate from a repository with several often leaves the file out: use
  // the one of the crate next to it.
  for (const s of siblings) if (!files.length) files = licenceFiles(s);
  const found = chosen(files, p.license).map(([, t]) => t);
  return (found.length ? found : standard(p)).map(text);
}

// ---- Rust crates ----

function crates() {
  const found = new Map();
  let all = [];
  for (const target of TARGETS) {
    const json = execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", target], {
      cwd: root,
      maxBuffer: 1 << 28,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
    });
    const meta = JSON.parse(json);
    const nodes = new Map(meta.resolve.nodes.map((n) => [n.id, n]));
    const byId = new Map(meta.packages.map((p) => [p.id, p]));
    all = all.concat(meta.packages);
    // What the app is made of: not what only builds or tests it.
    const todo = [meta.packages.find((p) => p.name === "scrift" && !p.source).id];
    const seen = new Set(todo);
    while (todo.length) {
      for (const d of nodes.get(todo.pop()).deps) {
        if (seen.has(d.pkg) || !d.dep_kinds.some((k) => k.kind === null)) continue;
        seen.add(d.pkg);
        todo.push(d.pkg);
      }
    }
    for (const id of seen) if (byId.get(id).source) found.set(id, byId.get(id));
  }
  const typst = [...found.values()].find((p) => p.name === "typst");
  if (typst.version !== TYPST_NOTICE) {
    throw new Error(`Typst is ${typst.version}, but app/licences/Typst-NOTICE.txt is from ${TYPST_NOTICE}. See app/licences/README.md.`);
  }
  return [...found.values()].map((p) => {
    if (!p.license && !p.license_file) throw new Error(`${p.name} ${p.version} doesn't say which licence it has.`);
    p.license ??= "See the text";
    const siblings = p.repository ? all.filter((o) => o.source && o.id !== p.id && o.repository === p.repository && o.license === p.license).map((o) => dirname(o.manifest_path)) : [];
    const item = { group: "Rust packages", name: p.name, version: p.version, licence: p.license, url: p.repository || `https://crates.io/crates/${p.name}`, texts: licencesOf(p, dirname(p.manifest_path), siblings) };
    if (p.name === "typst") item.texts.push(text(own("Typst-NOTICE.txt")));
    return item;
  });
}

// ---- npm packages ----

function npm() {
  const lock = JSON.parse(readFileSync(join(app, "package-lock.json"), "utf8")).packages;
  return Object.entries(lock)
    .filter(([path, p]) => path && !p.dev && existsSync(join(app, path)))
    .map(([path, p]) => {
      const about = JSON.parse(readFileSync(join(app, path, "package.json"), "utf8"));
      const repo = typeof about.repository === "string" ? about.repository : about.repository?.url;
      const author = typeof about.author === "string" ? about.author : about.author?.name;
      const name = path.slice(path.lastIndexOf("node_modules/") + 13);
      const url = /^(git\+)?(https|git|ssh):\/\//.test(repo ?? "") ? repo.replace(/^git\+/, "").replace(/^(git|ssh):\/\/(git@)?/, "https://").replace(/\.git$/, "") : `https://www.npmjs.com/package/${name}`;
      return { group: "Editor packages", name, version: p.version, licence: p.license, url, texts: licencesOf({ name, version: p.version, license: p.license, authors: author ? [author] : [] }, join(app, path)) };
    });
}

// ---- Everything else ----

const items = [
  { group: "Scrift", name: "Scrift", licence: "GPL-3.0-only", url: "https://github.com/WillyBoj/Scrift", texts: [text(read(root, "LICENSE"))] },
  { group: "Fonts", name: "Source Serif 4 and Source Sans 3", licence: "OFL-1.1", url: "https://github.com/adobe-fonts", texts: [text(read(root, "core", "fonts", "LICENSE.md"))] },
  { group: "Fonts", name: "KaTeX fonts (equation field)", licence: "MIT", url: "https://github.com/KaTeX/katex-fonts", texts: [text(own("KaTeX-fonts.txt"))] },
  {
    group: "Other parts",
    name: "Rust standard library",
    licence: "MIT OR Apache-2.0",
    url: "https://github.com/rust-lang/rust",
    texts: [text(`MIT License\n\nCopyright (c) The Rust Project Developers (see https://thanks.rust-lang.org)\n\n${MIT}`)],
  },
  { group: "Other parts", name: "Microsoft WebView2 loader (Windows version)", licence: "BSD-3-Clause", url: "https://www.nuget.org/packages/Microsoft.Web.WebView2", texts: [text(own("WebView2.txt"))] },
  ...npm(),
  ...crates(),
];
const assets = items.find((i) => i.name === "typst-assets");
if (!assets) throw new Error("typst-assets, which has the fonts that come with Typst, was not found.");
items.push({ ...assets, group: "Fonts", name: "New Computer Modern, Libertinus Serif and DejaVu Sans Mono (come with Typst)", version: undefined, licence: "GUST Font License, OFL-1.1, Bitstream Vera" });

const groups = ["Scrift", "Fonts", "Other parts", "Editor packages", "Rust packages"];
items.sort((a, b) => groups.indexOf(a.group) - groups.indexOf(b.group) || a.name.localeCompare(b.name, "en") || String(a.version).localeCompare(String(b.version), "en"));

mkdirSync(join(app, "public"), { recursive: true });
writeFileSync(join(app, "public", "licences.json"), JSON.stringify({ shareAlike: own("CC-BY-SA-3.0.txt"), texts, items }));
console.log(`Third-party licences: ${items.length} entries, ${texts.length} texts.`);
