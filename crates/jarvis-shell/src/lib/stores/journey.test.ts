// JAR-183: the events the core itself publishes for a spoken exchange
// (`jarvis-core`'s `tests/hud_journey.rs`, which writes `core_journey.json`),
// replayed through the HUD's store: the orb and the central core go through
// every state, the wake included, in the core's real order.

import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import { coreMode } from "../fullscreen/core/mode";
import { orbState } from "../orb/state";
import { wakeRipple } from "../wake";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { apply, initialState, type HudState } from "./hud";

async function journey(): Promise<EventEnvelope[]> {
  const events = await loadFixture("core_journey");
  if (events === null) throw new Error("run `cargo nextest run -p jarvis-core` to write core_journey.json");
  return events;
}

/** What `read` gives after each event, a repeat kept once. */
function states(events: EventEnvelope[], read: (state: HudState) => string): string[] {
  const state = initialState();
  const seen = [read(state)];
  for (const envelope of events) {
    apply(state, envelope);
    const now = read(state);
    if (seen.at(-1) !== now) seen.push(now);
  }
  return seen;
}

/** The state after `events` up to `last`, included. */
function stateAfter(events: EventEnvelope[], last: EventEnvelope): HudState {
  const state = initialState();
  for (const envelope of events.slice(0, events.indexOf(last) + 1)) apply(state, envelope);
  return state;
}

describe("a spoken exchange, as the core publishes it", () => {
  it.each([
    ["orb", orbState],
    ["central core", coreMode],
  ])("takes the %s through rest, listening, thinking, speaking and pause", async (_name, read) => {
    expect(states(await journey(), read)).toEqual([
      "rest",
      "listening",
      "thinking",
      // A fast model ends the turn before the voice's first sound.
      "listening",
      "speaking",
      "listening",
      "paused",
    ]);
  });

  it("records the wake, and the ripple shows it the instant it comes", async () => {
    const events = await journey();
    const woke = events.find((envelope) => envelope.event.type === "listen.woke");
    expect(woke?.event).toEqual({ type: "listen.woke", source: "wake_word" });
    const state = stateAfter(events, woke!);
    expect(state.woke).toEqual({ value: "wake_word", sinceMs: woke!.tsMs });
    expect(wakeRipple(woke!.tsMs, state.woke!.sinceMs, false)).not.toBeNull();
  });

  it("thinks from `turn.working` on, before any answer text", async () => {
    const events = await journey();
    const working = events.find((envelope) => envelope.event.type === "turn.working");
    const state = stateAfter(events, working!);
    expect(state.turn?.working).toBe(true);
    expect(state.turn?.text).toBe("");
    expect(orbState(state)).toBe("thinking");
  });
});
