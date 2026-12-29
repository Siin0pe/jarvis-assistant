// @vitest-environment happy-dom
// The action's card as drawn: its words, its mark, its button and its motion.
import { describe, expect, it, vi } from "vitest";
import { ENTER } from "../../popups/motion";
import { texts } from "../../texts";
import { find, render } from "../../ui/test/mount";
import type { CardPlace } from "../stage";
import ActionCard from "./ActionCard.svelte";
import type { ActionCardView } from "./card";

const PLACE: CardPlace = { centreY: 300, width: 480, maxHeight: 400, compact: false };
const RUNNING: ActionCardView = {
  key: "t/a",
  request: "range la facture",
  lang: "fr",
  name: { text: "Files", lang: "en" },
  text: "Déplacer facture.pdf",
  outcome: null,
  openedAtMs: 1_000,
};

function shown(card: Partial<ActionCardView> = {}, { nowMs = 9_000, still = false } = {}) {
  const onclose = vi.fn();
  const root = render(ActionCard, { card: { ...RUNNING, ...card }, place: PLACE, clock: { now: () => nowMs }, still, onclose });
  return { root, onclose, words: () => find(root, ".card").textContent.replace(/\s+/g, " ").trim() };
}

describe("the action's card", () => {
  it("says the request, the name and that the action runs, with no mark", () => {
    const { words } = shown();
    expect(words()).toBe("« range la facture » Files En cours Déplacer facture.pdf Fermer");
  });

  it.each([
    ["done", "✓ Déplacé : facture.pdf"],
    ["refused", "✕ Refusé : Déplacé : facture.pdf"],
    ["failed", "✕ Échec : Déplacé : facture.pdf"],
  ] as const)("says how an action ended, before the text a small card cuts: %s", (outcome, line) => {
    const { root, words } = shown({ outcome, text: "Déplacé : facture.pdf" });
    expect(find(root, ".result").textContent).toBe(line);
    expect(words()).not.toContain(texts.badge.working);
    expect(find(root, ".card").classList.contains(outcome)).toBe(true);
  });

  it("is a region named by its heading, each text in its own language", () => {
    const { root } = shown({ outcome: "done" });
    const name = find(root, "h2");
    expect(find(root, "section").getAttribute("aria-labelledby")).toBe(name.id);
    expect(name.lang).toBe("en");
    const refused = find(shown({ outcome: "refused" }).root, ".result [lang]");
    expect(refused.textContent).toBe(RUNNING.text);
    expect(find(root, ".request").lang).toBe("fr");
    expect(find(root, ".result [lang]").getAttribute("lang")).toBe("fr");
  });

  it("closes with its button", () => {
    const { root, onclose } = shown();
    find<HTMLButtonElement>(root, "button").click();
    expect(onclose).toHaveBeenCalledOnce();
  });

  it("goes on coming in frame after frame, until it is in place", async () => {
    let nowMs = 1_000;
    const root = render(ActionCard, { card: RUNNING, place: PLACE, clock: { now: () => nowMs }, still: false, onclose: () => {} });
    const opacity = () => Number(find(root, ".card").style.opacity);
    expect(opacity()).toBe(0);
    nowMs += ENTER.durationMs;
    await vi.waitFor(() => expect(opacity()).toBe(1));
  });

  it("comes in on the store's clock, and is in place at once with less motion or from a snapshot", () => {
    const opacity = (...args: Parameters<typeof shown>) => Number(find(shown(...args).root, ".card").style.opacity);
    const early = { nowMs: 1_000 + ENTER.durationMs / 4 };
    expect(opacity({}, early)).toBeGreaterThan(0);
    expect(opacity({}, early)).toBeLessThan(1);
    expect(opacity({}, { nowMs: 1_000 + ENTER.durationMs })).toBe(1);
    expect(opacity({}, { ...early, still: true })).toBe(1);
    expect(opacity({ openedAtMs: null }, early)).toBe(1);
  });
});
