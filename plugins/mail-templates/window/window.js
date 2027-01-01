// The mail templates' window: the templates, one to add, and each one
// changed or removed after a second press. It calls only its plugin's
// tools, through the HUD (`jarvis-window.js`), and reads the list again
// whenever Jarvis says the templates may have changed, by the window or by
// voice.

import { connect, parentPort } from "./jarvis-window.js";
import { parseList, words } from "./templates.js";

/**
 * @typedef {import("./templates.js").Template} Template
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
  const save = $("save");
  const cancel = $("cancel");
  const name = /** @type {HTMLInputElement} */ ($("name"));
  const subject = /** @type {HTMLInputElement} */ ($("subject"));
  const body = /** @type {HTMLTextAreaElement} */ ($("body"));
  let w = words("fr");
  let greeted = false;
  /** @type {string} what went wrong with the last change, kept until the next one */
  let problem = "";
  let reading = false;
  /** whether the list changed while it was being read: it is read again */
  let stale = false;
  /** @type {Template[]} the templates last read */
  let templates = [];
  /** @type {string | null} the name of the template the editor changes; `null` adds one */
  let editing = null;
  /** @type {string | null} the template whose removal waits for its second press */
  let removing = null;
  /** @type {HTMLElement | null} its « Garder », which takes the focus */
  let keep = null;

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

  /** Reads the list, once at a time; a change heard meanwhile reads it again. */
  async function refresh() {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    stale = false;
    if (problem === "" && templates.length === 0) status.textContent = w.loading;
    const { outcome, text } = await jarvis.call("mail_templates.list", {}, w.list).done;
    reading = false;
    if (outcome === "done") {
      templates = parseList(text);
      render();
    } else if (problem === "") status.textContent = w.failed;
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
   * @returns {Promise<boolean>} whether it was done
   */
  async function change(tool, args, label) {
    setBusy(true);
    problem = "";
    status.textContent = "";
    const { outcome } = await jarvis.call(tool, args, label).done;
    if (outcome === "failed" || outcome === "refused") fail(w.refused);
    setBusy(false);
    return outcome === "done";
  }

  /**
   * @param {string} text
   * @param {string} label
   * @param {() => void} onclick
   * @param {string} [kind]
   */
  function button(text, label, onclick, kind) {
    const element = doc.createElement("button");
    element.type = "button";
    element.textContent = text;
    element.setAttribute("aria-label", label);
    element.className = kind === undefined ? "quiet" : `quiet ${kind}`;
    element.addEventListener("click", onclick);
    return element;
  }

  function render() {
    keep = null;
    list.replaceChildren(
      ...templates.map((template) => {
        const item = doc.createElement("li");
        item.className = "item";
        const text = doc.createElement("div");
        const title = doc.createElement("p");
        title.className = "text";
        title.textContent = template.name;
        text.append(title);
        if (template.subject !== "") {
          const line = doc.createElement("p");
          line.className = "subject muted text";
          line.textContent = w.subjectLine(template.subject);
          text.append(line);
        }
        const fields = doc.createElement("p");
        fields.className = "fields muted";
        fields.textContent = w.fields(template.fields);
        text.append(fields);
        const actions = doc.createElement("div");
        actions.className = "actions";
        if (removing === template.name) {
          keep = button(w.keepButton, w.keepFor(template.name), () => {
            removing = null;
            render();
          });
          actions.append(button(w.confirmButton, w.confirmFor(template.name), () => void remove(template), "danger"), keep);
        } else {
          actions.append(
            button(w.editButton, w.editFor(template.name), () => edit(template)),
            button(w.removeButton, w.removeFor(template.name), () => {
              if (busy()) return;
              removing = template.name;
              render();
              keep?.focus();
            }),
          );
        }
        item.append(text, actions);
        return item;
      }),
    );
    status.textContent = problem !== "" ? problem : templates.length === 0 && !reading ? w.none : "";
  }

  /** @param {string} text */
  function fail(text) {
    problem = text;
    status.textContent = text;
  }

  /** @param {Template} template */
  function edit(template) {
    if (busy()) return;
    editing = template.name;
    removing = null;
    name.value = template.name;
    subject.value = template.subject;
    body.value = template.body;
    retitle();
    render();
    name.focus();
  }

  /** Back to adding a template, the editor empty. */
  function reset() {
    editing = null;
    name.value = "";
    subject.value = "";
    body.value = "";
    retitle();
  }

  /** @param {Template} template */
  async function remove(template) {
    if (busy()) return;
    removing = null;
    if (editing === template.name) reset();
    render();
    await change("mail_templates.remove", { name: template.name }, w.remove(template.name));
  }

  function retitle() {
    doc.documentElement.lang = w.lang;
    $("name-label").textContent = w.name;
    $("subject-label").textContent = w.subject;
    $("body-label").textContent = w.body;
    $("hint").textContent = w.hint;
    $("editor-title").textContent = editing === null ? w.newTitle : w.editTitle(editing);
    save.textContent = editing === null ? w.addButton : w.saveButton;
    cancel.textContent = w.cancelButton;
    cancel.hidden = editing === null;
    $("list-title").textContent = w.listTitle;
  }

  // A button, not a form's submit: the page's sandboxed frame allows no
  // form, and its browser drops a form's submit unheard by any script.
  async function submit() {
    const named = name.value.trim();
    if (named === "" || body.value.trim() === "") {
      status.textContent = w.missing;
      return;
    }
    if (busy()) return;
    const was = editing;
    const args =
      was === null
        ? { name: named, subject: subject.value.trim(), body: body.value }
        : { name: was, ...(named === was ? {} : { newName: named }), subject: subject.value.trim(), body: body.value };
    const done =
      was === null
        ? await change("mail_templates.add", args, w.add(named))
        : await change("mail_templates.update", args, w.update(was));
    // A refused change keeps what the user wrote, to correct it.
    if (done) reset();
  }

  save.addEventListener("click", () => void submit());
  cancel.addEventListener("click", () => {
    reset();
    render();
  });
  for (const input of [name, subject]) {
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        void submit();
      }
    });
  }
  // In the text, Enter starts a line; Ctrl + Enter keeps the template.
  body.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      void submit();
    }
  });
}

// In the HUD's frame: the HUD is the parent window, the only one it speaks to.
const port = parentPort();
if (port !== null) start(document, port);
