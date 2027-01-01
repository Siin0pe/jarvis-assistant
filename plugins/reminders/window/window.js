// The reminders' window: the upcoming reminders, one to add, and each one
// marked done or moved later. It calls only its plugin's tools, through the
// HUD (`jarvis-window.js`), and reads the list again whenever Jarvis says
// the reminders may have changed, by the window, by voice or by a ring.

import { connect, parentPort } from "./jarvis-window.js";
import { later, parseList, repeatText, whenText, words } from "./reminders.js";

/**
 * @typedef {import("./reminders.js").Reminder} Reminder
 * @typedef {import("./jarvis-window.js").Port} Port
 */

/**
 * Starts the window on `doc`, speaking to the HUD through `port`.
 * @param {Document} doc
 * @param {Port} port
 * @param {() => Date} now
 */
export function start(doc, port, now = () => new Date()) {
  const $ = (/** @type {string} */ id) => /** @type {HTMLElement} */ (doc.getElementById(id));
  const list = $("list");
  const status = $("status");
  const formStatus = $("form-status");
  const add = $("add-button");
  const what = /** @type {HTMLInputElement} */ ($("what"));
  const when = /** @type {HTMLInputElement} */ ($("when"));
  let w = words("fr");
  let greeted = false;
  /** @type {string} what went wrong with the last change, kept until the next one */
  let problem = "";
  let reading = false;
  /** whether the list changed while it was being read: it is read again */
  let stale = false;

  const jarvis = connect(port, doc, {
    onhello(hello) {
      w = words(hello.lang);
      retitle();
      if (!greeted) {
        greeted = true;
        void refresh();
      }
    },
    onchanged() {
      if (greeted) void refresh();
    },
  });

  /** Reads the list, once at a time; a change heard meanwhile reads it again. */
  async function refresh() {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    stale = false;
    if (problem === "" && list.childElementCount === 0) status.textContent = w.loading;
    const { outcome, text } = await jarvis.call("reminders.list", {}, w.list).done;
    reading = false;
    if (outcome === "done") render(parseList(text));
    else if (problem === "") status.textContent = w.failed;
    if (stale) void refresh();
  }

  /** @param {boolean} busy */
  function setBusy(busy) {
    for (const button of doc.querySelectorAll("button")) {
      if (busy) button.setAttribute("aria-disabled", "true");
      else button.removeAttribute("aria-disabled");
    }
  }

  function busy() {
    return doc.querySelector('button[aria-disabled="true"]') !== null;
  }

  /**
   * Makes one change; the list follows from Jarvis's `changed`.
   * @param {string} tool
   * @param {Record<string, unknown>} args
   * @param {string} label
   * @param {(text: string) => void} [say] where a change not made is said
   */
  async function change(tool, args, label, say = fail) {
    if (busy()) return;
    setBusy(true);
    if (problem !== "") fail("");
    formStatus.textContent = "";
    const { outcome } = await jarvis.call(tool, args, label).done;
    if (outcome === "failed" || outcome === "refused") say(w.refused);
    setBusy(false);
  }

  /**
   * @param {string} text
   * @param {string} name
   * @param {() => void} onclick
   */
  function button(text, name, onclick) {
    const element = doc.createElement("button");
    element.type = "button";
    element.className = "quiet";
    element.textContent = text;
    element.setAttribute("aria-label", name);
    element.addEventListener("click", onclick);
    return element;
  }

  /** @param {Reminder[]} reminders */
  function render(reminders) {
    list.replaceChildren(
      ...reminders.map((reminder) => {
        const item = doc.createElement("li");
        item.className = "item";
        const body = doc.createElement("div");
        const text = doc.createElement("p");
        text.className = "text";
        text.textContent = reminder.text;
        const detail = doc.createElement("p");
        detail.className = "when muted";
        detail.textContent = [whenText(reminder, w), repeatText(reminder, w)].filter(Boolean).join(" · ");
        body.append(text, detail);
        const actions = doc.createElement("div");
        actions.className = "actions";
        actions.append(
          button(w.doneButton, w.doneFor(reminder.text), () =>
            void change("reminders.done", { id: reminder.id }, w.done(reminder.text)),
          ),
          button(w.hourButton, w.hourFor(reminder.text), () =>
            void change("reminders.update", { id: reminder.id, at: later(reminder, 60, now()) }, w.later(reminder.text)),
          ),
          button(w.tomorrowButton, w.tomorrowFor(reminder.text), () =>
            void change("reminders.update", { id: reminder.id, at: later(reminder, 24 * 60, now()) }, w.later(reminder.text)),
          ),
        );
        item.append(body, actions);
        return item;
      }),
    );
    status.textContent = problem !== "" ? problem : reminders.length === 0 ? w.none : "";
  }

  /** @param {string} text */
  function fail(text) {
    problem = text;
    status.textContent = text;
  }

  function retitle() {
    doc.documentElement.lang = w.locale.slice(0, 2);
    $("what-label").textContent = w.what;
    $("when-label").textContent = w.when;
    $("add-button").textContent = w.add;
    $("list-title").textContent = w.listTitle;
    $("add-title").textContent = w.newTitle;
  }

  // A button, not a form's submit: the page's sandboxed frame allows no
  // form, and its browser drops a form's submit unheard by any script.
  function create() {
    const text = what.value.trim();
    if (text === "" || when.value === "") {
      formStatus.textContent = w.missing;
      return;
    }
    if (busy()) return;
    // The form is under the list: what it could not do is said beside it.
    void change("reminders.create", { text, at: when.value }, w.create(text), (refused) => {
      formStatus.textContent = refused;
    });
    what.value = "";
    when.value = "";
  }

  add.addEventListener("click", create);
  for (const input of [what, when]) {
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        create();
      }
    });
  }
}

// In the HUD's frame: the HUD is the parent window, the only one it speaks to.
const port = parentPort();
if (port !== null) start(document, port);
