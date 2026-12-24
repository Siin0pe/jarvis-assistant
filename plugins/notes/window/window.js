// The notes' window: a note to add, a search, and each note found, changed
// or removed after a second press. It calls only its plugin's tools, through
// the HUD (`jarvis-window.js`), and reads the list again whenever Jarvis says
// the notes may have changed, by the window or by voice. A new reading keeps
// the search, the text being written and the focus.

import { connect, parentPort } from "./jarvis-window.js";
import { dayText, parseList, parseNote, short, words } from "./notes.js";

/**
 * @typedef {import("./notes.js").Note} Note
 * @typedef {import("./jarvis-window.js").Port} Port
 */

/**
 * Starts the window on `doc`, speaking to the HUD through `port`.
 * @param {Document} doc
 * @param {Port} port
 */
export function start(doc, port) {
  const $ = (/** @type {string} */ id) => /** @type {HTMLElement} */ (doc.getElementById(id));
  const list = $("list");
  const status = $("status");
  const more = $("more");
  const save = $("save");
  const cancel = $("cancel");
  const body = /** @type {HTMLTextAreaElement} */ ($("body"));
  const search = /** @type {HTMLInputElement} */ ($("search"));
  let w = words("fr");
  let greeted = false;
  /** @type {import("./notes.js").Listing | null} the last listing read */
  let listing = null;
  let failed = false;
  /** @type {string} what went wrong with the last action, kept until the next one */
  let problem = "";
  let reading = false;
  /** whether the list or the search changed while it was being read: it is read again */
  let stale = false;
  let busy = false;
  /** @type {string | null} the id of the note the editor changes; `null` adds one */
  let editing = null;
  /** the text of the note being changed, as it was read */
  let original = "";
  /** the note being added, set aside while the editor changes another */
  let draft = "";
  /** @type {string | null} the id of the note whose removal waits for its second press */
  let removing = null;
  /** @type {{ id: string, index: number } | null} a removal whose focus is still to give back */
  let landing = null;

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

  /** Reads the list for the search typed, once at a time. */
  async function refresh() {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    if (listing === null) status.textContent = w.loading;
    do {
      stale = false;
      const query = search.value.trim();
      const { outcome, text } = await jarvis.call(
        "notes.list",
        query === "" ? {} : { query },
        query === "" ? w.list : w.search,
      ).done;
      failed = outcome !== "done";
      if (!failed) listing = parseList(text);
    } while (stale);
    reading = false;
    render();
  }

  /** @param {boolean} value */
  function setBusy(value) {
    busy = value;
    for (const button of doc.querySelectorAll("button")) mark(button);
  }

  /** @param {HTMLElement} button */
  function mark(button) {
    if (busy) button.setAttribute("aria-disabled", "true");
    else button.removeAttribute("aria-disabled");
  }

  /**
   * Makes one change; the list follows from Jarvis's `changed`.
   * @param {string} tool
   * @param {Record<string, unknown>} args
   * @param {string} label
   * @returns {Promise<boolean>} whether it was done
   */
  async function change(tool, args, label) {
    setBusy(true);
    say("");
    const { outcome } = await jarvis.call(tool, args, label).done;
    if (outcome === "failed" || outcome === "refused") say(w.refused);
    setBusy(false);
    return outcome === "done";
  }

  /** @param {string} text */
  function say(text) {
    problem = text;
    showStatus();
  }

  function showStatus() {
    let text = problem;
    if (text === "" && failed) text = w.failed;
    else if (text === "" && listing !== null && listing.notes.length === 0) {
      text = listing.none ? w.none : w.noMatch;
    }
    status.textContent = text;
  }

  /**
   * @param {string} action
   * @param {string} text
   * @param {string} label
   * @param {() => void} onclick
   * @param {string} [kind]
   */
  function button(action, text, label, onclick, kind) {
    const element = doc.createElement("button");
    element.type = "button";
    element.dataset.action = action;
    element.textContent = text;
    element.setAttribute("aria-label", label);
    if (kind !== undefined) element.className = kind;
    mark(element);
    element.addEventListener("click", () => {
      if (!busy) onclick();
    });
    return element;
  }

  /**
   * @param {string} className
   * @param {string} text
   */
  function line(className, text) {
    const element = doc.createElement("p");
    element.className = className;
    element.textContent = text;
    return element;
  }

  /** @param {Note} note */
  function item(note) {
    const element = doc.createElement("li");
    element.className = "item";
    element.dataset.id = note.id;
    const text = doc.createElement("div");
    text.append(line("text", note.extract), line("date muted", dayText(note.date, w.locale)));
    // Jarvis's card names no note removed from here: the list marks it.
    if (landing?.id === note.id) text.append(line("question", w.removing));
    const actions = doc.createElement("div");
    actions.className = "actions";
    if (removing === note.id) {
      text.append(line("question", w.question));
      actions.append(
        button("confirm", w.confirmButton, w.confirmFor(note.extract), () => void remove(note), "danger"),
        button("keep", w.keepButton, w.keepFor(note.extract), () => {
          removing = null;
          render();
          focusIn(note.id, "remove");
        }),
      );
    } else {
      actions.append(
        button("edit", w.editButton, w.editFor(note.extract), () => void edit(note)),
        button("remove", w.removeButton, w.removeFor(note.extract), () => {
          removing = note.id;
          render();
          focusIn(note.id, "keep");
        }),
      );
    }
    element.append(text, actions);
    return element;
  }

  /**
   * Focuses the button `action` of the note `id`.
   * @param {string} id
   * @param {string} action
   */
  function focusIn(id, action) {
    const button = list.querySelector(`li[data-id="${id}"] button[data-action="${action}"]`);
    /** @type {HTMLElement | null} */ (button)?.focus();
  }

  /**
   * Focuses the first button of the note now at `index`, else the search.
   * @param {number} index
   */
  function focusAt(index) {
    const items = list.querySelectorAll("li");
    const next = items[Math.min(index, items.length - 1)]?.querySelector("button");
    (next ?? search).focus();
  }

  /** Draws the list again, the focus staying where it was. */
  function render() {
    const active = /** @type {HTMLElement | null} */ (doc.activeElement);
    const at = active !== null && list.contains(active) ? active.closest("li") : null;
    const held =
      at === null
        ? null
        : { id: at.dataset.id ?? "", action: active?.dataset.action ?? "", index: [...list.children].indexOf(at) };
    const notes = listing?.notes ?? [];
    list.replaceChildren(...notes.map(item));
    const cut = listing?.cut ?? null;
    more.hidden = cut === null;
    more.textContent = cut === null ? "" : w.cut(cut);
    showStatus();
    const landed = landing !== null && !notes.some((note) => note.id === landing?.id);
    // Only a focus the removed note held, or one Jarvis's card took, moves.
    const lost = active === null || active === doc.body;
    if (landed && (held !== null ? held.id === landing?.id : lost)) {
      focusAt(landing?.index ?? 0);
    } else if (held !== null) {
      if (notes.some((note) => note.id === held.id)) focusIn(held.id, held.action);
      else focusAt(held.index);
    }
    if (landed) landing = null;
  }

  /** Back to adding a note, with what was being added. */
  function reset() {
    editing = null;
    body.value = draft;
    draft = "";
    retitle();
  }

  /**
   * The whole text of the note `id`, as the textarea keeps it, line ends
   * included; `null` when it cannot be read, and the window says so.
   * @param {string} id
   */
  async function read(id) {
    setBusy(true);
    say("");
    const { outcome, text } = await jarvis.call("notes.read", { id }, w.read).done;
    setBusy(false);
    const whole = outcome === "done" ? parseNote(text) : null;
    if (whole === null) say(w.unread);
    return whole === null ? null : whole.replace(/\r\n?/g, "\n");
  }

  /**
   * Whether words not saved yet keep the editor from the note `id`: they are
   * never replaced.
   * @param {string} id
   */
  function keepsWords(id) {
    if (editing === null || body.value === original) return false;
    if (editing !== id) say(w.unsaved);
    body.focus();
    return true;
  }

  /** @param {Note} note */
  async function edit(note) {
    if (keepsWords(note.id)) return;
    const whole = await read(note.id);
    // Asked again: words may have been typed while the note was read.
    if (whole === null || keepsWords(note.id)) return;
    if (editing === null) draft = body.value;
    editing = note.id;
    removing = null;
    body.value = whole;
    original = whole;
    retitle();
    render();
    body.focus();
  }

  /** @param {Note} note */
  async function remove(note) {
    const index = listing?.notes.findIndex((other) => other.id === note.id) ?? 0;
    removing = null;
    landing = { id: note.id, index };
    render();
    focusIn(note.id, "remove");
    if (await change("notes.remove", { id: note.id }, w.remove(short(note.extract)))) {
      if (editing === note.id) reset();
    } else {
      landing = null;
      render();
      if (doc.activeElement === doc.body) focusIn(note.id, "remove");
    }
  }

  function retitle() {
    doc.documentElement.lang = w.lang;
    $("body-label").textContent = w.body;
    $("search-label").textContent = w.searchLabel;
    $("list-title").textContent = w.listTitle;
    $("editor-title").textContent = editing === null ? w.newTitle : w.editTitle;
    save.textContent = editing === null ? w.addButton : w.saveButton;
    cancel.textContent = w.cancelButton;
    cancel.hidden = editing === null;
  }

  // A button, not a form's submit: the page's sandboxed frame allows no
  // form, and its browser drops a form's submit unheard by any script.
  async function submit() {
    if (busy) return;
    const sent = body.value;
    if (sent.trim() === "") {
      say(w.missing);
      return;
    }
    const was = editing;
    if (was !== null) {
      const current = await read(was);
      if (current === null) return;
      // Changed since it was opened, by voice: nothing is replaced unseen.
      if (current !== original) {
        const untouched = body.value === original;
        if (untouched) body.value = current;
        original = current;
        say(untouched ? w.reloaded : w.moved);
        return;
      }
    }
    const done =
      was === null
        ? await change("notes.add", { text: sent }, w.add(short(sent)))
        : await change("notes.update", { id: was, text: sent }, w.update(short(sent)));
    // A refused change, or words typed since, stay in the editor.
    if (!done || editing !== was) return;
    if (body.value === sent) reset();
    // What the note now holds, as the plugin keeps it: trimmed.
    else if (was !== null) original = sent.trim();
  }

  save.addEventListener("click", () => void submit());
  cancel.addEventListener("click", () => {
    if (busy) return;
    reset();
    say("");
    body.focus();
  });
  // In the text, Enter starts a line; Ctrl + Enter keeps the note.
  body.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void submit();
    }
  });
  search.addEventListener("input", () => {
    if (!greeted) return;
    problem = "";
    void refresh();
  });
}

// In the HUD's frame: the HUD is the parent window, the only one it speaks to.
const port = parentPort();
if (port !== null) start(document, port);
