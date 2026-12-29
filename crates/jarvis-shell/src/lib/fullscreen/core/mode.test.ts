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
    expect(coreMode(await stateAt("model_starting", 1_000))).toBe("waking");
  });

  it("wakes up while the model loads, then rests once it is ready", async () => {
    expect(coreMode(await stateAt("model_starting", 5_000))).toBe("waking");
    expect(coreMode(await stateAt("model_starting"))).toBe("rest");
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
    const cases: [string, number, string, string | null][] = [
      ["rest", Infinity, "Au repos", "Dis « Jarvis » pour commencer"],
      ["paused", Infinity, "En pause", "Dis « Jarvis » pour reprendre"],
      ["listening", 1_000, "Je t'écoute", "Parle"],
      ["thinking", Infinity, "Je réfléchis", null],
      ["speaking", Infinity, "Je parle", "Dis « stop » pour m'arrêter"],
      ["permission_ask", 1_000, "J'attends ta réponse", "Dis « oui » ou « non »"],
    ];
    for (const [fixture, atMs, title, caption] of cases) {
      const state = await stateAt(fixture, atMs);
      expect(coreCenter(state, coreMode(state)), fixture).toEqual({ title, caption });
    }
  });

  it("never asks for the voice while the microphone is closed", async () => {
    const cut = await stateAt("microphone_modes", 1_500);
    expect(coreCenter(cut, coreMode(cut))).toEqual({ title: "Micro coupé", caption: "Rétablis-le pour me parler" });
    const open = await stateAt("microphone_modes", 3_000);
    expect(coreCenter(open, coreMode(open)).caption).toBe("Dis « Jarvis » pour commencer");
    const held = await stateAt("microphone_modes");
    expect(coreCenter(held, coreMode(held)).caption).toBe("Maintiens Espace pour parler");
    // A state with nothing to say to the voice keeps its words.
    expect(coreCenter(cut, "thinking")).toEqual({ title: "Je réfléchis", caption: null });
  });

  it("says why a spoken answer is not heard when a card waits and the microphone is cut", async () => {
    const state = await stateAt("permission_ask", 1_000);
    state.voiceMode = "muted";
    expect(coreCenter(state, coreMode(state))).toEqual({
      title: "J'attends ta réponse",
      caption: "Micro coupé : réponds sur la carte",
    });
  });

  it("names the step the core runs while Jarvis thinks", async () => {
    const searching = await stateAt("tool_turn", 1_500);
    expect(coreCenter(searching, coreMode(searching))).toEqual({
      title: "Je réfléchis",
      caption: "Chercher les horaires de la piscine",
      captionLang: "fr",
    });
    const reading = await stateAt("tool_turn", 2_500);
    expect(coreCenter(reading, coreMode(reading)).caption).toBe("Lire la page de la piscine");
  });

  it("goes back to the state's caption once the step ended", async () => {
    const state = await stateAt("tool_turn", 3_000);
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Je réfléchis", caption: null });
  });

  it("finds a running step past the Activity panel's last rows", async () => {
    const state = await stateAt("tool_turn", 1_500);
    const turn = state.turn!;
    const planned = (n: number) => ({ ...turn.steps[0], id: `later-${n}`, summary: `étape ${n}`, call: null, durationMs: null });
    turn.steps.push(...Array.from({ length: 7 }, (_, n) => planned(n)));
    expect(coreCenter(state, "thinking").caption).toBe("Chercher les horaires de la piscine");
  });

  it("names no step of the running turn while Jarvis says another turn's words", async () => {
    const state = await stateAt("tool_turn", 1_500);
    state.speaking = { value: true, sinceMs: 0 };
    state.speechTurn = "repeat-1";
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Je parle", caption: "Dis « stop » pour m'arrêter" });
  });

  it("names no step the core gave no summary, only a tool id", async () => {
    const state = await stateAt("tool_turn", 1_500);
    const step = state.turn!.steps.find((s) => s.call !== null && s.result === null)!;
    step.summary = step.call!.tool;
    expect(coreCenter(state, "thinking").caption).toBeNull();
  });

  it("names no step at rest after a turn", async () => {
    const state = await stateAt("full_turn");
    expect(coreCenter(state, coreMode(state))).toMatchObject({ title: "Je t'écoute" });
  });
});
