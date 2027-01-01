import { describe, expect, it } from "vitest";
import { loadFixture } from "../demo/fixtures";
import type { Event } from "../protocol/Event";
import { replayAt } from "../demo/orb/replayAt";
import { ORB_STREAMS } from "../demo/orb/streams";
import { apply, initialState, type HudState } from "../stores/hud";
import { ORB_STATES, orbState } from "./state";

/** A state built from `events`, all of turn `turn-1` when they belong to a turn. */
function after(...events: Event[]): HudState {
  const state = initialState();
  events.forEach((event, i) => apply(state, { seq: i + 1, tsMs: 1_000 + i, turnId: "turn-1", event }));
  return state;
}

const active: Event = { type: "listen.state", state: "active" };
const paused: Event = { type: "listen.state", state: "paused" };
const idle: Event = { type: "listen.state", state: "idle" };
const started: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "Supprime mon brouillon" } };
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
    spokenYes: true,
    links: null,
  },
};
const answered: Event = { type: "permission.decision", planId: "plan-1", decision: "allow_once", rejected: [] };

describe("each state of the orb, from the core's events", () => {
  it("rest before any event, and at IDLE", () => {
    expect(orbState(initialState())).toBe("rest");
    expect(orbState(after(idle))).toBe("rest");
  });

  it("waking while the model loads after the journey, down once it failed, neither during it", () => {
    const journey = (open: boolean): Event => ({
      type: "onboarding.state",
      state: {
        steps: [],
        step: open ? "download" : "ready",
        open,
        relaunched: false,
        machine: null,
        models: [],
        profileChosen: true,
        modelsFolder: null,
      },
    });
    const health = (state: "stopped" | "starting" | "ready"): Event => ({ type: "model.health", health: { state } });
    expect(orbState(after(journey(true), health("stopped")))).toBe("rest");
    expect(orbState(after(journey(true), health("starting")))).toBe("rest");
    expect(orbState(after(journey(false), health("stopped")))).toBe("waking");
    expect(orbState(after(journey(false), health("starting")))).toBe("waking");
    expect(orbState(after(journey(false), health("starting"), health("ready")))).toBe("rest");
    expect(
      orbState(after(journey(false), { type: "model.health", health: { state: "down", reason: "gave up" } })),
    ).toBe("down");
    expect(
      orbState(after(journey(true), { type: "model.health", health: { state: "down", reason: "gave up" } })),
    ).toBe("rest");
    // At rest, before the journey's state came, as on a start with the journey over.
    expect(orbState(after(health("starting"), idle))).toBe("waking");
  });

  it("a failed model passes before rest and listening, a card before it", () => {
    const down: Event = { type: "model.health", health: { state: "down", reason: "gave up" } };
    expect(orbState(after(idle, down))).toBe("down");
    expect(orbState(after(active, down))).toBe("down");
    expect(orbState(after(active, started, down, card))).toBe("waiting");
  });

  it("paused, never rest, when no voice can hear the user", () => {
    const noDevice: Event = { type: "voice.health", health: { state: "no_device" } };
    const failed: Event = { type: "voice.health", health: { state: "failed", reason: "gave up" } };
    expect(orbState(after(idle, noDevice))).toBe("paused");
    expect(orbState(after(idle, failed))).toBe("paused");
    expect(orbState(after(idle, noDevice, started))).toBe("thinking");
    expect(orbState(after(active, noDevice))).toBe("paused");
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

  it("thinking while tools run, though the turn's voice stays on until its last sound", () => {
    // `speech.state` goes off only after the turn's last sound: « Je
    // regarde. » said, then a tool, is work, not speech.
    const call: Event = {
      type: "tool.call",
      call: { id: "call-1", pluginId: "jarvis.web", tool: "web.search", arguments: {}, decision: "allow", summary: null },
    };
    expect(orbState(after(active, started, delta, speaking, call))).toBe("thinking");
    // A second step needs no new `turn.working`: the core sends it once a turn.
    expect(orbState(after(active, started, delta, speaking, { type: "turn.working" }, delta, call))).toBe(
      "thinking",
    );
    // The next answer text is spoken again.
    expect(orbState(after(active, started, delta, speaking, call, delta))).toBe("speaking");
  });

  it("speaking while another id speaks during a turn, thinking once it stops", () => {
    const state = after(active, started, delta);
    apply(state, { seq: 10, tsMs: 2_000, turnId: "speech-9", event: speaking });
    expect(orbState(state)).toBe("speaking");
    apply(state, { seq: 11, tsMs: 2_100, turnId: "speech-9", event: silent });
    expect(orbState(state)).toBe("thinking");
  });

  it("speaking while Jarvis's voice plays", () => {
    expect(orbState(after(active, started, delta, speaking))).toBe("speaking");
  });

  it("waiting while a permission card is open", () => {
    expect(orbState(after(active, started, card))).toBe("waiting");
    expect(orbState(after(active, started, card, answered))).toBe("thinking");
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

  it("the voice speaks on after the turn's end, until its last sound", () => {
    // The core publishes `turn.ended`, then `speech.state` off after the last sound.
    expect(orbState(after(active, started, delta, speaking, ended))).toBe("speaking");
    expect(orbState(after(active, started, delta, speaking, ended, silent))).toBe("listening");
    expect(orbState(after(active, started, delta, speaking, ended, silent, idle))).toBe("rest");
  });
});

describe("the demo streams reach the state they are named after", () => {
  it.each(ORB_STATES)("%s", async (state) => {
    const { name, atMs } = ORB_STREAMS[state];
    expect(orbState((await replayAt(name, atMs, atMs)).state)).toBe(state);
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
