// The revision cards as the window shows them: read from the texts of
// `study.decks` and `study.cards_due` (`cards.rs`, `decks_text` and
// `due_text`), and the words of the window in French and in English.

/** `- « <name> »: <n> card(s), <m> due today`, the name kept whole. */
const DECK = /^- « (.*) »: (\d+) cards?, (\d+) due today$/;

/** `- card <id> in « <deck> »`, then its question and its answer. */
const CARD = /^- card (\d+) in « (.*) »$/;

/**
 * @typedef {{ name: string, cards: number, due: number }} Deck
 * @typedef {{ id: number, deck: string, front: string, back: string }} Card
 * @typedef {(text: string) => string} Phrase
 * @typedef {{ decks: string, due: string, add: Phrase, known: Phrase, again: Phrase,
 *   show: string, showFor: Phrase, knownButton: string, knownFor: Phrase,
 *   againButton: string, againFor: Phrase, dueTitle: string, decksTitle: string,
 *   addTitle: string, front: string, back: string, deck: string, addButton: string,
 *   noDue: string, noDeck: string, count: (deck: Deck) => string,
 *   loading: string, failed: string, refused: string, missing: string, locale: string }} Words
 */

/**
 * The decks of a `study.decks` text; a line of another shape is left out.
 * @param {string} text
 * @returns {Deck[]}
 */
export function parseDecks(text) {
  const decks = [];
  for (const line of text.split("\n")) {
    const found = DECK.exec(line.trim());
    if (found !== null) decks.push({ name: found[1], cards: +found[2], due: +found[3] });
  }
  return decks;
}

/**
 * The cards of a `study.cards_due` text: each card's line, then its
 * question and its answer; a card without both is left out.
 * @param {string} text
 * @returns {Card[]}
 */
export function parseDue(text) {
  const cards = [];
  const lines = text.split("\n");
  for (let i = 0; i + 2 < lines.length; i++) {
    const found = CARD.exec(lines[i].trim());
    const front = lines[i + 1].trim();
    const back = lines[i + 2].trim();
    if (found === null || !front.startsWith("Q: ") || !back.startsWith("A: ")) continue;
    cards.push({ id: +found[1], deck: found[2], front: front.slice(3), back: back.slice(3) });
    i += 2;
  }
  return cards;
}

/** @type {{ fr: Words, en: Words }} */
const WORDS = {
  fr: {
    decks: "Lister les paquets de révision",
    due: "Lister les fiches du jour",
    add: (front) => `Ajouter la fiche « ${front} »`,
    known: (front) => `Noter « ${front} » comme sue`,
    again: (front) => `Noter « ${front} » à revoir`,
    show: "Voir la réponse",
    showFor: (front) => `Voir la réponse à « ${front} »`,
    knownButton: "Je savais",
    knownFor: (front) => `Je savais « ${front} »`,
    againButton: "À revoir",
    againFor: (front) => `Revoir « ${front} » demain`,
    dueTitle: "Fiches du jour",
    decksTitle: "Paquets",
    addTitle: "Ajouter une fiche",
    front: "Question",
    back: "Réponse",
    deck: "Paquet",
    addButton: "Ajouter",
    noDue: "Aucune fiche à revoir aujourd'hui.",
    noDeck: "Aucun paquet.",
    count: ({ cards, due }) => {
      const total = cards === 1 ? "1 fiche" : `${cards} fiches`;
      return due === 0 ? total : `${total} · ${due} à revoir`;
    },
    loading: "Lecture des fiches…",
    failed: "Jarvis n'a pas pu lire tes fiches.",
    refused: "Jarvis n'a pas pu faire ce changement.",
    missing: "Écris la question, la réponse et le paquet.",
    locale: "fr-FR",
  },
  en: {
    decks: "List the revision decks",
    due: "List today's cards",
    add: (front) => `Add the card "${front}"`,
    known: (front) => `Count "${front}" as known`,
    again: (front) => `Count "${front}" to review again`,
    show: "Show the answer",
    showFor: (front) => `Show the answer to "${front}"`,
    knownButton: "I knew it",
    knownFor: (front) => `I knew "${front}"`,
    againButton: "Again",
    againFor: (front) => `Review "${front}" again tomorrow`,
    dueTitle: "Today's cards",
    decksTitle: "Decks",
    addTitle: "Add a card",
    front: "Question",
    back: "Answer",
    deck: "Deck",
    addButton: "Add",
    noDue: "No card to review today.",
    noDeck: "No deck.",
    count: ({ cards, due }) => {
      const total = cards === 1 ? "1 card" : `${cards} cards`;
      return due === 0 ? total : `${total} · ${due} to review`;
    },
    loading: "Reading the cards…",
    failed: "Jarvis could not read your cards.",
    refused: "Jarvis could not make this change.",
    missing: "Write the question, the answer and the deck.",
    locale: "en-GB",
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
