// The notes as the window shows them: read from the texts of `notes.list`
// and `notes.read` (`server.rs`, `note.rs`), and the words of the window, from
// the plugin's catalogues.

import { translator } from "./jarvis-texts.js";
import catalogues from "./texts.js";

/** `- n1: « <start of the text> » (<date>)`. */
const ENTRY = /^- (n\d+): « (.*) » \((\d{4}-\d{2}-\d{2})\)$/;
const WHOLE = /^Note n\d+, noted on \d{4}-\d{2}-\d{2}:$/;
/** A listing cut to its newest notes. */
const CUT = /; only the (\d+) newest are listed:/;
const NO_NOTE = "The user has no note.";

/**
 * @typedef {{ id: string, extract: string, date: string }} Note
 * @typedef {{ notes: Note[], none: boolean, cut: number | null }} Listing
 * @typedef {(text: string) => string} Phrase
 * @typedef {{ lang: string, locale: string, list: string, search: string, read: string,
 *   add: Phrase, update: Phrase, remove: Phrase,
 *   newTitle: string, editTitle: string, body: string, searchLabel: string, listTitle: string,
 *   addButton: string, saveButton: string, cancelButton: string,
 *   editButton: string, removeButton: string, confirmButton: string, keepButton: string,
 *   editFor: Phrase, removeFor: Phrase, confirmFor: Phrase, keepFor: Phrase, question: string,
 *   removing: string,
 *   none: string, noMatch: string, loading: string, failed: string, unread: string,
 *   refused: string, missing: string, unsaved: string,
 *   moved: string, reloaded: string, cut: (count: number) => string }} Words
 */

/**
 * A `notes.list` text, its notes in its order.
 * @param {string} text
 * @returns {Listing}
 */
export function parseList(text) {
  const lines = text.split("\n");
  const notes = lines.flatMap((line) => {
    const entry = ENTRY.exec(line);
    return entry === null ? [] : [{ id: entry[1], extract: entry[2], date: entry[3] }];
  });
  const cut = CUT.exec(lines[0]);
  return { notes, none: text === NO_NOTE, cut: cut === null ? null : Number(cut[1]) };
}

/**
 * The whole text of a `notes.read` answer, `null` for a text of another shape.
 * @param {string} text
 * @returns {string | null}
 */
export function parseNote(text) {
  const [head, ...lines] = text.split("\n");
  return WHOLE.test(head) ? lines.map((line) => line.slice(2)).join("\n") : null;
}

/**
 * The start of `text` on one line, short enough for a call's label, which the
 * HUD bounds at 120 UTF-16 units (`host.ts`): an emoji takes two.
 * @param {string} text
 */
export function short(text) {
  const letters = [...text.trim().replace(/\s+/g, " ")];
  return letters.length <= 40 ? letters.join("") : `${letters.slice(0, 40).join("")}…`;
}

/**
 * The day of `date` (`2026-12-24`), as `locale` writes it.
 * @param {string} date
 * @param {string} locale
 */
export function dayText(date, locale) {
  return new Intl.DateTimeFormat(locale, { dateStyle: "long", timeZone: "UTC" }).format(new Date(`${date}T00:00:00Z`));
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
    lang: t.lang,
    locale: t("window-locale"),
    list: t("window-list"),
    search: t("window-search"),
    read: t("window-read"),
    add: (text) => t("window-add", { text }),
    update: (text) => t("window-update", { text }),
    remove: (text) => t("window-remove", { text }),
    newTitle: t("window-new-title"),
    editTitle: t("window-edit-title"),
    body: t("window-body"),
    searchLabel: t("window-search-label"),
    listTitle: t("window-list-title"),
    addButton: t("window-add-button"),
    saveButton: t("window-save-button"),
    cancelButton: t("window-cancel-button"),
    editButton: t("window-edit-button"),
    removeButton: t("window-remove-button"),
    confirmButton: t("window-confirm-button"),
    keepButton: t("window-keep-button"),
    editFor: (text) => t("window-edit-for", { text }),
    removeFor: (text) => t("window-remove-for", { text }),
    confirmFor: (text) => t("window-confirm-for", { text }),
    keepFor: (text) => t("window-keep-for", { text }),
    question: t("window-question"),
    removing: t("window-removing"),
    none: t("window-none"),
    noMatch: t("window-no-match"),
    loading: t("window-loading"),
    failed: t("window-failed"),
    unread: t("window-unread"),
    refused: t("window-refused"),
    missing: t("window-missing"),
    unsaved: t("window-unsaved"),
    moved: t("window-moved"),
    reloaded: t("window-reloaded"),
    cut: (count) => t("window-cut", { count }),
  };
}
