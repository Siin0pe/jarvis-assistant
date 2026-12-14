// The mail templates as the window shows them: read from
// `mail_templates.list`'s text (`server.rs`, `list`), and the words of the
// window in French and in English.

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

/** @type {{ fr: Words, en: Words }} */
const WORDS = {
  fr: {
    list: "Lister les modèles de mails",
    add: (name) => `Ajouter le modèle de mail « ${name} »`,
    update: (name) => `Modifier le modèle de mail « ${name} »`,
    remove: (name) => `Retirer le modèle de mail « ${name} »`,
    name: "Nom",
    subject: "Objet",
    body: "Texte",
    hint: "Écris les champs à remplir entre accolades, comme {prénom}.",
    addButton: "Ajouter",
    saveButton: "Enregistrer",
    cancelButton: "Annuler",
    editButton: "Modifier",
    removeButton: "Supprimer",
    confirmButton: "Supprimer",
    keepButton: "Garder",
    editFor: (name) => `Modifier « ${name} »`,
    removeFor: (name) => `Supprimer « ${name} »`,
    confirmFor: (name) => `Supprimer « ${name} » pour de bon`,
    keepFor: (name) => `Garder « ${name} »`,
    fields: (fields) => (fields.length === 0 ? "Aucun champ" : `Champs : ${fields.join(", ")}`),
    subjectLine: (subject) => `Objet : ${subject}`,
    listTitle: "Modèles de mails",
    newTitle: "Nouveau modèle",
    editTitle: (name) => `Modifier « ${name} »`,
    none: "Aucun modèle pour l'instant.",
    loading: "Lecture des modèles…",
    failed: "Jarvis n'a pas pu lire tes modèles.",
    refused: "Jarvis n'a pas pu faire ce changement.",
    missing: "Donne un nom et un texte au modèle.",
    lang: "fr",
  },
  en: {
    list: "List the mail templates",
    add: (name) => `Add the mail template "${name}"`,
    update: (name) => `Change the mail template "${name}"`,
    remove: (name) => `Remove the mail template "${name}"`,
    name: "Name",
    subject: "Subject",
    body: "Text",
    hint: "Write the fields to fill in braces, like {first name}.",
    addButton: "Add",
    saveButton: "Save",
    cancelButton: "Cancel",
    editButton: "Edit",
    removeButton: "Delete",
    confirmButton: "Delete",
    keepButton: "Keep",
    editFor: (name) => `Edit "${name}"`,
    removeFor: (name) => `Delete "${name}"`,
    confirmFor: (name) => `Delete "${name}" for good`,
    keepFor: (name) => `Keep "${name}"`,
    fields: (fields) => (fields.length === 0 ? "No field" : `Fields: ${fields.join(", ")}`),
    subjectLine: (subject) => `Subject: ${subject}`,
    listTitle: "Mail templates",
    newTitle: "New template",
    editTitle: (name) => `Edit "${name}"`,
    none: "No template yet.",
    loading: "Reading the templates…",
    failed: "Jarvis could not read your templates.",
    refused: "Jarvis could not make this change.",
    missing: "Give the template a name and a text.",
    lang: "en",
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
