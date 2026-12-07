import { describe, expect, it } from "vitest";
import { loadFixture } from "../../demo/fixtures";
import { apply, initialState, type HudState } from "../../stores/hud";
import { coreCenter, coreMode } from "./mode";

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

describe("coreMode", () => {
  it("names the state of each fixture as the orb does", async () => {
    expect(coreMode(await stateAt("rest"))).toBe("rest");
    expect(coreMode(await stateAt("paused"))).toBe("paused");
    expect(coreMode(await stateAt("listening", 1_000))).toBe("listening");
    expect(coreMode(await stateAt("thinking"))).toBe("thinking");
    expect(coreMode(await stateAt("speaking"))).toBe("speaking");
    expect(coreMode(await stateAt("permission_ask", 1_000))).toBe("waiting");
  });

  it("keeps a card that waits above Jarvis's voice asking for it", async () => {
    const state = await stateAt("permission_ask", 1_000);
    state.speaking = { value: true, sinceMs: 0 };
    expect(coreMode(state)).toBe("waiting");
  });

  it("goes back to listening once the turn ended and the voice stopped", async () => {
    expect(coreMode(await stateAt("full_turn"))).toBe("listening");
  });
});

describe("coreCenter", () => {
  it("shows the first word's latency the core measured, in French", async () => {
    const state = await stateAt("speaking");
    expect(coreCenter(state, coreMode(state))).toEqual({ kind: "latency", seconds: "1,3" });
  });

  it("shows a sentence until the core measured the first word", async () => {
    const state = await stateAt("thinking");
    expect(coreCenter(state, "thinking")).toMatchObject({ kind: "phrase", title: "Je réfléchis" });
  });

  it("shows a sentence at rest, even after a measured turn", async () => {
    const state = await stateAt("full_turn");
    expect(state.turn?.firstWordMs).toBe(780);
    expect(coreCenter(state, coreMode(state))).toMatchObject({ kind: "phrase", title: "Je t'écoute" });
  });

  it("shows no latency while Jarvis says another turn's words", async () => {
    const state = await stateAt("full_turn");
    state.speaking = { value: true, sinceMs: 0 };
    state.speechTurn = "repeat-1";
    expect(coreCenter(state, coreMode(state))).toMatchObject({ kind: "phrase", title: "Jarvis parle" });
  });

  it("asks for the answer while a card waits", async () => {
    const state = await stateAt("permission_ask", 1_000);
    expect(coreCenter(state, "waiting")).toMatchObject({ kind: "phrase", title: "Jarvis attend ta réponse" });
  });
});
