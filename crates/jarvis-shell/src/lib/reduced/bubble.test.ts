import { describe, expect, it } from "vitest";
import { emptyAnswer } from "../stores/answer";
import { loadFixture } from "../demo/fixtures";
import { apply, initialState, type HudState } from "../stores/hud";
import { texts } from "../texts";
import { bubbleOf, isAlert } from "./bubble";

/** The bubble's text after replaying `bubble_states` up to `atMs`. */
async function textAt(atMs: number): Promise<string | null> {
  const events = await loadFixture("bubble_states");
  if (events === null) throw new Error("no fixture bubble_states");
  const state = initialState();
  for (const e of events) if (e.tsMs - events[0].tsMs <= atMs) apply(state, e);
  const bubble = bubbleOf(state);
  return bubble === null ? null : texts.bubble[bubble];
}

function state(change: (s: HudState) => void): HudState {
  const s = initialState();
  change(s);
  return s;
}

describe("the bubble follows the core's states", () => {
  it.each([
    [0, "Le modèle démarre"],
    [800, null],
    [1_300, "Je t'écoute"],
    [1_900, null],
    [2_300, "Je m'en occupe"],
    [3_200, null],
    [3_900, "Je t'écoute"],
    [4_400, null],
    [4_900, "En pause"],
    [5_600, null],
    [6_000, "Le modèle est en panne"],
  ])("at %i ms: %s", async (atMs, text) => {
    expect(await textAt(atMs)).toBe(text);
  });

  it("is hidden before the core said anything", () => {
    expect(bubbleOf(initialState())).toBeNull();
  });

  it("puts a model that cannot answer before everything, as an alert", () => {
    const s = state((s) => {
      s.listen = { value: "active", sinceMs: 0 };
      s.model = { state: "degraded", reason: "slow" };
    });
    expect(bubbleOf(s)).toBe("modelDegraded");
    expect(isAlert("modelDegraded")).toBe(true);
    expect(isAlert("listening")).toBe(false);
  });

  it("says a download is under way", () => {
    const s = state((s) => {
      s.model = { state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: null };
    });
    expect(bubbleOf(s)).toBe("modelDownloading");
  });

  it("drops « working » once the turn ended", () => {
    const s = state((s) => {
      s.listen = { value: "idle", sinceMs: 0 };
      s.turn = {
        id: "t",
        input: { source: "text", text: "x" },
        text: "",
        status: "done",
        working: true,
        answer: emptyAnswer(),
        activity: "none",
        firstWordMs: null,
        permissionAtMs: null,
        decidedAtMs: null,
        startedAtMs: 0,
        endedAtMs: 1,
        latency: null,
        error: null,
        plan: null,
        steps: [],
        permission: null,
        decision: null,
      };
    });
    expect(bubbleOf(s)).toBeNull();
  });

  it("says nothing while a turn is answered, voice off included", () => {
    const s = state((s) => {
      s.listen = { value: "active", sinceMs: 0 };
      s.turn = {
        id: "t",
        input: { source: "text", text: "x" },
        text: "Demain",
        status: "running",
        working: false,
        answer: emptyAnswer(),
        activity: "none",
        firstWordMs: null,
        permissionAtMs: null,
        decidedAtMs: null,
        startedAtMs: 0,
        endedAtMs: null,
        latency: null,
        error: null,
        plan: null,
        steps: [],
        permission: null,
        decision: null,
      };
    });
    expect(bubbleOf(s)).toBeNull();
    s.turn!.status = "waiting_permission";
    expect(bubbleOf(s)).toBe("listening");
  });

  it("has a text for every key", () => {
    for (const text of Object.values(texts.bubble)) expect(text.trim()).not.toBe("");
  });
});
