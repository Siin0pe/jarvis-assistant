// What the model section shows from the core's answers (JAR-150).
import { describe, expect, it } from "vitest";
import type { ModelProfile } from "../protocol/ModelProfile";
import { modelStatus, profileCard, refusalText, vramLine } from "./model";

const profile = (over: Partial<ModelProfile>): ModelProfile => ({
  name: "standard",
  kind: "standard",
  baseUrl: "http://127.0.0.1:8080",
  model: "Qwen3.8-27B-Q4_K_M.gguf",
  mmproj: null,
  ctxSize: 32768,
  local: true,
  ...over,
});

const tick = (vramUsedMib: number | null, vramTotalMib: number | null) => ({
  vramUsedMib,
  vramTotalMib,
  gpuPercent: null,
  tokensPerSecond: null,
  lastFirstWordMs: null,
  cpuPercent: null,
  lastFirstTokenMs: null,
  contextUsedTokens: 0,
  contextMaxTokens: 32768,
});

describe("profileCard", () => {
  it("titles a profile by its kind and describes the model it runs", () => {
    expect(profileCard(profile({}))).toEqual({
      value: "standard",
      title: "Standard",
      description: "Qwen3.8-27B-Q4_K_M. Pour une carte graphique de 16 Go ou plus.",
    });
  });

  it("names a profile whose name is not its kind's", () => {
    expect(profileCard(profile({ name: "nuit", kind: "light", model: "small.gguf" })).title).toBe("Léger (nuit)");
  });

  it("shows a GGUF file the user brought by its name and where it is", () => {
    const card = profileCard(
      profile({ name: "custom", model: "mon-modele.gguf", modelPath: "/home/me/Modeles/mon-modele.gguf" }),
    );
    expect(card).toEqual({
      value: "custom",
      title: "mon-modele",
      description: "Modèle apporté : /home/me/Modeles/mon-modele.gguf",
    });
  });
});

describe("vramLine", () => {
  it("says the graphics memory in gigabytes, as the mockup", () => {
    expect(vramLine(tick(14540, 24576))).toBe("Mémoire graphique utilisée : 14,2 Go sur 24");
  });

  it("is hidden while either value is unknown", () => {
    expect([vramLine(null), vramLine(tick(null, 24576)), vramLine(tick(14540, null))]).toEqual([null, null, null]);
  });

  it("shows a zero, which is known", () => {
    expect(vramLine(tick(0, 24576))).toBe("Mémoire graphique utilisée : 0 Go sur 24");
  });
});

describe("modelStatus", () => {
  it("says nothing while the model runs or before the core reports", () => {
    expect([modelStatus(null), modelStatus({ state: "ready" })]).toEqual([null, null]);
  });

  it("shows the restart of a profile switch", () => {
    expect(modelStatus({ state: "starting" })).toEqual({ kind: "progress", text: "Le modèle redémarre…" });
  });

  it("shows a download's share only when its size is known", () => {
    expect(modelStatus({ state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: 4 })).toMatchObject({ share: 0.25 });
    expect(modelStatus({ state: "downloading", file: "m.gguf", doneBytes: 1, totalBytes: null })).toMatchObject({ share: undefined });
  });

  it("reports a server that is down, and what brings it back", () => {
    expect(modelStatus({ state: "down", reason: "gave up after 3 restarts" })).toEqual({
      kind: "problem",
      text: "Le modèle ne répond plus. Choisis un autre modèle, ou relance Jarvis.",
    });
  });
});

describe("refusalText", () => {
  it("explains the core's refusals of a switch", () => {
    expect(refusalText({ code: "invalid_argument", reason: "a model switch is already running" })).toBe(
      "Un changement de modèle est déjà en cours.",
    );
    expect(refusalText({ code: "unknown_profile", profile: "nuit" })).toBe("Le profil « nuit » n'existe plus.");
    expect(refusalText({ code: "model_unavailable" })).toBe("Le changement n'a pas pu se faire. Réessaie dans un instant.");
  });
});
