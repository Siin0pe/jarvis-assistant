// The files' window: the last changes Jarvis made to the user's files, read
// from the plugin's journal (`files.recent`), and the way to the settings of
// the folders it may reach. It calls only its plugin's tool, through the HUD
// (`jarvis-window.js`), and reads the journal again whenever Jarvis says the
// files may have changed, by voice included.

import { connect, parentPort } from "./jarvis-window.js";
import { describe, parseRecent, words } from "./recent.js";

/**
 * @typedef {import("./recent.js").Change} Change
 * @typedef {import("./jarvis-window.js").Port} Port
 */

/**
 * Starts the window on `doc`, speaking to the HUD through `port`.
 * @param {Document} doc
 * @param {Port} port
 */
export function start(doc, port) {
  const $ = (/** @type {string} */ id) => /** @type {HTMLElement} */ (doc.getElementById(id));
  const main = /** @type {HTMLElement} */ (doc.querySelector("main"));
  const list = $("list");
  const status = $("status");
  const folders = $("folders");
  let w = words("fr");
  let greeted = false;
  let reading = false;
  /** whether the journal changed while it was read: it is read again */
  let stale = false;
  /** @type {Change[] | null} the changes last read; `null` before the first read or after a failure */
  let changes = null;
  let failed = false;

  const jarvis = connect(port, doc, {
    onhello(hello) {
      w = words(hello.lang);
      retitle();
      if (greeted) render();
      else {
        greeted = true;
        void refresh();
      }
    },
    onchanged() {
      if (greeted) void refresh();
    },
  });

  folders.addEventListener("click", () => jarvis.open("privacy"));

  /** Reads the journal, once at a time; a change heard meanwhile reads it again. */
  async function refresh() {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    stale = false;
    if (changes === null) status.textContent = w.loading;
    const { outcome, text } = await jarvis.call("files.recent", {}, w.read).done;
    reading = false;
    failed = outcome !== "done";
    if (!failed) changes = parseRecent(text);
    main.removeAttribute("aria-busy");
    render();
    if (stale) void refresh();
  }

  function retitle() {
    doc.documentElement.lang = w.lang;
    doc.title = w.title;
    $("list-title").textContent = w.listTitle;
    $("folders-title").textContent = w.foldersTitle;
    $("folders-text").textContent = w.foldersText;
    folders.textContent = w.folders;
  }

  function render() {
    if (failed) status.textContent = w.failed;
    else if (changes !== null && changes.length === 0) status.textContent = w.empty;
    else if (changes !== null) status.textContent = "";
    list.replaceChildren(
      ...(changes ?? []).map((change) => {
        const { what, where } = describe(change, w);
        const item = doc.createElement("li");
        item.className = "change";
        const first = doc.createElement("span");
        first.className = "what";
        first.textContent = what;
        const second = doc.createElement("span");
        second.className = "where muted";
        second.textContent = where;
        item.append(first, second);
        return item;
      }),
    );
  }
}

const port = parentPort();
if (port !== null) start(document, port);
