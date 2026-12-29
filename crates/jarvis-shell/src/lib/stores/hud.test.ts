import { describe, expect, it } from "vitest";
import { frameMotion, LEAVE } from "../popups/motion";
import type { Event } from "../protocol/Event";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { Feed } from "../protocol/Feed";
import type { ModelsFolderState } from "../protocol/ModelsFolderState";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import type { PopupSurface } from "../protocol/PopupSurface";
import type { PrivacyNote } from "../protocol/PrivacyNote";
import {
  apply,
  HISTORY_MS,
  initialState,
  POPUPS_KEPT,
  RECENT_EXCHANGES_MAX,
  visibleExchanges,
} from "./hud";
import { stateAt } from "./replayed";
import { reload } from "./snapshot";

function envelope(seq: number, event: Event, turnId: string | null = "turn-1"): EventEnvelope {
  return { seq, tsMs: 1_000 + seq, turnId, event };
}

const STEPS: OnboardingStep[] = [
  "folder",
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

const JOURNEY: OnboardingState = { steps: STEPS, step: "voice", open: true, relaunched: false, machine: null, models: [], profileChosen: false, modelsFolder: null };

describe("replaying a fixture gives the state it is named after", () => {
  it("rest: ready, waiting for « Jarvis »", async () => {
    const state = await stateAt("rest");
    expect(state.listen?.value).toBe("idle");
    expect(state.model).toEqual({ state: "ready" });
    expect(state.voice).toEqual({ state: "ready" });
    expect(state.turn).toBeNull();
    expect(state.speaking.value).toBe(false);
  });

  it("paused", async () => {
    expect((await stateAt("paused")).listen?.value).toBe("paused");
  });

  it("first_start: the models download, pause, fail once, then are all ready", async () => {
    const paused = await stateAt("first_start", 4_000);
    expect(paused.models?.phase).toBe("paused");
    expect(paused.models?.items[1]?.status).toEqual({ state: "waiting" });
    expect(paused.models?.items[1]?.doneBytes).toBe(85_000_000);
    const failed = await stateAt("first_start", 9_000);
    expect(failed.models?.phase).toBe("failed");
    expect(failed.models?.items[1]?.status.state).toBe("failed");
    const ready = await stateAt("first_start");
    expect(ready.models?.phase).toBe("ready");
    expect(ready.models?.doneBytes).toBe(ready.models?.totalBytes);
  });

  it("listening: the microphone level moves", async () => {
    const state = await stateAt("listening", 1_000);
    expect(state.listen?.value).toBe("active");
    expect(state.levels.input).toBeGreaterThan(0);
    expect(state.levels.output).toBe(0);
    const later = await stateAt("listening", 1_100);
    expect(later.levels.input).not.toBe(state.levels.input);
  });

  it("thinking: the turn works silently, no text yet", async () => {
    const before = await stateAt("thinking", 1_000);
    expect(before.turn?.status).toBe("running");
    expect(before.turn?.working).toBe(false);
    const state = await stateAt("thinking");
    expect(state.turn?.working).toBe(true);
    expect(state.turn?.text).toBe("");
  });

  it("speaking: the answer is read aloud and Jarvis's level moves", async () => {
    const state = await stateAt("speaking");
    expect(state.speaking.value).toBe(true);
    expect(state.turn?.text).toBe("Demain, ciel voilé le matin, éclaircies l'après-midi, 14 degrés.");
    expect(state.levels.output).toBeGreaterThan(0);
  });

  it("permission_ask: the card waits, then the answer closes it", async () => {
    const waiting = await stateAt("permission_ask", 1_000);
    expect(waiting.turn?.status).toBe("waiting_permission");
    expect(waiting.turn?.permission?.plan.id).toBe("plan-1");
    // The card's entrance and exit run from the events' own times.
    expect(waiting.turn?.permissionAtMs).toBe(10_605);
    expect(waiting.turn?.decidedAtMs).toBeNull();
    const state = await stateAt("permission_ask");
    expect(state.turn?.permission).toBeNull();
    expect(state.turn?.decision).toBe("allow_once");
    expect(state.turn?.decidedAtMs).toBe(13_755);
    expect(state.turn?.steps.map((s) => s.result?.outcome)).toEqual(["done"]);
    expect(state.turn?.status).toBe("done");
  });

  it("tool_turn: the plan's steps tick off, then the answer ends the turn", async () => {
    const planned = await stateAt("tool_turn", 1_004);
    expect(planned.turn?.steps.map((s) => [s.id, s.call !== null])).toEqual([
      ["call-4", false],
      ["call-5", false],
    ]);
    const reading = await stateAt("tool_turn", 2_500);
    expect(reading.turn?.working).toBe(true);
    expect(reading.turn?.steps[0].result).not.toBeNull();
    expect(reading.turn?.steps[1].call?.tool).toBe("web.read");
    expect(reading.turn?.steps[1].progress?.message).toBe("Lecture de la page");
    expect(reading.turn?.steps[1].result).toBeNull();
    const state = await stateAt("tool_turn");
    expect(state.turn?.steps.every((s) => s.result !== null)).toBe(true);
    expect(state.turn?.text).toBe("Oui, dimanche de 9 h à 13 h, seulement le bassin sportif.");
    expect(state.turn?.working).toBe(false);
    expect(state.turn?.status).toBe("done");
    expect(state.turn?.latency?.firstWordMs).toBe(3_401);
    expect(state.speaking.value).toBe(false);
  });

  it("telemetry: the last tick is shown", async () => {
    expect((await stateAt("telemetry", 3_000)).telemetry?.gpuPercent).toBe(92.5);
    const state = await stateAt("telemetry");
    expect(state.telemetry?.gpuPercent).toBe(1);
    expect(state.telemetry?.contextMaxTokens).toBe(32_768);
  });

  it("reminder_notice: the notice opens, then the plugin closes it", async () => {
    const open = await stateAt("reminder_notice", 0);
    expect(open.notices.map((n) => n.text)).toEqual(["Rappel : appeler Paul."]);
    expect((await stateAt("reminder_notice")).notices).toEqual([]);
  });

  it("interrupted_turn: the next turn replaces the interrupted one", async () => {
    const interrupted = await stateAt("interrupted_turn", 3_200);
    expect(interrupted.turn?.status).toBe("interrupted");
    expect(interrupted.turn?.steps[0].progress?.progress).toBe(12);
    const state = await stateAt("interrupted_turn");
    expect(state.turn?.id).toBe("turn-5");
    expect(state.turn?.steps).toEqual([]);
    expect(state.turn?.status).toBe("done");
  });

  it("failed_turn: the error is kept, the model restarts", async () => {
    const failed = await stateAt("failed_turn", 1_100);
    expect(failed.turn?.status).toBe("failed");
    expect(failed.turn?.error).toBe("Le modèle s'est arrêté. Redémarrage en cours.");
    expect(failed.model?.state).toBe("starting");
    expect((await stateAt("failed_turn")).model).toEqual({ state: "ready" });
  });
});

describe("apply", () => {
  const started: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "bonjour" } };

  it("ignores a repeated event and counts the lost ones", () => {
    const state = initialState();
    apply(state, envelope(1, started));
    apply(state, envelope(2, { type: "turn.delta", text: "a" }));
    apply(state, envelope(2, { type: "turn.delta", text: "a" }));
    expect(state.turn?.text).toBe("a");
    expect(state.lostEvents).toBe(0);
    apply(state, envelope(5, { type: "turn.delta", text: "b" }));
    expect(state.turn?.text).toBe("ab");
    expect(state.lostEvents).toBe(2);
    expect(state.seq).toBe(5);
  });

  it("ignores a late event of another turn", () => {
    const state = initialState();
    apply(state, envelope(1, started, "turn-2"));
    apply(state, envelope(2, { type: "turn.delta", text: "old" }, "turn-1"));
    apply(state, envelope(3, { type: "turn.working" }, "turn-1"));
    expect(state.turn?.text).toBe("");
    expect(state.turn?.working).toBe(false);
  });

  it("stops showing the wait at the first answer text", () => {
    const state = initialState();
    apply(state, envelope(1, started));
    apply(state, envelope(2, { type: "turn.working" }));
    apply(state, envelope(3, { type: "turn.delta", text: "Voilà" }));
    expect(state.turn?.working).toBe(false);
  });

  it("keeps when the voice started, not when it was said again", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "speech.state", speaking: true }, null));
    apply(state, envelope(2, { type: "speech.state", speaking: true }, null));
    expect(state.speaking).toEqual({ value: true, sinceMs: 1_001 });
  });

  it("stops showing the work once a card waits for the user", () => {
    const state = initialState();
    apply(state, envelope(1, started));
    apply(state, envelope(2, { type: "turn.working" }));
    apply(state, {
      ...envelope(3, {
        type: "permission.request",
        request: { plan: { id: "plan-1", calls: [], announcement: "", untrustedSources: [] }, always: "never", spokenYes: true, links: null },
      }),
    });
    expect(state.turn?.working).toBe(false);
    expect(state.turn?.status).toBe("waiting_permission");
  });

  it("closes a card only with the answer to its own plan", () => {
    const state = initialState();
    apply(state, envelope(1, started));
    apply(state, {
      ...envelope(2, {
        type: "permission.request",
        request: { plan: { id: "plan-1", calls: [], announcement: "", untrustedSources: [] }, always: "never", spokenYes: true, links: null },
      }),
    });
    apply(state, envelope(3, { type: "permission.decision", planId: "plan-0", decision: "deny", rejected: [] }));
    expect(state.turn?.permission?.plan.id).toBe("plan-1");
    expect(state.turn?.status).toBe("waiting_permission");
  });

  it("keeps where the first-launch journey stands", () => {
    const state = initialState();
    expect(state.onboarding).toBeNull();
    apply(state, envelope(1, { type: "onboarding.state", state: JOURNEY }, null));
    expect(state.onboarding).toEqual(JOURNEY);
  });

  it("shows a notice sent again once, at its new place", () => {
    const state = initialState();
    const notice = (id: string, text: string): Event => ({
      type: "notice",
      notice: { id, pluginId: null, level: "info", text, spoken: false, actions: [] },
    });
    apply(state, envelope(1, notice("n1", "a"), null));
    apply(state, envelope(2, notice("n2", "b"), null));
    apply(state, envelope(3, notice("n1", "c"), null));
    expect(state.notices.map((n) => n.text)).toEqual(["b", "c"]);
  });
});

describe("first word", () => {
  it("is the core's measure, from turn.first_word, before the turn ends", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } }));
    apply(state, envelope(2, { type: "turn.first_word", afterMs: 1_300 }));
    expect(state.turn?.firstWordMs).toBe(1_300);
    expect(state.turn?.latency).toBeNull();
  });

  it("stays when the turn ends before the voice spoke, and comes after it", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } }));
    apply(state, envelope(2, {
      type: "turn.ended",
      status: "done",
      latency: { firstTokenMs: 200, firstWordMs: null, totalMs: 400 },
      error: null,
    }));
    expect(state.turn?.firstWordMs).toBeNull();
    apply(state, envelope(3, { type: "turn.first_word", afterMs: 900 }));
    expect(state.turn?.firstWordMs).toBe(900);
  });

  it("is ignored for another turn than the one shown", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } }));
    apply(state, envelope(2, { type: "turn.first_word", afterMs: 900 }, "turn-0"));
    expect(state.turn?.firstWordMs).toBeNull();
  });
});

describe("an answer read aloud follows the voice", () => {
  const started: Event = { type: "turn.started", lang: "fr", input: { source: "text", text: "salut" } };
  const ended = (status: "done" | "interrupted"): Event => ({
    type: "turn.ended",
    status,
    latency: { firstTokenMs: 200, firstWordMs: null, totalMs: 400 },
    error: null,
  });

  function voicedTurn() {
    const state = initialState();
    apply(state, envelope(1, { type: "voice.output", enabled: true }, null));
    apply(state, envelope(2, started));
    apply(state, envelope(3, { type: "turn.delta", text: "Bonjour. Il fait beau." }));
    return state;
  }

  it("waits for the voice when the voice is on, not when it is off", () => {
    expect(voicedTurn().turn?.answer.voiced).toEqual({ reached: [], freeAtMs: null });
    const silent = initialState();
    apply(silent, envelope(1, { type: "voice.output", enabled: false }, null));
    apply(silent, envelope(2, started));
    expect(silent.turn?.answer.voiced).toBeNull();
  });

  it("places each sentence the voice starts, at the time it starts", () => {
    const state = voicedTurn();
    apply(state, envelope(4, { type: "speech.sentence", end: 8 }));
    apply(state, envelope(9, { type: "speech.sentence", end: 22 }));
    expect(state.turn?.answer.voiced?.reached).toEqual([
      { end: 8, atMs: 1_004 },
      { end: 22, atMs: 1_009 },
    ]);
  });

  it("keeps waiting for the voice after a turn done, until its voice stops", () => {
    const state = voicedTurn();
    apply(state, envelope(4, ended("done")));
    expect(state.turn?.answer.voiced?.freeAtMs).toBeNull();
    apply(state, envelope(5, { type: "speech.state", speaking: true }));
    apply(state, envelope(6, { type: "speech.state", speaking: false }));
    expect(state.turn?.answer.voiced?.freeAtMs).toBe(1_006);
  });

  it("shows the rest when the voice reads none of it", () => {
    const state = voicedTurn();
    apply(state, envelope(4, { type: "speech.sentence", end: null }));
    expect(state.turn?.answer.voiced?.freeAtMs).toBe(1_004);
  });

  it("shows the rest of a turn stopped", () => {
    const state = voicedTurn();
    apply(state, envelope(4, ended("interrupted")));
    expect(state.turn?.answer.voiced?.freeAtMs).toBe(1_004);
  });

  it("shows the rest when the voice is turned off", () => {
    const state = voicedTurn();
    apply(state, envelope(4, { type: "voice.output", enabled: false }, null));
    expect(state.turn?.answer.voiced?.freeAtMs).toBe(1_004);
  });

  it("ignores the voice of another turn", () => {
    const state = voicedTurn();
    apply(state, envelope(4, { type: "speech.sentence", end: 8 }, "turn-0"));
    apply(state, envelope(5, { type: "speech.state", speaking: false }, "turn-0"));
    expect(state.turn?.answer.voiced).toEqual({ reached: [], freeAtMs: null });
  });
});

describe("what a turn did last", () => {
  it("is text after a delta, work after a step, text again after the next delta", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "Bonjour" } }));
    expect(state.turn?.activity).toBe("none");
    apply(state, envelope(2, { type: "turn.delta", text: "Je regarde." }));
    expect(state.turn?.activity).toBe("text");
    apply(state, envelope(3, { type: "turn.working" }));
    expect(state.turn?.activity).toBe("work");
    apply(state, envelope(4, { type: "turn.delta", text: " Il fait beau." }));
    expect(state.turn?.activity).toBe("text");
    apply(state, envelope(5, { type: "tool.progress", callId: "call-1", message: null, progress: null, total: null }));
    expect(state.turn?.activity).toBe("work");
  });

  it("ignores another turn's events", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "Bonjour" } }));
    apply(state, envelope(2, { type: "turn.working" }, "turn-0"));
    expect(state.turn?.activity).toBe("none");
  });
});

describe("a card's answer", () => {
  const call = (id: string) => ({ id, pluginId: "p", tool: "t", arguments: {}, decision: null, summary: id });
  const plan = {
    id: "plan-x",
    announcement: "Je vais…",
    untrustedSources: [],
    calls: [
      { call: call("read"), summary: "lire", readOnly: true, reason: null, needsValidation: false, value: null, folder: null, always: "never" as const, connection: null },
      { call: call("run"), summary: "lancer", readOnly: false, reason: null, needsValidation: true, value: null, folder: null, always: "never" as const, connection: null },
      { call: call("send"), summary: "envoyer", readOnly: false, reason: null, needsValidation: true, value: null, folder: null, always: "never" as const, connection: null },
    ],
  };
  const asked = () => {
    const state = initialState();
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input: { source: "text", text: "x" } }));
    apply(state, envelope(2, { type: "tool.plan", plan }));
    apply(state, envelope(3, { type: "permission.request", request: { plan, always: "never", spokenYes: true, links: null } }));
    return state;
  };
  const refused = (callId: string) => ({ type: "tool.result" as const, result: { callId, content: [], outcome: "refused" as const, undo: null }, durationMs: null });
  const outcomes = (state: ReturnType<typeof asked>) => state.turn?.steps.map((s) => s.result?.outcome ?? null);

  it("a step is refused only when its tool.result says so, never by guessing", () => {
    const state = asked();
    apply(state, envelope(4, { type: "permission.decision", planId: "plan-x", decision: "deny", rejected: [] }));
    expect(outcomes(state)).toEqual([null, null, null]);
    apply(state, envelope(5, refused("send")));
    expect(outcomes(state)).toEqual([null, null, "refused"]);
  });

  it("closes a card when its turn ends while the card waits", () => {
    const state = asked();
    expect(state.turn?.permission?.plan.id).toBe("plan-x");
    apply(state, envelope(4, {
      type: "turn.ended",
      status: "interrupted",
      latency: { firstTokenMs: null, firstWordMs: null, totalMs: 0 },
      error: null,
    }));
    expect(state.turn?.status).toBe("interrupted");
    expect(state.turn?.permission).toBeNull();
  });
});

describe("listen.woke", () => {
  it("records each wake and its time, also when the state did not change", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "listen.state", state: "active" }, null));
    apply(state, envelope(2, { type: "listen.woke", source: "wake_word" }, null));
    expect(state.woke).toEqual({ value: "wake_word", sinceMs: 1_002 });
    apply(state, envelope(3, { type: "listen.woke", source: "shortcut" }, null));
    expect(state.woke).toEqual({ value: "shortcut", sinceMs: 1_003 });
    expect(state.listen).toEqual({ value: "active", sinceMs: 1_001 });
  });
});

describe("listen.partial", () => {
  it("shows the text being spoken and is cleared by an empty one, a turn or a listening change", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "listen.state", state: "active" }, null));
    apply(state, envelope(2, { type: "listen.partial", text: "bonjour" }, null));
    expect(state.partial).toBe("bonjour");
    apply(state, envelope(3, { type: "listen.partial", text: "bonjour toi" }, null));
    expect(state.partial).toBe("bonjour toi");
    apply(state, envelope(4, { type: "listen.partial", text: "" }, null));
    expect(state.partial).toBeNull();
    apply(state, envelope(5, { type: "listen.partial", text: "encore" }, null));
    apply(
      state,
      envelope(
        6,
        { type: "turn.started", lang: "fr", input: { source: "voice", text: "encore", lang: "fr" } },
        "t1",
      ),
    );
    expect(state.partial).toBeNull();
    apply(state, envelope(7, { type: "listen.partial", text: "autre" }, null));
    apply(state, envelope(8, { type: "listen.state", state: "paused" }, null));
    expect(state.partial).toBeNull();
  });

  it("is dropped by a snapshot, which does not carry it", () => {
    const state = initialState();
    apply(state, envelope(1, { type: "listen.partial", text: "bonjour" }, null));
    expect(state.partial).toBe("bonjour");
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", {
      import: "default",
      eager: true,
    });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    reload(state, feed);
    expect(state.partial).toBeNull();
  });
});

describe("the popups a plugin shows", () => {
  const surface: PopupSurface = {
    kind: "sources",
    question: "q",
    query: "q",
    answer: [],
    sources: [],
  };

  function shown(seq: number, id: string, privacy: PrivacyNote = "only_query_sent"): EventEnvelope {
    return envelope(
      seq,
      {
        type: "popup.shown",
        popupId: id,
        pluginId: "jarvis.websearch",
        surface,
        privacy,
      },
      null,
    );
  }

  it("keeps a popup from its shown event until the core closes it", () => {
    const state = initialState();
    apply(state, shown(1, "popup-1"));
    expect(state.popups).toHaveLength(1);
    expect(state.popups[0]?.id).toBe("popup-1");
    expect(state.popups[0]?.surface.kind).toBe("sources");
    expect(state.popups[0]?.privacy).toBe("only_query_sent");
    expect(state.popups[0]?.shownAtMs).toBe(1_001);
    expect(state.popups[0]?.closedAtMs).toBeNull();

    apply(state, envelope(2, { type: "popup.closed", popupId: "popup-1" }, null));
    expect(state.popups[0]?.closedAtMs).toBe(1_002);
  });

  it("ignores the close of a popup it does not hold", () => {
    const state = initialState();
    apply(state, shown(1, "popup-1"));
    apply(state, envelope(2, { type: "popup.closed", popupId: "popup-2" }, null));
    expect(state.popups[0]?.closedAtMs).toBeNull();
  });

  it("keeps the oldest popups from growing without end", () => {
    const state = initialState();
    for (let n = 1; n <= POPUPS_KEPT + 1; n++) apply(state, shown(n, `popup-${n}`));
    expect(state.popups).toHaveLength(POPUPS_KEPT);
    expect(state.popups[0]?.id).toBe("popup-2");
    expect(state.popups.at(-1)?.id).toBe(`popup-${POPUPS_KEPT + 1}`);
  });
});

describe("the snapshot a HUD starts from", () => {
  it("carries the first-launch journey, so the window opens on it", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();

    reload(state, { ...feed, status: { ...feed.status, onboarding: JOURNEY } });

    expect(state.onboarding).toEqual(JOURNEY);
  });

  it("carries what comes next, published only when it changes", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();
    const upcoming = { atMs: 2_000, title: "Appeler Alex" };

    reload(state, { ...feed, status: { ...feed.status, upcoming } });

    expect(state.upcoming).toEqual(upcoming);
  });

  it("carries the weather, as `weather.changed` does, until it says none", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();
    const weather = { place: "Lyon, France", temperatureC: 4, sky: "rain" as const, readAtMs: 2_000 };

    reload(state, { ...feed, status: { ...feed.status, weather } });
    expect(state.weather).toEqual(weather);

    apply(state, envelope(feed.seq + 1, { type: "weather.changed", reading: null }, null));
    expect(state.weather).toBeNull();
  });

  it("counts as a possible restart of the model server: the lost events may hold one", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();

    reload(state, feed);

    expect(state.modelRestarts).toBe(1);
  });

  it("closes open popups and clears event-only maps when events were lost", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();
    const surface: PopupSurface = { kind: "sources", question: "q", query: "q", answer: [], sources: [] };
    const folder: ModelsFolderState = {
      folder: { folder: "/data/models", sizeBytes: 100, freeBytes: 500, present: true, isDefault: true },
      moving: { phase: "idle" },
    };

    apply(state, envelope(1, { type: "popup.shown", popupId: "p-closed", pluginId: "jarvis.websearch", surface, privacy: "only_query_sent" }, null));
    apply(state, envelope(2, { type: "popup.closed", popupId: "p-closed" }, null));
    apply(state, envelope(3, { type: "popup.shown", popupId: "p-open", pluginId: "jarvis.websearch", surface, privacy: "only_query_sent" }, null));
    apply(state, envelope(4, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "running" } }, null));
    apply(state, envelope(5, { type: "connection.state", connectionId: "c1", state: { status: "connected", tools: [] } }, null));
    apply(state, envelope(6, { type: "modelsFolder.state", state: folder }, null));
    apply(state, envelope(7, { type: "voice.level", input: 42, output: 10 }, null));

    reload(state, feed);

    // The popup already closed keeps its first close time; the open one closes at the snapshot's time.
    expect(state.popups[0]?.closedAtMs).toBe(1_002);
    expect(state.popups[1]?.closedAtMs).toBe(feed.tsMs);
    expect(frameMotion({ openedAtMs: state.popups[1]!.shownAtMs, closedAtMs: state.popups[1]!.closedAtMs }, feed.tsMs, true).present).toBe(false);
    expect(frameMotion({ openedAtMs: state.popups[1]!.shownAtMs, closedAtMs: state.popups[1]!.closedAtMs }, feed.tsMs + LEAVE.durationMs, false).present).toBe(false);
    expect(state.plugins).toEqual({});
    expect(state.connections).toEqual({});
    expect(state.modelsFolder).toBeNull();
    // What no screen re-reads keeps its last value until its next event.
    expect(state.levels).toEqual({ input: 42, output: 10, atMs: 1_007 });

    // A second lag snapshot at the same millisecond still produces a fresh marker object.
    const first = state.reloaded;
    reload(state, { ...feed, seq: feed.seq + 10 });
    expect(state.reloaded).not.toBeNull();
    expect(state.reloaded).not.toBe(first);
  });

  it("keeps popups, plugins, connections and the models folder when no event was lost", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();
    const surface: PopupSurface = { kind: "sources", question: "q", query: "q", answer: [], sources: [] };
    const folder: ModelsFolderState = {
      folder: { folder: "/data/models", sizeBytes: 100, freeBytes: 500, present: true, isDefault: true },
      moving: { phase: "idle" },
    };

    apply(state, envelope(1, { type: "popup.shown", popupId: "p-open", pluginId: "jarvis.websearch", surface, privacy: "only_query_sent" }, null));
    apply(state, envelope(2, { type: "plugin.state", pluginId: "jarvis.files", state: { status: "running" } }, null));
    apply(state, envelope(3, { type: "connection.state", connectionId: "c1", state: { status: "connected", tools: [] } }, null));
    apply(state, envelope(4, { type: "modelsFolder.state", state: folder }, null));

    reload(state, { ...feed, missed: 0 });

    expect(state.reloaded).toBeNull();
    expect(state.popups[0]?.closedAtMs).toBeNull();
    expect(state.plugins).toEqual({ "jarvis.files": { status: "running" } });
    expect(state.connections).toEqual({ c1: { status: "connected", tools: [] } });
    expect(state.modelsFolder).toEqual(folder);
  });
});

describe("the telemetry's history", () => {
  it("keeps the last minute of ticks, for the curves", async () => {
    // 55 ticks at rest, one a second: all inside the minute.
    expect((await stateAt("indicators", 54_000)).history).toHaveLength(55);
    const end = await stateAt("indicators");
    const [oldest, newest] = [end.history[0], end.history.at(-1)!];
    expect(newest.atMs - oldest.atMs).toBeLessThan(HISTORY_MS);
    // The first ticks went out of the minute.
    expect(oldest.atMs).toBeGreaterThan(10_000);
    expect(newest.tokensPerSecond).toBe(end.telemetry?.tokensPerSecond);
  });
});

describe("recent exchanges of the open conversation", () => {
  const ended: Event = {
    type: "turn.ended",
    status: "done",
    latency: { firstTokenMs: 100, firstWordMs: null, totalMs: 200 },
    error: null,
  };

  function runTurn(state: ReturnType<typeof initialState>, seq: number, id: string, request: string, answer: string): number {
    apply(state, envelope(seq, { type: "turn.started", lang: "fr", input: { source: "text", text: request } }, id));
    if (answer !== "") apply(state, envelope(seq + 1, { type: "turn.delta", text: answer }, id));
    apply(state, envelope(seq + 2, ended, id));
    return seq + 3;
  }

  it("adds each answered turn on turn.ended, skips empty ones, and excludes the turn shown at the bottom", () => {
    const state = initialState();
    let seq = 1;
    for (let i = 1; i <= 6; i++) seq = runTurn(state, seq, `t${i}`, `q${i}`, `r${i}`);
    // A turn with no answer is skipped.
    seq = runTurn(state, seq, "t-empty", "vide ?", "   ");

    // Bottom shows t-empty; the right column keeps the 5 newest answered exchanges.
    expect(visibleExchanges(state.exchanges, state.turn?.id ?? null).map((e) => e.turnId)).toEqual([
      "t2",
      "t3",
      "t4",
      "t5",
      "t6",
    ]);
    // When t6 is shown at the bottom, it is excluded and the 5 earlier ones show.
    expect(visibleExchanges(state.exchanges, "t6").map((e) => e.turnId)).toEqual(["t1", "t2", "t3", "t4", "t5"]);
    expect(visibleExchanges(state.exchanges, "t6")).toHaveLength(RECENT_EXCHANGES_MAX);
  });

  it("loads answered exchanges from a snapshot, replaces instead of merging, and never duplicates a turnId", () => {
    const feeds = import.meta.glob<Feed>("../protocol/fixtures/feed/*.json", { import: "default", eager: true });
    const feed = feeds["../protocol/fixtures/feed/snapshot_mid_turn.json"];
    if (feed?.kind !== "snapshot") throw new Error("no snapshot fixture");
    const state = initialState();
    // Pre-existing stale exchange must be replaced, not merged.
    apply(state, envelope(1, { type: "session.changed", exchanges: [{ turnId: "old", request: "old", answer: "old", lang: "fr" }] }, null));

    reload(state, feed);
    // In snapshot_mid_turn, turn 1 is done ("Quelle heure est-il ?") and turn 2 is running.
    expect(state.exchanges).toEqual([
      { turnId: "019af3c2-6f00-7c4e-9b1a-3f2e8d6c4b21", request: "Quelle heure est-il ?", answer: "Il est 9 h 30.", lang: "fr" },
    ]);
    // Replaying the same turn's end never duplicates it by turnId.
    const nextSeq = feed.seq + 1;
    state.turn = {
      ...state.turn!,
      id: "019af3c2-6f00-7c4e-9b1a-3f2e8d6c4b21",
      input: { source: "text", text: "Quelle heure est-il ?" },
      text: "Il est 9 h 30.",
    };
    apply(state, envelope(nextSeq, ended, "019af3c2-6f00-7c4e-9b1a-3f2e8d6c4b21"));
    expect(state.exchanges).toHaveLength(1);
  });

  it("names the files sent with no text", () => {
    const state = initialState();
    const input = { source: "text" as const, text: "", attachments: ["C:\\a\\cours.pdf", "/b/fiche.txt"] };
    apply(state, envelope(1, { type: "turn.started", lang: "fr", input }, "t1"));
    apply(state, envelope(2, { type: "turn.delta", text: "Deux cours." }, "t1"));
    apply(state, envelope(3, ended, "t1"));
    expect(state.exchanges[0]?.request).toBe("cours.pdf, fiche.txt");
  });

  it("a_deleted_session_leaves_no_exchange", () => {
    const state = initialState();
    let seq = runTurn(state, 1, "t1", "Bonjour", "Salut.");
    seq = runTurn(state, seq, "t2", "Météo ?", "Soleil.");
    expect(visibleExchanges(state.exchanges, state.turn?.id ?? null)).toHaveLength(1);

    apply(state, envelope(seq, { type: "session.changed", exchanges: [] }, null));
    expect(state.exchanges).toEqual([]);
    expect(visibleExchanges(state.exchanges, state.turn?.id ?? null)).toEqual([]);
  });

  it("replaces exchanges when a past session is resumed", () => {
    const state = initialState();
    const seq = runTurn(state, 1, "t1", "Un", "Deux");
    const resumed = [{ turnId: "r1", request: "Ancienne", answer: "Réponse.", lang: "fr" as const }];
    apply(state, envelope(seq, { type: "session.changed", exchanges: resumed }, null));
    expect(state.exchanges).toEqual(resumed);
    expect(visibleExchanges(state.exchanges, state.turn?.id ?? null)).toEqual(resumed);
  });
});
