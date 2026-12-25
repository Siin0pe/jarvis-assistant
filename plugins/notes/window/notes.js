// The notes as the window shows them: read from the texts of `notes.list`
// and `notes.read` (`server.rs`, `note.rs`), and the words of the window in
// French and in English.

/** `- n1: « <start of the text> » (<date>)`. */
const ENTRY = /^- (n\d+): « (.*) » \((\d{4}-\d{2}-\d{2})\)$/;
const WHOLE = /^Note n\d+, noted on \d{4}-\d{2}-\d{2}:$/;
/** A listing cut to its newest notes. */
const CUT = /; the (\d+) newest,/;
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

/** @type {{ fr: Words, en: Words }} */
const WORDS = {
  fr: {
    lang: "fr",
    locale: "fr-FR",
    list: "Lister les notes",
    search: "Chercher dans les notes",
    read: "Lire une note",
    add: (text) => `Noter « ${text} »`,
    update: (text) => `Modifier la note « ${text} »`,
    remove: (text) => `Effacer la note « ${text} »`,
    newTitle: "Nouvelle note",
    editTitle: "Modifier la note",
    body: "Texte",
    searchLabel: "Chercher dans les notes",
    listTitle: "Mes notes",
    addButton: "Ajouter",
    saveButton: "Enregistrer",
    cancelButton: "Annuler",
    editButton: "Modifier",
    removeButton: "Effacer",
    confirmButton: "Effacer",
    keepButton: "Garder",
    editFor: (text) => `Modifier la note « ${text} »`,
    removeFor: (text) => `Effacer la note « ${text} »`,
    confirmFor: (text) => `Effacer la note « ${text} » pour de bon`,
    keepFor: (text) => `Garder la note « ${text} »`,
    question: "Effacer cette note ?",
    removing: "Effacement demandé pour cette note.",
    none: "Aucune note pour l'instant.",
    noMatch: "Aucune note ne contient ces mots.",
    loading: "Lecture des notes…",
    failed: "Jarvis n'a pas pu lire tes notes.",
    unread: "Jarvis n'a pas pu lire cette note.",
    refused: "Jarvis n'a pas pu faire ce changement.",
    missing: "Écris le texte de la note.",
    unsaved: "Enregistre ou annule d'abord la modification en cours.",
    moved: "Cette note a changé entre-temps. Enregistre encore pour la remplacer par ton texte, ou annule.",
    reloaded: "Cette note a changé entre-temps. Voici son texte actuel.",
    cut: (count) => `Seules les ${count} notes les plus récentes sont affichées. Cherche un mot pour trouver les autres.`,
  },
  en: {
    lang: "en",
    locale: "en-GB",
    list: "List the notes",
    search: "Search the notes",
    read: "Read a note",
    add: (text) => `Take the note "${text}"`,
    update: (text) => `Change the note "${text}"`,
    remove: (text) => `Delete the note "${text}"`,
    newTitle: "New note",
    editTitle: "Edit the note",
    body: "Text",
    searchLabel: "Search the notes",
    listTitle: "My notes",
    addButton: "Add",
    saveButton: "Save",
    cancelButton: "Cancel",
    editButton: "Edit",
    removeButton: "Delete",
    confirmButton: "Delete",
    keepButton: "Keep",
    editFor: (text) => `Edit the note "${text}"`,
    removeFor: (text) => `Delete the note "${text}"`,
    confirmFor: (text) => `Delete the note "${text}" for good`,
    keepFor: (text) => `Keep the note "${text}"`,
    question: "Delete this note?",
    removing: "Removal asked for this note.",
    none: "No note yet.",
    noMatch: "No note holds these words.",
    loading: "Reading the notes…",
    failed: "Jarvis could not read your notes.",
    unread: "Jarvis could not read this note.",
    refused: "Jarvis could not make this change.",
    missing: "Write the note's text.",
    unsaved: "Save or cancel the change in progress first.",
    moved: "This note changed in the meantime. Save again to replace it with your text, or cancel.",
    reloaded: "This note changed in the meantime. Here is its current text.",
    cut: (count) => `Only the ${count} newest notes are shown. Search a word to find the others.`,
  },
};

/**
 * The window's words in `lang`, French for any language it does not have.
 * @param {string} lang
 * @returns {Words}
 */
export function words(lang) {
  return lang === "en" ? WORDS.en : WORDS.fr;
}
