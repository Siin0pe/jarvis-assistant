import { describe, expect, it } from "vitest";
import { stateAt } from "../../stores/replayed";
import { coreCenter, coreMode } from "./mode";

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
  it("says each state in words, with its own caption", async () => {
    const cases: [string, number, string, string][] = [
      ["rest", Infinity, "Au repos", "Dis « Jarvis » pour commencer"],
      ["paused", Infinity, "En pause", "La conversation est gardée"],
      ["listening", 1_000, "Je t'écoute", "Parle, je suis là"],
      ["thinking", Infinity, "Je réfléchis", "La réponse arrive"],
      ["speaking", Infinity, "Je parle", "Dis « stop » pour m'arrêter"],
      ["permission_ask", 1_000, "Jarvis attend ta réponse", "Dis « oui » ou « non »"],
    ];
    for (const [fixture, atMs, title, caption] of cases) {
      const state = await stateAt(fixture, atMs);
      expect(coreCenter(state, coreMode(state)), fixture).toEqual({ title, caption });
    }
  });

  it("never shows the first word's latency, even once the core measured it", async () => {
    const state = await stateAt("speaking");
    expect(state.turn?.firstWordMs).not.toBeNull();
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Je parle", caption: "Dis « stop » pour m'arrêter" });
  });

  it("names the step the core runs while Jarvis thinks", async () => {
    const searching = await stateAt("tool_turn", 1_500);
    expect(coreCenter(searching, coreMode(searching))).toEqual({
      title: "Je réfléchis",
      caption: "Chercher les horaires de la piscine",
    });
    const reading = await stateAt("tool_turn", 2_500);
    expect(coreCenter(reading, coreMode(reading)).caption).toBe("Lire la page de la piscine");
  });

  it("goes back to the state's caption once the step ended", async () => {
    const state = await stateAt("tool_turn", 3_000);
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Je réfléchis", caption: "La réponse arrive" });
  });

  it("names no step at rest after a turn", async () => {
    const state = await stateAt("full_turn");
    expect(coreCenter(state, coreMode(state))).toMatchObject({ title: "Je t'écoute" });
  });
});
