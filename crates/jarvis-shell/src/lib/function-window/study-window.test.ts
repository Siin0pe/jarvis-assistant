// @vitest-environment happy-dom
// The revision cards' window, as the plugin builds it (`plugins/study/window`):
// mounted on its own page, it lists the decks and today's cards from
// `study.decks` and `study.cards_due`, shows an answer on demand, counts a
// card known or to review again, adds a card, reads the cards again
// whenever Jarvis says they changed, and says in the window what could not
// be done.
import { beforeEach, describe, expect, it } from "vitest";
import page from "../../../../../plugins/study/window/index.html?raw";
import { start } from "../../../../../plugins/study/window/window.js";
import { parseDecks, parseDue } from "../../../../../plugins/study/window/study.js";

const DECKS = ["Decks:", "- « Histoire »: 12 cards, 2 due today", "- « Chimie »: 1 card, 0 due today"].join("\n");

const DUE = [
  "Cards due today: 2",
  "- card 3 in « Histoire »",
  "  Q: Prise de la Bastille ?",
  "  A: 1789",
  "- card 5 in « Histoire »",
  "  Q: Sacre de Napoléon ?",
  "  A: 1804",
].join("\n");

/** The page's port to the HUD: the calls it posted, and a way to answer it. */
function port() {
  const posted: Record<string, unknown>[] = [];
  let hear: (data: unknown) => void = () => {};
  return {
    posted,
    port: {
      post: (message: unknown) => {
        const data = message as Record<string, unknown>;
        if (data.type === "call" || data.type === "cancel") posted.push(data);
      },
      listen: (onmessage: (data: unknown) => void) => (hear = onmessage),
    },
    hear: (data: unknown) => hear(data),
  };
}

/** The HUD's answer to the page's call `id`. */
function answer(id: number, text: string, outcome = "done") {
  return { type: "result", id, outcome, text };
}

/** Lets the page's awaited results run. */
async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
}

function text(id: string): string {
  return document.getElementById(id)!.textContent ?? "";
}

function all(selector: string): string[] {
  return [...document.querySelectorAll(selector)].map((node) => node.textContent ?? "");
}

function press(label: string): void {
  document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)!.click();
}

function field(id: string, value: string): void {
  (document.getElementById(id) as HTMLInputElement).value = value;
}

/** The window greeted, its decks and today's cards read. */
async function opened(decks = DECKS, due = DUE) {
  const hud = port();
  start(document, hud.port);
  hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
  hud.hear(answer(1, decks));
  await settle();
  hud.hear(answer(2, due));
  await settle();
  return hud;
}

beforeEach(() => {
  document.head.querySelectorAll("style").forEach((sheet) => sheet.remove());
  document.documentElement.removeAttribute("style");
  document.body.innerHTML = /<body>([\s\S]*)<\/body>/.exec(page)![1];
});

describe("the revision cards' window", () => {
  it("reads the decks, then today's cards, once the HUD said hello", async () => {
    const hud = port();
    start(document, hud.port);
    expect(hud.posted).toEqual([]);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: { "--color-accent": "#50b4ff" } });
    expect(document.documentElement.style.getPropertyValue("--color-accent")).toBe("#50b4ff");
    expect(hud.posted).toEqual([
      { type: "call", id: 1, tool: "study.decks", arguments: {}, label: "Lister les paquets de révision" },
    ]);
    hud.hear(answer(1, DECKS));
    await settle();
    expect(hud.posted[1]).toEqual({
      type: "call",
      id: 2,
      tool: "study.cards_due",
      arguments: {},
      label: "Lister les fiches du jour",
    });
    hud.hear(answer(2, DUE));
    await settle();
    expect(all("#due .front")).toEqual(["Prise de la Bastille ?", "Sacre de Napoléon ?"]);
    expect(all("#due .back")).toEqual([]);
    const kinds = [...document.querySelectorAll("#due button")].map((button) => button.className);
    expect(new Set(kinds)).toEqual(new Set(["quiet"]));
    expect(all("#decks .name")).toEqual(["Histoire", "Chimie"]);
    expect(all("#decks .muted")).toEqual(["12 fiches · 2 à revoir", "1 fiche"]);
    expect([...document.querySelectorAll<HTMLOptionElement>("#deck-names option")].map((o) => o.value)).toEqual([
      "Histoire",
      "Chimie",
    ]);
    expect(text("status")).toBe("");
  });

  it("shows an answer on demand, then counts the card known", async () => {
    const hud = await opened();
    press("Voir la réponse à « Prise de la Bastille ? »");
    expect(all("#due .back")).toEqual(["1789"]);
    expect(document.activeElement?.getAttribute("aria-label")).toBe("Je savais « Prise de la Bastille ? »");
    press("Je savais « Prise de la Bastille ? »");
    expect(hud.posted[2]).toEqual({
      type: "call",
      id: 3,
      tool: "study.review_card",
      arguments: { id: 3, known: true },
      label: "Noter « Prise de la Bastille ? » comme sue",
    });
    // A second press while the first runs sends nothing.
    press("Je savais « Prise de la Bastille ? »");
    expect(hud.posted).toHaveLength(3);
    hud.hear({ type: "changed" });
    hud.hear(answer(3, "Card 3 counted known: next review on 2026-12-16."));
    await settle();
    expect(hud.posted[3]).toMatchObject({ tool: "study.decks", id: 4 });
    hud.hear(answer(4, DECKS));
    await settle();
    hud.hear(answer(5, DUE.split("\n").slice(0, 1).concat(DUE.split("\n").slice(4)).join("\n")));
    await settle();
    expect(all("#due .front")).toEqual(["Sacre de Napoléon ?"]);
    expect(all("#due .back")).toEqual([]);
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("sends a card to review again", async () => {
    const hud = await opened();
    press("Voir la réponse à « Sacre de Napoléon ? »");
    press("Revoir « Sacre de Napoléon ? » demain");
    expect(hud.posted[2]).toMatchObject({
      tool: "study.review_card",
      arguments: { id: 5, known: false },
      label: "Noter « Sacre de Napoléon ? » à revoir",
    });
  });

  it("keeps an answer shown while the cards are read again", async () => {
    const hud = await opened();
    press("Voir la réponse à « Sacre de Napoléon ? »");
    hud.hear({ type: "changed" });
    hud.hear(answer(3, DECKS));
    await settle();
    hud.hear(answer(4, DUE));
    await settle();
    expect(all("#due .back")).toEqual(["1804"]);
  });

  it("adds a card with its button, the deck kept for the next one", async () => {
    const hud = await opened();
    field("front", "Chute du mur de Berlin ?");
    field("back", "1989");
    field("deck", "Histoire");
    document.getElementById("add-button")!.click();
    expect(hud.posted[2]).toEqual({
      type: "call",
      id: 3,
      tool: "study.add_card",
      arguments: { deck: "Histoire", front: "Chute du mur de Berlin ?", back: "1989" },
      label: "Ajouter la fiche « Chute du mur de Berlin ? »",
    });
    expect((document.getElementById("front") as HTMLInputElement).value).toBe("");
    expect((document.getElementById("back") as HTMLInputElement).value).toBe("");
    expect((document.getElementById("deck") as HTMLInputElement).value).toBe("Histoire");
  });

  it("adds a card on Enter in a field", async () => {
    const hud = await opened();
    field("front", "Q");
    field("back", "R");
    field("deck", "Chimie");
    document.getElementById("back")!.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    expect(hud.posted[2]).toMatchObject({ tool: "study.add_card", arguments: { deck: "Chimie" } });
  });

  it("asks for the question, the answer and the deck to add a card", async () => {
    const hud = await opened();
    field("front", "Q");
    field("deck", "Chimie");
    document.getElementById("add-button")!.click();
    expect(hud.posted).toHaveLength(2);
    expect(text("status")).toBe("Écris la question, la réponse et le paquet.");
  });

  it("says a change failed, still after the cards are read again", async () => {
    const hud = await opened();
    press("Voir la réponse à « Prise de la Bastille ? »");
    press("Je savais « Prise de la Bastille ? »");
    hud.hear(answer(3, "no card has the number 3", "failed"));
    await settle();
    expect(text("status")).toBe("Jarvis n'a pas pu faire ce changement.");
    hud.hear({ type: "changed" });
    hud.hear(answer(4, DECKS));
    await settle();
    hud.hear(answer(5, DUE));
    await settle();
    expect(text("status")).toBe("Jarvis n'a pas pu faire ce changement.");
    expect(document.querySelector('button[aria-disabled="true"]')).toBeNull();
  });

  it("says the cards could not be read", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "fr", theme: {} });
    hud.hear(answer(1, "", "failed"));
    await settle();
    expect(hud.posted).toHaveLength(1);
    expect(text("status")).toBe("Jarvis n'a pas pu lire tes fiches.");
  });

  it("says when no card is due and no deck is there", async () => {
    await opened("No deck yet.", "No card due today.");
    expect(text("due-empty")).toBe("Aucune fiche à revoir aujourd'hui.");
    expect(text("decks-empty")).toBe("Aucun paquet.");
  });

  it("speaks English when Jarvis does", async () => {
    const hud = port();
    start(document, hud.port);
    hud.hear({ type: "hello", api: 1, lang: "en", theme: {} });
    hud.hear(answer(1, DECKS));
    await settle();
    hud.hear(answer(2, DUE));
    await settle();
    expect(document.documentElement.lang).toBe("en");
    expect(text("due-title")).toBe("Today's cards");
    expect(all("#decks .muted")).toEqual(["12 cards · 2 to review", "1 card"]);
    expect(hud.posted[0]).toMatchObject({ label: "List the revision decks" });
  });
});

describe("the cards' texts", () => {
  it("read a deck and a card whose texts hold brackets and colons", () => {
    expect(parseDecks("Decks:\n- « Maths : (suites) »: 3 cards, 1 due today")).toEqual([
      { name: "Maths : (suites)", cards: 3, due: 1 },
    ]);
    expect(
      parseDue("Cards due today: 1 (the first 50 listed)\n- card 9 in « A »\n  Q: u(n) : ?\n  A: A: 2n\nNo card."),
    ).toEqual([{ id: 9, deck: "A", front: "u(n) : ?", back: "A: 2n" }]);
  });
});
