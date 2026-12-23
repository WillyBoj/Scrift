// Editing together through OneDrive (M5c).
//
// The document lives in a Yjs document (a CRDT): edits from different PCs
// merge in any order without overwriting each other. Each PC saves its copy
// as its own change file in the shared folder next to the .scrift file
// (see collab.rs); every few seconds Scrift reads the others' files and
// merges them in. Comments, layout and the document's own references are
// shared the same way, and figures are copied through the shared folder.
//
// A paragraph that two people changed before seeing each other's edit is
// marked; its card shows both versions to choose from, so nothing is lost.

import type { Editor } from "@tiptap/core";
import { Plugin, PluginKey, type EditorState } from "@tiptap/pm/state";
import { Decoration, DecorationSet } from "@tiptap/pm/view";
import { invoke } from "@tauri-apps/api/core";
import * as Y from "yjs";
import { prosemirrorToYXmlFragment, ySyncPlugin, ySyncPluginKey, yXmlFragmentToProsemirrorJSON } from "y-prosemirror";

type Status = { shared: boolean; folder: string; key: string; marked_changed: boolean; stopped_by: string | null };
type Scan = { changes: { name: string; stamp: number }[]; people: Person[]; stopped: boolean };
type Person = { key: string; name: string; block?: number; where?: string; time?: number };
type Clash = { merged: string; mine: unknown; theirs: unknown; who: string };

export type CollabHooks = {
  /** Comments, layout or references came in from someone else. */
  comments: () => Promise<void> | void;
  layout: () => Promise<void> | void;
  /** The English and the ignored words and problems. */
  proofing: () => Promise<void> | void;
  references: () => Promise<void> | void;
  /** Figures arrived (redraw images, typeset). */
  assets: (names: string[]) => void;
  /** Text came in (typeset again). */
  text: () => void;
  status: (text: string, error?: boolean) => void;
  name: () => string;
  /** Sharing started or stopped (update the buttons; `save`: write the file). */
  changed: (save?: boolean) => void;
};

const REMOTE = "remote";
const POLL_MS = 3000;
const peersKey = new PluginKey<{ people: Person[]; clashes: Clash[] }>("scrift-peers");

let editor: Editor;
let hooks: CollabHooks;
let ydoc: Y.Doc | null = null;
let syncPlugin: Plugin | null = null;
let peersPlugin: Plugin | null = null;
let pollTimer = 0;
let publishTimer = 0;
let seen = new Map<string, number>();
let people: Person[] = [];
let clashes: Clash[] = [];
let applyingRemote = false;
let started = false;

// ---- base64 for the Tauri bridge ----

function toBase64(bytes: Uint8Array) {
  let s = "";
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
}
function fromBase64(b64: string) {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/** A colour of its own for each person. */
export function personColor(key: string) {
  let h = 0;
  for (const c of key) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return `hsl(${h % 360} 65% 45%)`;
}

export function isShared() {
  return started;
}

export function setupCollab(e: Editor, h: CollabHooks) {
  editor = e;
  hooks = h;
  window.setInterval(() => void syncAssets(), 15000);
}

/** After a document is loaded: joins in if the document is shared. */
export async function openCollab() {
  stopCollab();
  const status = await invoke<Status>("collab_status").catch(() => null);
  renderPeople();
  if (status?.shared) await start();
}

/** Starts sharing the open document (Review → Edit together). */
export async function shareDocument() {
  if (started) return;
  await invoke<Status>("collab_share");
  await start();
  hooks.changed();
  hooks.status("Shared. Everyone who opens this file from the shared OneDrive folder edits it with you.");
}

/** Stops sharing for everyone: the document becomes a normal one again. */
export async function stopSharing() {
  if (started) {
    window.clearTimeout(publishTimer);
    await publish();
  }
  await invoke("collab_stop", { by: hooks.name() });
  stopCollab();
  hooks.changed();
  hooks.status("Sharing stopped. Everyone's edits so far are in the document.");
}

/** Someone else stopped sharing: carry on alone, with everything merged so far. */
async function stoppedElsewhere() {
  const status = await invoke<Status>("collab_status").catch(() => null);
  stopCollab();
  hooks.changed(false);
  hooks.status(
    `${status?.stopped_by ?? "A co-author"} stopped sharing this document; their copy has everyone's edits. Close it and open it again to go on from that version.`,
  );
}

/** Stops listening (the document is closing). Writes the last changes first. */
export async function closeCollab() {
  if (!started) return;
  window.clearTimeout(publishTimer);
  await publish();
  await invoke("collab_leave").catch(() => {});
  stopCollab();
}

function stopCollab() {
  window.clearInterval(pollTimer);
  window.clearTimeout(publishTimer);
  if (syncPlugin) editor.unregisterPlugin(ySyncPluginKey);
  if (peersPlugin) editor.unregisterPlugin(peersKey);
  syncPlugin = peersPlugin = null;
  ydoc?.destroy();
  ydoc = null;
  started = false;
  seen = new Map();
  people = [];
  clashes = [];
  renderPeople();
}

async function start() {
  const doc = new Y.Doc();
  ydoc = doc;
  // What this PC saved last time, then everyone else's changes.
  const local = await invoke<string | null>("collab_read_local").catch(() => null);
  if (local) Y.applyUpdate(doc, fromBase64(local), REMOTE);
  const scan = await invoke<Scan>("collab_scan", { presence: presence() });
  for (const c of scan.changes) {
    const data = await invoke<string>("collab_read", { name: c.name }).catch(() => null);
    if (data) Y.applyUpdate(doc, fromBase64(data), REMOTE);
    seen.set(c.name, c.stamp);
  }
  people = scan.people;
  const fragment = doc.getXmlFragment("prosemirror");
  const fresh = fragment.length === 0;
  if (fresh) {
    // The first to share: the document as it is becomes the shared one.
    doc.transact(() => {
      prosemirrorToYXmlFragment(editor.state.doc, fragment);
    });
  }
  // The first to share brings the comments, layout and references; anyone
  // joining takes the shared ones (their file may be older).
  const metaReady = metaMaps(doc).layout.has("value");
  if (fresh || !metaReady) await syncMetaFromApp(true);
  // The editor now shows (and edits) the shared document.
  const sync = ySyncPlugin(fragment);
  const peers = makePeersPlugin();
  syncPlugin = sync;
  peersPlugin = peers;
  editor.registerPlugin(sync);
  editor.registerPlugin(peers);
  started = true;
  if (!fresh && metaReady) await applyMeta();
  doc.on("update", (_u: Uint8Array, origin: unknown) => {
    if (origin !== REMOTE) schedulePublish();
  });
  observeMeta(doc);
  await publish();
  await syncAssets();
  renderPeople();
  updateDecorations();
  hooks.text();
  pollTimer = window.setInterval(() => void poll(), POLL_MS);
}

function schedulePublish() {
  window.clearTimeout(publishTimer);
  publishTimer = window.setTimeout(() => void publish(), 1200);
}

async function publish() {
  if (!ydoc) return;
  await invoke("collab_write", { data: toBase64(Y.encodeStateAsUpdate(ydoc)) }).catch((e) => hooks.status(`Could not save the shared changes: ${e}`, true));
}

/** Where this person is: their name and the paragraph they are in. */
function presence() {
  const { $from } = editor.state.selection;
  const block = $from.depth > 0 ? $from.index(0) : 0;
  let where = "";
  editor.state.doc.forEach((node, _pos, i) => {
    if (i <= block && node.type.name === "heading") where = node.textContent;
  });
  return { name: hooks.name(), block, where: where.slice(0, 60) };
}

async function poll() {
  if (!ydoc) return;
  let scan;
  try {
    scan = await invoke<Scan>("collab_scan", { presence: presence() });
  } catch (e) {
    hooks.status(`Shared folder not reachable: ${e}`, true);
    return;
  }
  if (scan.stopped) {
    await stoppedElsewhere();
    return;
  }
  people = scan.people;
  let changed = false;
  for (const c of scan.changes) {
    if (seen.get(c.name) === c.stamp) continue;
    const data = await invoke<string>("collab_read", { name: c.name }).catch(() => null);
    if (!data) continue;
    seen.set(c.name, c.stamp);
    const who = scan.people.find((p) => c.name.includes(p.key))?.name ?? "A co-author";
    if (mergeRemote(fromBase64(data), who)) changed = true;
  }
  renderPeople();
  updateDecorations();
  if (changed) hooks.text();
}

// ---- Merging, and finding clashes ----

const blockStrings = (json: { content?: unknown[] }) => (json.content ?? []).map((b) => JSON.stringify(b));

/**
 * Merges another PC's state. A paragraph in the result that is neither my
 * version nor theirs was changed by both: it is marked as a clash.
 */
function mergeRemote(update: Uint8Array, who: string): boolean {
  if (!ydoc) return false;
  const theirDoc = new Y.Doc();
  Y.applyUpdate(theirDoc, update);
  const mine = editor.getJSON();
  // Written the way the editor writes it, so equal paragraphs compare equal.
  let theirs: { content?: unknown[] };
  try {
    theirs = editor.schema.nodeFromJSON(yXmlFragmentToProsemirrorJSON(theirDoc.getXmlFragment("prosemirror"))).toJSON();
  } catch {
    theirs = { content: [] };
  }
  theirDoc.destroy();
  applyingRemote = true;
  try {
    Y.applyUpdate(ydoc, update, REMOTE);
  } finally {
    applyingRemote = false;
  }
  const merged = editor.getJSON();
  const mineSet = new Set(blockStrings(mine));
  const theirSet = new Set(blockStrings(theirs));
  const mineBlocks = mine.content ?? [];
  const theirBlocks = theirs.content ?? [];
  blockStrings(merged).forEach((m, i) => {
    if (mineSet.has(m) || theirSet.has(m)) return;
    // Both changed this paragraph: keep both versions to choose from.
    clashes.push({ merged: m, mine: closest(mineBlocks, i, m), theirs: closest(theirBlocks, i, m), who });
  });
  return true;
}

/** The block most like `target` near position `i` (the same paragraph in another version). */
function closest(blocks: unknown[], i: number, target: string) {
  let best: unknown = blocks[i] ?? null;
  let score = -1;
  for (let j = Math.max(0, i - 6); j < Math.min(blocks.length, i + 7); j++) {
    const s = JSON.stringify(blocks[j]);
    let k = 0;
    while (k < s.length && k < target.length && s[k] === target[k]) k++;
    let t = 0;
    while (t < s.length - k && t < target.length - k && s[s.length - 1 - t] === target[target.length - 1 - t]) t++;
    if (k + t > score) {
      score = k + t;
      best = blocks[j];
    }
  }
  return best;
}

// ---- Comments, layout and references ----

function metaMaps(doc: Y.Doc) {
  return { comments: doc.getMap<string>("comments"), layout: doc.getMap<string>("layout"), refs: doc.getMap<string>("references") };
}

/** Puts the app's comments, layout and references into the shared document (only what differs). */
async function syncMetaFromApp(all = true) {
  if (!ydoc) return;
  const m = metaMaps(ydoc);
  const [comments, layout, refs, proofing] = await Promise.all([
    invoke<{ id: string }[]>("get_comments").catch(() => []),
    invoke<unknown>("get_layout").catch(() => null),
    invoke<{ key: string }[]>("own_references").catch(() => []),
    invoke<unknown>("get_proofing").catch(() => null),
  ]);
  ydoc.transact(() => {
    writeMap(m.comments, comments, (c) => c.id, all);
    if (layout) {
      const s = JSON.stringify(layout);
      if (m.layout.get("value") !== s) m.layout.set("value", s);
    }
    if (proofing) {
      const s = JSON.stringify(proofing);
      if (m.layout.get("proofing") !== s) m.layout.set("proofing", s);
    }
    writeMap(m.refs, refs, (r) => r.key, all);
  });
}

function writeMap<T>(map: Y.Map<string>, items: T[], id: (t: T) => string, removeMissing: boolean) {
  const ids = new Set<string>();
  for (const item of items) {
    const k = id(item);
    ids.add(k);
    const s = JSON.stringify(item);
    if (map.get(k) !== s) map.set(k, s);
  }
  if (removeMissing) for (const k of [...map.keys()]) if (!ids.has(k)) map.delete(k);
}

/** Puts the shared comments, layout and references into the app. */
async function applyMeta(which: { comments?: boolean; layout?: boolean; refs?: boolean } = { comments: true, layout: true, refs: true }) {
  if (!ydoc) return;
  const m = metaMaps(ydoc);
  const parse = (s: string) => {
    try {
      return JSON.parse(s);
    } catch {
      return null;
    }
  };
  if (which.comments) {
    const list = [...m.comments.values()].map(parse).filter(Boolean);
    await invoke("set_comments", { comments: list }).catch(() => {});
    await hooks.comments();
  }
  if (which.layout) {
    const v = m.layout.get("value");
    if (v) {
      await invoke("set_layout", { layout: parse(v) }).catch(() => {});
      await hooks.layout();
    }
    const p = m.layout.get("proofing");
    if (p && p !== JSON.stringify(await invoke<unknown>("get_proofing").catch(() => null))) {
      await invoke("set_proofing", { proofing: parse(p) }).catch(() => {});
      await hooks.proofing();
    }
  }
  if (which.refs) {
    const list = [...m.refs.values()].map(parse).filter(Boolean);
    await invoke("set_own_references", { refs: list }).catch(() => {});
    await hooks.references();
  }
}

function observeMeta(doc: Y.Doc) {
  const m = metaMaps(doc);
  const remote = (t: Y.Transaction) => t.origin === REMOTE;
  m.comments.observe((_e, t) => remote(t) && void applyMeta({ comments: true }));
  m.layout.observe((_e, t) => remote(t) && void applyMeta({ layout: true }));
  m.refs.observe((_e, t) => remote(t) && void applyMeta({ refs: true }));
}

/** Call after this person changed comments, the layout or references. */
export function localMetaChanged() {
  if (!started || applyingRemote) return;
  void syncMetaFromApp(true);
}

async function syncAssets() {
  if (!started) return;
  const arrived = await invoke<string[]>("collab_sync_assets").catch(() => []);
  if (arrived.length) hooks.assets(arrived);
}

/** Figures added here: copy them to the shared folder now. */
export function localAssetsChanged() {
  void syncAssets();
}

// ---- Who is here, and marks in the text ----

function renderPeople() {
  const bar = document.querySelector<HTMLElement>("#people");
  if (!bar) return;
  bar.replaceChildren();
  bar.hidden = !started;
  if (!started) return;
  const label = document.createElement("span");
  label.className = "people-label";
  label.textContent = people.length ? "Shared with" : "Shared";
  label.title = people.length
    ? "This document is shared for editing together; these co-authors have it open now"
    : "This document is shared for editing together; nobody else has it open right now";
  bar.append(label);
  for (const p of people) {
    const chip = document.createElement("span");
    chip.className = "person";
    chip.style.background = personColor(p.key);
    chip.textContent =
      p.name
        .split(/[\s._-]+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((w) => w[0]!.toUpperCase())
        .join("") || "?";
    chip.title = `${p.name}${p.where ? ` — in “${p.where}”` : ""}`;
    bar.append(chip);
  }
  if (clashes.length) {
    const b = Object.assign(document.createElement("button"), { className: "small clash-btn", textContent: `${clashes.length} to check` });
    b.title = "Paragraphs both you and a co-author changed at the same time";
    b.onclick = () => jumpToClash();
    bar.append(b);
  }
}

function makePeersPlugin() {
  return new Plugin({
    key: peersKey,
    state: {
      init: () => ({ people: [] as Person[], clashes: [] as Clash[] }),
      apply: (tr, value) => tr.getMeta(peersKey) ?? value,
    },
    props: {
      decorations(state: EditorState) {
        const v = peersKey.getState(state);
        if (!v) return null;
        const decos: Decoration[] = [];
        const tops: { pos: number; size: number; json: string }[] = [];
        state.doc.forEach((node, pos) => tops.push({ pos, size: node.nodeSize, json: "" }));
        for (const p of v.people) {
          const t = p.block != null ? tops[p.block] : undefined;
          if (!t) continue;
          decos.push(Decoration.node(t.pos, t.pos + t.size, { class: "peer-here", style: `--peer: ${personColor(p.key)}`, "data-peer": p.name }));
        }
        if (v.clashes.length) {
          const wanted = new Set(v.clashes.map((c) => c.merged));
          state.doc.forEach((node, pos) => {
            if (wanted.has(JSON.stringify(node.toJSON()))) decos.push(Decoration.node(pos, pos + node.nodeSize, { class: "clash" }));
          });
        }
        return DecorationSet.create(state.doc, decos);
      },
      handleClickOn(view, _pos, node, nodePos, event) {
        const target = event.target as HTMLElement;
        if (!target.closest(".clash")) return false;
        const json = JSON.stringify(node.toJSON());
        const clash = clashes.find((c) => c.merged === json);
        if (!clash || view.state.doc.resolve(nodePos).depth !== 0) return false;
        showClash(clash, event.clientX, event.clientY);
        return true;
      },
    },
  });
}

/** Drops clashes whose paragraph has been edited or removed since. */
function updateDecorations() {
  if (!started) return;
  const now = new Set<string>();
  editor.state.doc.forEach((n) => now.add(JSON.stringify(n.toJSON())));
  clashes = clashes.filter((c) => now.has(c.merged));
  editor.view.dispatch(editor.state.tr.setMeta(peersKey, { people, clashes }).setMeta("addToHistory", false));
  renderPeople();
}

function blockText(json: unknown): string {
  const walk = (n: { text?: string; content?: unknown[] } | null): string => (n ? (n.text ?? "") + (n.content ?? []).map((c) => walk(c as never)).join("") : "");
  return walk(json as never).trim();
}

function findBlock(json: string) {
  let found: { pos: number; size: number } | null = null;
  editor.state.doc.forEach((n, pos) => {
    if (!found && JSON.stringify(n.toJSON()) === json) found = { pos, size: n.nodeSize };
  });
  return found as { pos: number; size: number } | null;
}

function showClash(clash: Clash, x: number, y: number) {
  document.querySelectorAll(".clash-card").forEach((c) => c.remove());
  const card = document.createElement("div");
  card.className = "clash-card fmt-pop";
  const section = (title: string, text: string) => {
    const d = document.createElement("div");
    d.className = "clash-version";
    d.append(Object.assign(document.createElement("b"), { textContent: title }), Object.assign(document.createElement("p"), { textContent: text || "(empty)" }));
    return d;
  };
  card.append(
    Object.assign(document.createElement("div"), { className: "fmt-head", textContent: `You and ${clash.who} changed this paragraph at the same time.` }),
    section("Yours", blockText(clash.mine)),
    section(`${clash.who}'s`, blockText(clash.theirs)),
    section("Now (both merged)", blockText(JSON.parse(clash.merged))),
  );
  const row = document.createElement("div");
  row.className = "row-tight";
  const done = () => {
    card.remove();
    clashes = clashes.filter((c) => c !== clash);
    updateDecorations();
  };
  const use = (json: unknown) => {
    const at = findBlock(clash.merged);
    if (!at || !json) return done();
    const node = editor.schema.nodeFromJSON(json);
    editor.view.dispatch(editor.state.tr.replaceWith(at.pos, at.pos + at.size, node));
    done();
  };
  const b = (label: string, run: () => void, primary = false) => {
    const btn = Object.assign(document.createElement("button"), { className: primary ? "primary" : "", textContent: label });
    btn.onclick = run;
    row.append(btn);
  };
  b("Keep yours", () => use(clash.mine));
  b(`Use ${clash.who}'s`, () => use(clash.theirs));
  b("Keep merged", done, true);
  card.append(row);
  document.body.append(card);
  const r = card.getBoundingClientRect();
  card.style.left = `${Math.min(x, window.innerWidth - r.width - 12)}px`;
  card.style.top = `${Math.min(y + 12, window.innerHeight - r.height - 12)}px`;
  const away = (e: MouseEvent) => {
    if (!card.contains(e.target as Node)) {
      card.remove();
      document.removeEventListener("mousedown", away, true);
    }
  };
  setTimeout(() => document.addEventListener("mousedown", away, true));
}

function jumpToClash() {
  const c = clashes[0];
  if (!c) return;
  const at = findBlock(c.merged);
  if (!at) return updateDecorations();
  editor.chain().focus().setTextSelection(at.pos + 1).scrollIntoView().run();
  const dom = editor.view.nodeDOM(at.pos) as HTMLElement | null;
  const r = dom?.getBoundingClientRect();
  if (r) showClash(c, r.left + 20, r.top + 10);
}
