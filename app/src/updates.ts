// Automatic updates for the installed app (M7). New versions are published
// to the releases of the Scrift repository; each is signed, and Scrift
// installs only updates signed with its own key.
//
// On start Scrift looks for a new version (at most every few hours) and
// offers it in a bar; nothing is installed without a click. File → About
// shows the version and checks at once.
//
// The version from the Microsoft Store is updated by the Store, so there
// Scrift never looks for updates itself.

import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { licencesDialog } from "./licences";

const LAST_CHECK = "scrift-update-checked";
const EVERY_MS = 6 * 60 * 60 * 1000;

type Hooks = {
  /** Saves the open document before the app closes for the update. */
  saveAll: () => Promise<void>;
  status: (text: string, error?: boolean) => void;
};

let hooks: Hooks;
let pending: Update | null = null;

/** Installed from the Microsoft Store. */
const fromStore = () => invoke<boolean>("from_store").catch(() => false);

export function setupUpdates(h: Hooks) {
  hooks = h;
  // Developer runs (npm run tauri dev) have nothing to update.
  if (import.meta.env.DEV) return;
  let last = 0;
  try {
    last = Number(localStorage.getItem(LAST_CHECK)) || 0;
  } catch {
    /* no storage */
  }
  if (Date.now() - last > EVERY_MS) window.setTimeout(() => void checkForUpdate(false), 8000);
}

/** Looks for a new version; `manual` reports "up to date" and errors too. */
export async function checkForUpdate(manual: boolean): Promise<string> {
  if (import.meta.env.DEV) return "Updates are only for the installed app.";
  if (await fromStore()) return "The Microsoft Store updates Scrift.";
  try {
    const update = await check();
    try {
      localStorage.setItem(LAST_CHECK, String(Date.now()));
    } catch {
      /* no storage */
    }
    if (!update) return "Scrift is up to date.";
    pending = update;
    showBar(update);
    return `Scrift ${update.version} is available.`;
  } catch (e) {
    const msg = `Could not look for updates: ${e}`;
    if (manual) hooks.status(msg, true);
    return msg;
  }
}

export async function appVersion() {
  return getVersion().catch(() => "");
}

/** Downloads and installs an update, then restarts. `report` shows progress. */
async function install(update: Update, report: (text: string) => void) {
  await hooks.saveAll();
  let total = 0;
  let got = 0;
  await update.downloadAndInstall((ev) => {
    if (ev.event === "Started") total = ev.data.contentLength ?? 0;
    if (ev.event === "Progress") {
      got += ev.data.chunkLength;
      report(total ? `Downloading Scrift ${update.version}… ${Math.round((got / total) * 100)}%` : `Downloading Scrift ${update.version}…`);
    }
    if (ev.event === "Finished") report("Installing…");
  });
  // On Windows the installer closes Scrift itself; elsewhere restart.
  await relaunch();
}

function showBar(update: Update) {
  document.querySelector(".update-bar")?.remove();
  const bar = document.createElement("div");
  bar.className = "update-bar";
  bar.setAttribute("role", "status");
  const text = document.createElement("span");
  text.textContent = `Scrift ${update.version} is available.`;
  const notes = (update.body ?? "").trim();
  if (notes) text.title = notes;
  const installBtn = Object.assign(document.createElement("button"), { className: "primary small", textContent: "Install and restart" });
  const later = Object.assign(document.createElement("button"), { className: "small", textContent: "Later" });
  later.onclick = () => bar.remove();
  installBtn.onclick = async () => {
    installBtn.disabled = later.disabled = true;
    try {
      await install(update, (t) => (text.textContent = t));
    } catch (e) {
      text.textContent = `The update failed: ${e}`;
      installBtn.disabled = later.disabled = false;
    }
  };
  bar.append(text, installBtn, later);
  document.body.append(bar);
}

/** File → About & updates: the version, a check for updates with a clear
 * answer, and links to the project. It checks at once when opened. */
export async function aboutDialog() {
  document.querySelector(".about-backdrop")?.remove();
  const backdrop = document.createElement("div");
  backdrop.className = "modal-backdrop about-backdrop";
  const box = document.createElement("div");
  box.className = "modal about";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-label", "About Scrift");
  backdrop.append(box);
  const close = () => backdrop.remove();
  backdrop.addEventListener("mousedown", (e) => e.target === backdrop && close());
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());

  const [version, store] = await Promise.all([appVersion(), fromStore()]);
  const el = <K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}) =>
    Object.assign(document.createElement(tag), props);
  const logo = Object.assign(document.createElement("img"), { className: "about-logo", src: "/logo.svg", alt: "" });
  const name = el("div", { className: "about-name", textContent: "Scrift" });
  const ver = el("div", { className: "about-version", textContent: version ? `Version ${version}` : "Version unknown" });
  const lead = el("p", { className: "about-lead", textContent: "Write like in Word, publish like in LaTeX." });
  const legal = el("p", {
    className: "modal-note",
    textContent: "Free software under the GNU General Public License v3.0. Typesetting by Typst; fonts under the SIL Open Font License.",
  });

  const updateBox = el("div", { className: "about-update" });
  const status = el("span", { className: "about-status" });
  const checkBtn = el("button", { textContent: "Check for updates" });
  const installBtn = el("button", { className: "primary", textContent: "Install and restart", hidden: true });
  updateBox.append(status, checkBtn, installBtn);

  const lookNow = async () => {
    checkBtn.disabled = true;
    installBtn.hidden = true;
    status.className = "about-status";
    if (import.meta.env.DEV) {
      status.textContent = "Updates are only for the installed app (this is a development build).";
      checkBtn.disabled = false;
      return;
    }
    status.textContent = "Looking for a new version…";
    try {
      const update = await check();
      if (update) {
        pending = update;
        status.textContent = `Scrift ${update.version} is available.`;
        status.classList.add("new");
        installBtn.hidden = false;
      } else {
        status.textContent = "Scrift is up to date.";
        status.classList.add("ok");
      }
    } catch (e) {
      status.textContent = `Could not look for updates: ${friendly(e)}`;
      status.classList.add("error");
    } finally {
      checkBtn.disabled = false;
    }
  };
  checkBtn.onclick = () => void lookNow();
  installBtn.onclick = async () => {
    if (!pending) return;
    installBtn.disabled = checkBtn.disabled = true;
    try {
      await install(pending, (t) => (status.textContent = t));
    } catch (e) {
      status.textContent = `The update failed: ${e}`;
      status.className = "about-status error";
      installBtn.disabled = checkBtn.disabled = false;
    }
  };

  const links = el("div", { className: "about-links" });
  for (const [label, page] of [
    ["Website", "home"],
    ["All versions", "releases"],
    ["Report a problem", "issues"],
    ["Privacy", "privacy"],
  ]) {
    const b = el("button", { className: "link-btn", textContent: label });
    b.onclick = () => void invoke("open_project_page", { page }).catch((e) => (status.textContent = String(e)));
    links.append(b);
  }
  const licences = el("button", { className: "link-btn", textContent: "Third-party licences" });
  licences.onclick = () => {
    close();
    void licencesDialog();
  };
  links.append(licences);
  const ok = el("button", { textContent: "Close" });
  ok.onclick = close;
  const foot = el("div", { className: "modal-foot" });
  foot.append(links, ok);

  const top = el("div", { className: "about-top" });
  const titles = el("div");
  titles.append(name, ver);
  top.append(logo, titles);
  box.append(top, lead, updateBox, legal, foot);
  document.body.append(backdrop);
  ok.focus();
  if (store) {
    status.textContent = "Installed from the Microsoft Store, which also updates it.";
    checkBtn.textContent = "Open the Store's updates";
    checkBtn.onclick = () => void invoke("open_project_page", { page: "store" }).catch((e) => (status.textContent = String(e)));
  } else void lookNow();
}

/** A readable reason why the update check failed. */
function friendly(e: unknown): string {
  const s = String(e);
  if (/404|not found/i.test(s)) return "no published version was found yet.";
  if (/network|dns|connect|offline|timed? ?out/i.test(s)) return "no connection to the internet.";
  return s;
}

/** The update found by the last check, if any (for File → About). */
export function pendingUpdate() {
  return pending;
}
