// What the model section shows from the core's answers.
import { describe, expect, it } from "vitest";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { CatalogueModel } from "../protocol/CatalogueModel";
import { modelStatus, profileCard, refusalText } from "./model";

const profile = (over: Partial<ModelProfile>): ModelProfile => ({
  name: "bureau",
  origin: { kind: "manual" },
  baseUrl: "http://127.0.0.1:8080",
  model: "Qwen3.8-27B-Q4_K_M.gguf",
  mmproj: null,
  ctxSize: 32768,
  local: true,
  ...over,
});

describe("profileCard", () => {
  it("shows a profile of the catalogue as the model step does, never its id", () => {
    const qwen4: CatalogueModel = {
      profile: "16gb-qwen4",
      name: "Qwen4-35B-A3B",
      downloadBytes: 37_912_595_968,
      vramMib: 15_360,
      cardGib: 16,
      strength: "fastLarge",
      fits: true,
    };
    const catalogueProfile = profile({
      name: "16gb-qwen4",
      origin: { kind: "catalogue", modelId: "qwen4-35b-a3b-gsq-iq3-xxs" },
      model: "Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf",
    });
    const card = profileCard(catalogueProfile, [qwen4]);
    expect(card).toEqual({
      value: "16gb-qwen4",
      title: "Grand et rapide",
      description:
        "Le même modèle que « Le plus grand », compressé pour une carte de 16 Go ; une table lue sur le disque alourdit son téléchargement. Qwen4-35B-A3B · Téléchargement 37,9 Go",
    });
    expect(`${card.title} ${card.description}`).not.toContain("16gb");

    // Without the catalogue list, falls back to the model file name, never the id.
    const fallback = profileCard(catalogueProfile);
    expect(fallback).toEqual({
      value: "16gb-qwen4",
      title: "Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002",
      description: "Modèle local",
    });
  });

  it("shows a manual profile by the name the user gave it and its model file", () => {
    expect(profileCard(profile({ name: "nuit", model: "small.gguf" }))).toEqual({
      value: "nuit",
      title: "nuit",
      description: "small",
    });
  });

  it("shows a GGUF file the user brought by its name", () => {
    const card = profileCard(
      profile({
        name: "custom",
        origin: { kind: "brought", modelPath: "/home/me/Modeles/mon-modele.gguf" },
        model: "mon-modele.gguf",
      }),
    );
    expect(card).toEqual({
      value: "custom",
      title: "mon-modele",
      description: "Ton modèle",
    });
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
      text: "Le modèle ne répond plus : choisis-en un autre, ou relance Jarvis.",
    });
  });
});

describe("refusalText", () => {
  it("explains the core's refusals of a switch", () => {
    expect(refusalText({ code: "invalid_argument", reason: "a model switch is already running" })).toBe(
      "Un changement de modèle est déjà en cours.",
    );
    expect(refusalText({ code: "unknown_profile", profile: "nuit" })).toBe("Le modèle « nuit » n'existe plus.");
    expect(refusalText({ code: "model_unavailable" })).toBe("Le changement n'a pas pu se faire. Réessaie dans un instant.");
  });
});
