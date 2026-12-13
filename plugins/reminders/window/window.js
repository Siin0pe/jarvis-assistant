// The reminders' window: the upcoming reminders, one to add, and each one
// marked done or moved later. It runs only its plugin's tools, through the
// HUD (`tool.run`), and reads their results from the events the HUD
// forwards; it reaches nothing else.

import { later, parseList, repeatText, whenText, words } from "./reminders.js";

/**
 * @typedef {import("./reminders.js").Reminder} Reminder
 * @typedef {{ post: (message: unknown) => void,
 *   listen: (onmessage: (data: any) => void) => void }} Port
 * @typedef {{ outcome: string, content: Array<{ type: string, text?: string }> }} Result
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
  const form = /** @type {HTMLFormElement} */ ($("add"));
  const what = /** @type {HTMLInputElement} */ ($("what"));
  const when = /** @type {HTMLInputElement} */ ($("when"));
  let w = words("fr");
  let greeted = false;
  let nextRequest = 1;
  /** @type {Map<number, string>} what each request asked: `list` or a change */
  const requests = new Map();
  /** @type {Map<string, string>} the same, by the turn the core started */
  const turns = new Map();

  /**
   * @param {string} tool
   * @param {Record<string, unknown>} args
   * @param {string} label
   * @param {string} kind
   */
  function run(tool, args, label, kind) {
    const requestId = nextRequest++;
    requests.set(requestId, kind);
    port.post({ type: "tool.run", requestId, tool, arguments: args, label });
  }

  function refresh() {
    status.textContent = w.loading;
    run("reminders.list", {}, w.list, "list");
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
   * @param {string} tool
   * @param {Record<string, unknown>} args
   * @param {string} label
   */
  function change(tool, args, label) {
    if (busy()) return;
    setBusy(true);
    run(tool, args, label, "change");
  }

  /**
   * @param {string} text
   * @param {string} name
   * @param {() => void} onclick
   */
  function button(text, name, onclick) {
    const element = doc.createElement("button");
    element.type = "button";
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
        detail.className = "when";
        detail.textContent = [whenText(reminder, w), repeatText(reminder, w)].filter(Boolean).join(" · ");
        body.append(text, detail);
        const actions = doc.createElement("div");
        actions.className = "actions";
        actions.append(
          button(w.doneButton, w.doneFor(reminder.text), () =>
            change("reminders.done", { id: reminder.id }, w.done(reminder.text)),
          ),
          button(w.hourButton, w.hourFor(reminder.text), () =>
            change("reminders.update", { id: reminder.id, at: later(reminder, 60, now()) }, w.later(reminder.text)),
          ),
          button(w.tomorrowButton, w.tomorrowFor(reminder.text), () =>
            change("reminders.update", { id: reminder.id, at: later(reminder, 24 * 60, now()) }, w.later(reminder.text)),
          ),
        );
        item.append(body, actions);
        return item;
      }),
    );
    status.textContent = reminders.length === 0 ? w.none : "";
  }

  function retitle() {
    doc.documentElement.lang = w.locale.slice(0, 2);
    $("what-label").textContent = w.what;
    $("when-label").textContent = w.when;
    $("add-button").textContent = w.add;
    $("list-title").textContent = w.listTitle;
  }

  /**
   * @param {string} kind
   * @param {Result} result
   */
  function onresult(kind, result) {
    const text = result.content.find((part) => part.type === "text")?.text ?? "";
    if (kind === "list") {
      if (result.outcome === "done") render(parseList(text));
      else status.textContent = w.failed;
    } else if (result.outcome !== "done") {
      status.textContent = w.refused;
    }
  }

  port.listen((data) => {
    if (typeof data !== "object" || data === null) return;
    if (data.type === "jarvis.hello") {
      for (const [token, value] of Object.entries(data.theme ?? {})) {
        if (token.startsWith("--")) doc.documentElement.style.setProperty(token, String(value));
      }
      w = words(data.lang);
      retitle();
      if (!greeted) {
        greeted = true;
        refresh();
      }
    } else if (data.type === "jarvis.outcome") {
      const kind = requests.get(data.requestId);
      requests.delete(data.requestId);
      if (kind === undefined) return;
      if (data.outcome?.status === "turn_started") {
        turns.set(data.outcome.turnId, kind);
        return;
      }
      if (kind === "list") status.textContent = w.failed;
      else {
        status.textContent = w.refused;
        setBusy(false);
      }
    } else if (data.type === "jarvis.event") {
      const kind = turns.get(data.event.turnId);
      if (kind === undefined) return;
      const event = data.event.event;
      if (event.type === "tool.result") onresult(kind, event.result);
      if (event.type === "turn.ended") {
        turns.delete(data.event.turnId);
        if (kind === "change") {
          setBusy(false);
          refresh();
        }
      }
    }
  });

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const text = what.value.trim();
    if (text === "" || when.value === "") return;
    change("reminders.create", { text, at: when.value }, w.create(text));
    form.reset();
  });
}

// In the HUD's frame: the HUD is the parent window, the only one it speaks to.
if (typeof window !== "undefined" && window.parent !== window) {
  start(document, {
    post: (message) => window.parent.postMessage(message, "*"),
    listen: (onmessage) =>
      window.addEventListener("message", (event) => {
        if (event.source === window.parent) onmessage(event.data);
      }),
  });
}
