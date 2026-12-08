// @vitest-environment happy-dom
// JAR-183: a wake sends a ring out of the orb's heart, on the HUD's clock,
// even when Jarvis was already listening.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { HudStore } from "../stores/hud.svelte";
import { render } from "../ui/test/mount";
import Orb from "./Orb.svelte";
import { WAKE_RIPPLE_MS } from "../wake";

const WOKE_AT = 5_000;

const events: EventEnvelope[] = [
  { seq: 1, tsMs: 1_000, turnId: null, event: { type: "listen.state", state: "active" } },
  // A second « Jarvis » in the same conversation: no new state.
  { seq: 2, tsMs: WOKE_AT, turnId: null, event: { type: "listen.woke", source: "wake_word" } },
];

function orbAt(nowMs: number): HTMLElement {
  const store = new HudStore({ now: () => nowMs });
  for (const envelope of events) store.receive(envelope);
  const target = render(Orb, { store });
  flushSync();
  return target;
}

describe("the orb at a wake", () => {
  it("draws the ring the instant of the wake, while already listening", () => {
    const orb = orbAt(WOKE_AT);
    expect(orb.querySelector("svg")?.dataset.state).toBe("listening");
    expect(orb.querySelector("[data-ripple]")).not.toBeNull();
  });

  it("draws no ring once it ended", () => {
    expect(orbAt(WOKE_AT + WAKE_RIPPLE_MS).querySelector("[data-ripple]")).toBeNull();
  });
});

describe("the orb at a wake, said to a screen reader", () => {
  it("says Jarvis heard, then its state again", () => {
    expect(orbAt(WOKE_AT).querySelector('[role="status"]')?.textContent).toBe("Jarvis t’a entendu");
    expect(orbAt(WOKE_AT + WAKE_RIPPLE_MS).querySelector('[role="status"]')?.textContent).toBe("T’écoute");
  });
});
