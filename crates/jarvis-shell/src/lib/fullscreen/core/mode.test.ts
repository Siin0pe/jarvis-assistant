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
      ["listening", 1_000, "Je t'écoute", "Parle, je suis là"],
      ["thinking", Infinity, "Je réfléchis", null],
      ["speaking", Infinity, "Je te réponds", "Dis « stop » pour m'arrêter"],
      ["permission_ask", 1_000, "Jarvis attend ta réponse", "Dis « oui » ou « non »"],
      ["permission_untrusted", 4_000, "Jarvis attend ta réponse", "Dis « non », ou réponds sur la carte"],
      ["model_down", 2_500, "Modèle en panne", "Choisis un autre modèle"],
      ["model_starting", 2_000, "Je m'éveille", "Le modèle démarre"],
    ];
    for (const [fixture, atMs, title, caption] of cases) {
      const state = await stateAt(fixture, atMs);
      expect(coreCenter(state, coreMode(state)), fixture).toEqual({ title, caption });
    }
  });

  it("never asks for the voice while the microphone is closed", async () => {
    const cut = await stateAt("microphone_modes", 1_500);
    expect(coreCenter(cut, coreMode(cut))).toEqual({ title: "Micro coupé", caption: "Tu peux encore écrire" });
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
      title: "Jarvis attend ta réponse",
      caption: "Réponds sur la carte",
    });
  });

  it("says what stops Jarvis from hearing before it invites to speak", async () => {
    const state = await stateAt("rest");
    state.voice = { state: "no_device" };
    expect(coreCenter(state, coreMode(state))).toEqual({
      title: "Aucun micro",
      caption: "Branche un micro, ou écris ta demande",
    });
    state.voice = { state: "failed", reason: "gave up" };
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Voix indisponible", caption: "Écris ta demande" });
  });

  it("asks for Space to refuse a card that takes no spoken « oui » in push to talk", async () => {
    const state = await stateAt("permission_untrusted", 4_000);
    state.voiceMode = "ptt";
    expect(coreCenter(state, coreMode(state)).caption).toBe("Dis « non », Espace maintenu");
  });

  it("gives the percentage of a download under way", async () => {
    const state = await stateAt("model_starting", 2_000);
    state.model = { state: "downloading", file: "model.gguf", doneBytes: 42, totalBytes: 100 };
    expect(coreCenter(state, coreMode(state)).caption).toBe("Téléchargement du modèle : 42 %");
    state.model = { state: "stopped" };
    state.models = {
      phase: "running",
      items: [
        { modelId: "llm", part: "language", lang: null, status: { state: "downloading" }, doneBytes: 7, totalBytes: 10 },
      ],
      doneBytes: 27,
      totalBytes: 100,
      remainingMs: null,
      error: null,
    };
    // The language model's share, not the whole installation's.
    expect(coreCenter(state, coreMode(state)).caption).toBe("Téléchargement du modèle : 70 %");
    state.models.items[0].status = { state: "waiting" };
    expect(coreCenter(state, coreMode(state)).caption).toBe("Le modèle démarre");
    state.models.items[0].status = { state: "failed", failure: "server" };
    expect(coreCenter(state, coreMode(state)).caption).toBeNull();
    state.models.items[0].status = { state: "downloading" };
    state.models.phase = "paused";
    expect(coreCenter(state, coreMode(state)).caption).toBeNull();
  });

  it("points to the steps shown beside the core while Jarvis thinks", async () => {
    const state = await stateAt("thinking");
    expect(coreCenter(state, "thinking", true).caption).toBe("Regarde à droite ce que je fais");
    expect(coreCenter(state, "thinking").caption).toBeNull();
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
    // Speaking, not working: tools that run read as « Je réfléchis », as on the orb.
    const turn = state.turn!;
    turn.working = false;
    turn.activity = "text";
    state.speaking = { value: true, sinceMs: 0 };
    state.speechTurn = "repeat-1";
    expect(coreCenter(state, coreMode(state))).toEqual({ title: "Je te réponds", caption: "Dis « stop » pour m'arrêter" });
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
