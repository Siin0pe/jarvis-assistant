// The revision cards as the window shows them: read from the texts of
// `study.decks` and `study.cards_due` (`cards.rs`, `decks_text` and
// `due_text`), and the words of the window,
// from the plugin's catalogues.

import { translator } from "./jarvis-texts.js";
import catalogues from "./texts.js";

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

/**
 * The window's words in `lang`, from the plugin's catalogues; English for any
 * language it does not have.
 * @param {string} lang
 * @returns {Words}
 */
export function words(lang) {
  const t = translator(catalogues, lang);
  return {
    decks: t("window-decks"),
    due: t("window-due"),
    add: (front) => t("window-add", { front }),
    known: (front) => t("window-known", { front }),
    again: (front) => t("window-again", { front }),
    show: t("window-show"),
    showFor: (front) => t("window-show-for", { front }),
    knownButton: t("window-known-button"),
    knownFor: (front) => t("window-known-for", { front }),
    againButton: t("window-again-button"),
    againFor: (front) => t("window-again-for", { front }),
    dueTitle: t("window-due-title"),
    decksTitle: t("window-decks-title"),
    addTitle: t("window-add-title"),
    front: t("window-front"),
    back: t("window-back"),
    deck: t("window-deck"),
    addButton: t("window-add-button"),
    noDue: t("window-no-due"),
    noDeck: t("window-no-deck"),
    count: ({ cards, due }) => {
      const total = t("window-cards", { cards });
      return due === 0 ? total : t("window-cards-due", { total, due });
    },
    loading: t("window-loading"),
    failed: t("window-failed"),
    refused: t("window-refused"),
    missing: t("window-missing"),
    locale: t("window-locale"),
  };
}
