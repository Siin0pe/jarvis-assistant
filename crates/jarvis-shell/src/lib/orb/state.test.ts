import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import type { Event } from "../protocol/Event";
import { apply, initialState, type HudState } from "../stores/hud";
import { ORB_STATES, orbState } from "./state";

/** The state after replaying a fixture up to `atMs` after its first event, or to its end. */
async function stateAt(name: string, atMs = Infinity): Promise<HudState> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  for (const e of events) {
    if (e.tsMs - events[0].tsMs <= atMs) apply(state, e);
  }
  return state;
}

/** A state built from `events`, all of turn `turn-1` when they belong to a turn. */
function after(...events: Event[]): HudState {
  const state = initialState();
  events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: 1_000 + i, turnId: "turn-1", event }));
  return state;
}

const active: Event = { type: "listen.state", state: "active" };
const paused: Event = { type: "listen.state", state: "paused" };
const idle: Event = { type: "listen.state", state: "idle" };
const started: Event = { type: "turn.started", input: { source: "text", text: "Supprime mon brouillon" } };
const speaking: Event = { type: "speech.state", speaking: true };
const silent: Event = { type: "speech.state", speaking: false };
const delta: Event = { type: "turn.delta", text: "C'est fait." };
const ended: Event = {
  type: "turn.ended",
  status: "done",
  latency: { firstTokenMs: 10, firstWordMs: 20, totalMs: 30 },
  error: null,
};
const card: Event = {
  type: "permission.request",
  request: {
    plan: { id: "plan-1", calls: [], announcement: "Je vais supprimer un fichier.", untrustedSources: [] },
    always: "never",
  },
};
const answered: Event = { type: "permission.decision", planId: "plan-1", decision: "allow_once", rejected: [] };

describe("each state of the orb, from the core's events", () => {
  it("rest before any event, and at IDLE", () => {
    expect(orbState(initialState())).toBe("rest");
    expect(orbState(after(idle))).toBe("rest");
  });

  it("paused at PAUSED", () => {
    expect(orbState(after(active, paused))).toBe("paused");
  });

  it("listening at ACTIVE with no turn running", () => {
    expect(orbState(after(active))).toBe("listening");
    expect(orbState(after(active, started, delta, ended))).toBe("listening");
  });

  it("thinking while a turn runs, with no text or with turn.working", () => {
    expect(orbState(after(active, started))).toBe("thinking");
    expect(orbState(after(active, started, { type: "turn.working" }))).toBe("thinking");
  });

  it("thinking while the answer's text arrives before the voice starts", () => {
    // The voice follows the text by a few hundred milliseconds: the orb
    // keeps thinking rather than flash « listening » in between.
    expect(orbState(after(active, started, delta))).toBe("thinking");
  });

  it("thinking while a typed request's answer streams with the voice off", () => {
    expect(orbState(after(active, { type: "voice.output", enabled: false }, started, delta, delta))).toBe("thinking");
  });

  it("back to listening once the answer was spoken, before the turn's end arrives", () => {
    // The core ends the voice a few milliseconds before the turn: the orb
    // does not flash « thinking » in between.
    expect(orbState(after(active, started, delta, speaking, silent))).toBe("listening");
  });

  it("thinking again when the turn works on after speaking (a plan read aloud, then tools)", () => {
    expect(orbState(after(active, started, delta, speaking, silent, { type: "turn.working" }))).toBe("thinking");
  });

  it("speaking while Jarvis's voice plays", () => {
    expect(orbState(after(active, started, delta, speaking))).toBe("speaking");
  });

  it("waiting while a permission card is open", () => {
    expect(orbState(after(active, started, card))).toBe("waiting");
    expect(orbState(after(active, started, card, answered))).toBe("thinking");
  });

  it("names every state once", () => {
    expect(new Set(ORB_STATES).size).toBe(6);
  });
});

describe("priority when several states hold at once", () => {
  it("a card waits over the voice reading it (« Je continue ? »)", () => {
    expect(orbState(after(active, started, card, speaking))).toBe("waiting");
  });

  it("a card waits over a pause, and over rest (a typed request)", () => {
    expect(orbState(after(active, started, card, paused))).toBe("waiting");
    expect(orbState(after(idle, started, card))).toBe("waiting");
  });

  it("the voice speaks over a pause: a pause does not interrupt the turn", () => {
    expect(orbState(after(active, started, delta, paused, speaking))).toBe("speaking");
  });

  it("the voice speaks over rest: a notice said aloud, a typed request's answer", () => {
    expect(orbState(after(idle, speaking))).toBe("speaking");
  });

  it("a running turn thinks over a pause and over rest", () => {
    expect(orbState(after(active, started, paused))).toBe("thinking");
    expect(orbState(after(idle, started))).toBe("thinking");
  });

  it("the turn's end goes back to the listening state", () => {
    expect(orbState(after(active, started, delta, speaking, silent, ended))).toBe("listening");
    expect(orbState(after(active, started, delta, speaking, silent, ended, idle))).toBe("rest");
  });
});

describe("the demo streams reach the state they are named after", () => {
  it.each([
    ["rest", Infinity, "rest"],
    ["paused", Infinity, "paused"],
    ["listening", Infinity, "listening"],
    ["thinking", Infinity, "thinking"],
    ["speaking", Infinity, "speaking"],
    ["permission_ask", 1_000, "waiting"],
  ] as const)("%s", async (name, atMs, expected) => {
    expect(orbState(await stateAt(name, atMs))).toBe(expected);
  });

  it("orb_cycle goes through every state but pause, in order, back to rest", async () => {
    const events = await loadFixture("orb_cycle");
    if (events === null) throw new Error("no fixture orb_cycle");
    const state = initialState();
    const seen: string[] = [];
    for (const e of events) {
      apply(state, e);
      const now = orbState(state);
      if (seen.at(-1) !== now) seen.push(now);
    }
    expect(seen).toEqual(["rest", "listening", "thinking", "speaking", "listening", "rest"]);
  });
});
