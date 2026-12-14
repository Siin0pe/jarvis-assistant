// The revision cards' window: today's cards, each answer shown on demand
// and counted known or to review again, the decks with their cards, and a
// card to add. It calls only its plugin's tools, through the HUD
// (`jarvis-window.js`), and reads the cards again whenever Jarvis says they
// may have changed, by the window or by voice.

import { connect, parentPort } from "./jarvis-window.js";
import { parseDecks, parseDue, words } from "./study.js";

/**
 * @typedef {import("./study.js").Card} Card
 * @typedef {import("./study.js").Deck} Deck
 * @typedef {import("./jarvis-window.js").Port} Port
 */

/**
 * Starts the window on `doc`, speaking to the HUD through `port`.
 * @param {Document} doc
 * @param {Port} port
 */
export function start(doc, port) {
  const $ = (/** @type {string} */ id) => /** @type {HTMLElement} */ (doc.getElementById(id));
  const dueList = $("due");
  const deckList = $("decks");
  const status = $("status");
  const front = /** @type {HTMLInputElement} */ ($("front"));
  const back = /** @type {HTMLInputElement} */ ($("back"));
  const deck = /** @type {HTMLInputElement} */ ($("deck"));
  let w = words("fr");
  let greeted = false;
  /** @type {string} what went wrong with the last change, kept until the next one */
  let problem = "";
  let reading = false;
  /** whether the cards changed while they were being read: they are read again */
  let stale = false;
  /** @type {Set<number>} the cards whose answer is shown */
  const shown = new Set();
  /** @type {Card[]} */
  let due = [];
  /** @type {Deck[]} */
  let decks = [];

  const jarvis = connect(port, doc, {
    onhello(hello) {
      w = words(hello.lang);
      retitle();
      if (!greeted) {
        greeted = true;
        void refresh();
      } else render();
    },
    onchanged() {
      if (greeted) void refresh();
    },
  });

  /** Reads the decks and today's cards, once at a time; a change heard meanwhile reads them again. */
  async function refresh() {
    if (reading) {
      stale = true;
      return;
    }
    reading = true;
    stale = false;
    if (problem === "" && dueList.childElementCount === 0 && deckList.childElementCount === 0) {
      status.textContent = w.loading;
    }
    const listed = await jarvis.call("study.decks", {}, w.decks).done;
    const today = listed.outcome === "done" ? await jarvis.call("study.cards_due", {}, w.due).done : listed;
    reading = false;
    if (listed.outcome === "done" && today.outcome === "done") {
      decks = parseDecks(listed.text);
      due = parseDue(today.text);
      for (const id of shown) if (!due.some((card) => card.id === id)) shown.delete(id);
      if (problem === "") status.textContent = "";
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
   * Makes one change; the lists follow from Jarvis's `changed`.
   * @param {string} tool
   * @param {Record<string, unknown>} args
   * @param {string} label
   */
  async function change(tool, args, label) {
    if (busy()) return;
    setBusy(true);
    problem = "";
    status.textContent = "";
    const { outcome } = await jarvis.call(tool, args, label).done;
    if (outcome === "failed" || outcome === "refused") {
      problem = w.refused;
      status.textContent = problem;
    }
    setBusy(false);
  }

  /**
   * @param {string} text
   * @param {string} name
   * @param {() => void} onclick
   * @param {string} [kind]
   */
  function button(text, name, onclick, kind = "") {
    const element = doc.createElement("button");
    element.type = "button";
    element.textContent = text;
    if (kind !== "") element.className = kind;
    element.setAttribute("aria-label", name);
    element.addEventListener("click", onclick);
    return element;
  }

  /** @param {Card} card */
  function cardItem(card) {
    const item = doc.createElement("li");
    item.className = "card";
    const body = doc.createElement("div");
    const question = doc.createElement("p");
    question.className = "front";
    question.textContent = card.front;
    const where = doc.createElement("p");
    where.className = "muted";
    where.textContent = card.deck;
    body.append(question);
    const actions = doc.createElement("div");
    actions.className = "actions";
    if (shown.has(card.id)) {
      const answer = doc.createElement("p");
      answer.className = "back";
      answer.textContent = card.back;
      body.append(answer);
      actions.append(
        button(w.knownButton, w.knownFor(card.front), () =>
          void change("study.review_card", { id: card.id, known: true }, w.known(card.front)),
        ),
        button(w.againButton, w.againFor(card.front), () =>
          void change("study.review_card", { id: card.id, known: false }, w.again(card.front)),
        ),
      );
    } else {
      actions.append(
        button(w.show, w.showFor(card.front), () => {
          shown.add(card.id);
          render();
          const first = /** @type {HTMLButtonElement | null} */ (doc.querySelector(`[data-card="${card.id}"] button`));
          first?.focus();
        }),
      );
    }
    body.append(where);
    item.dataset.card = String(card.id);
    item.append(body, actions);
    return item;
  }

  /** @param {Deck} known */
  function deckItem(known) {
    const item = doc.createElement("li");
    item.className = "deck-row";
    const name = doc.createElement("p");
    name.className = "name";
    name.textContent = known.name;
    const count = doc.createElement("p");
    count.className = "muted";
    count.textContent = w.count(known);
    item.append(name, count);
    return item;
  }

  function render() {
    dueList.replaceChildren(...due.map(cardItem));
    deckList.replaceChildren(...decks.map(deckItem));
    $("due-empty").textContent = due.length === 0 ? w.noDue : "";
    $("decks-empty").textContent = decks.length === 0 ? w.noDeck : "";
    $("deck-names").replaceChildren(
      ...decks.map((known) => {
        const option = doc.createElement("option");
        option.value = known.name;
        return option;
      }),
    );
  }

  function retitle() {
    doc.documentElement.lang = w.locale.slice(0, 2);
    $("due-title").textContent = w.dueTitle;
    $("decks-title").textContent = w.decksTitle;
    $("add-title").textContent = w.addTitle;
    $("front-label").textContent = w.front;
    $("back-label").textContent = w.back;
    $("deck-label").textContent = w.deck;
    $("add-button").textContent = w.addButton;
  }

  // A button, not a form's submit: the page's sandboxed frame allows no
  // form, and its browser drops a form's submit unheard by any script.
  function add() {
    const card = { deck: deck.value.trim(), front: front.value.trim(), back: back.value.trim() };
    if (card.deck === "" || card.front === "" || card.back === "") {
      status.textContent = w.missing;
      return;
    }
    if (busy()) return;
    void change("study.add_card", card, w.add(card.front));
    // The deck stays: the next card often goes to the same one.
    front.value = "";
    back.value = "";
    front.focus();
  }

  $("add-button").addEventListener("click", add);
  for (const input of [front, back, deck]) {
    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        add();
      }
    });
  }
}

// In the HUD's frame: the HUD is the parent window, the only one it speaks to.
const port = parentPort();
if (port !== null) start(document, port);
