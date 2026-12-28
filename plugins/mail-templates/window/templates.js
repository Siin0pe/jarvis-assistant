// The mail templates as the window shows them: read from
// `mail_templates.list`'s text (`server.rs`, `list`), and the words of the
// window, from the plugin's catalogues.

import { translator } from "./jarvis-texts.js";
import catalogues from "./texts.js";

/** `- « <name> » · fields: <a>, <b>` or `- « <name> » · no field`. */
const ENTRY = /^- « (.*) » · (?:fields: (.*)|no field)$/;
const SUBJECT = "  Subject: ";
const TEXT = "  Text: ";

/**
 * @typedef {{ name: string, fields: string[], subject: string, body: string }} Template
 * @typedef {(name: string) => string} Phrase
 * @typedef {{ list: string, add: Phrase, update: Phrase, remove: Phrase,
 *   name: string, subject: string, body: string, hint: string,
 *   addButton: string, saveButton: string, cancelButton: string,
 *   editButton: string, removeButton: string, confirmButton: string, keepButton: string,
 *   editFor: Phrase, removeFor: Phrase, confirmFor: Phrase, keepFor: Phrase,
 *   fields: (fields: string[]) => string, subjectLine: Phrase, listTitle: string,
 *   newTitle: string, editTitle: Phrase,
 *   none: string, loading: string, failed: string, refused: string, missing: string,
 *   lang: string }} Words
 */

/**
 * The templates of a `mail_templates.list` text, in its order; a text of
 * another shape gives none.
 * @param {string} text
 * @returns {Template[]}
 */
export function parseList(text) {
  /** @type {Template[]} */
  const templates = [];
  /** @type {Template | null} */
  let current = null;
  /** @type {"subject" | "text" | null} */
  let part = null;
  for (const line of text.split("\n")) {
    const entry = ENTRY.exec(line);
    if (entry !== null) {
      const [, name, fields] = entry;
      current = { name, fields: fields === undefined ? [] : fields.split(", "), subject: "", body: "" };
      templates.push(current);
      part = "subject";
    } else if (current === null) {
      continue;
    } else if (part === "subject" && line.startsWith(SUBJECT)) {
      current.subject = line.slice(SUBJECT.length);
      part = "text";
    } else if (part === "text" && line.startsWith(TEXT)) {
      current.body = line.slice(TEXT.length);
      part = null;
    } else if (part === null && line.startsWith("  ")) {
      current.body += `\n${line.slice(2)}`;
    }
  }
  return templates;
}

/**
 * The window's words in `lang`, from the plugin's catalogues; English for any
 * language it does not have.
 * @param {string} lang
 * @returns {Words}
 */
export function words(lang) {
  const t = translator(catalogues, lang);
  return {
    list: t("window-list"),
    add: (name) => t("window-add", { name }),
    update: (name) => t("window-update", { name }),
    remove: (name) => t("window-remove", { name }),
    name: t("window-name"),
    subject: t("window-subject"),
    body: t("window-body"),
    hint: t("window-hint"),
    addButton: t("window-add-button"),
    saveButton: t("window-save-button"),
    cancelButton: t("window-cancel-button"),
    editButton: t("window-edit-button"),
    removeButton: t("window-remove-button"),
    confirmButton: t("window-confirm-button"),
    keepButton: t("window-keep-button"),
    editFor: (name) => t("window-edit-for", { name }),
    removeFor: (name) => t("window-remove-for", { name }),
    confirmFor: (name) => t("window-confirm-for", { name }),
    keepFor: (name) => t("window-keep-for", { name }),
    fields: (/** @type {string[]} */ fields) =>
      fields.length === 0 ? t("window-no-field") : t("window-fields", { fields: fields.join(", ") }),
    subjectLine: (subject) => t("window-subject-line", { subject }),
    listTitle: t("window-list-title"),
    newTitle: t("window-new-title"),
    editTitle: (name) => t("window-edit-title", { name }),
    none: t("window-none"),
    loading: t("window-loading"),
    failed: t("window-failed"),
    refused: t("window-refused"),
    missing: t("window-missing"),
    lang: t.lang,
  };
}
