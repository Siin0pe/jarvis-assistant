// What the model section shows from the core's answers and events.
import { describe, expect, it } from "vitest";
import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { Lang } from "../protocol/Lang";
import type { ModelFailure } from "../protocol/ModelFailure";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { ModelProfile } from "../protocol/ModelProfile";
import { cardState, modelStatus, profileCard, profileFiles, refusalText } from "./model";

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

const item = (
  modelId: string,
  part: ModelPart,
  status: ModelItemStatus,
  doneBytes = 0,
  totalBytes = 100,
  lang: Lang | null = null,
): ModelItem => ({ modelId, part, lang, status, doneBytes, totalBytes });

const install = (
  phase: InstallPhase,
  items: ModelItem[],
  remainingMs: number | null = null,
  error: ModelFailure | null = null,
): ModelInstall => ({
  phase,
  items,
  doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
  totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
  remainingMs,
  error,
});

describe("profileCard", () => {
  it("shows a profile of the catalogue as the model step does, never its id", () => {
    const qwen4: CatalogueModel = {
      profile: "16gb-qwen4",
      name: "Qwen4-35B-A3B",
      downloadBytes: 37_912_595_968,
      vramMib: 15_360,
      contextBytesPerToken: 10_880,
      cardGib: 16,
      strength: "fastLarge",
      fits: true,
      fitsDisk: true,
    };
    const catalogueProfile = profile({
      name: "16gb-qwen4",
      origin: { kind: "catalogue", modelId: "qwen4-35b-a3b-gsq-iq3-xxs" },
      model: "Qwen4-35B-A3B-GSQ-RCO-IQ3_XXS-00001-of-00002.gguf",
    });
    const card = profileCard(catalogueProfile, [qwen4]);
    expect(card).toEqual({
      value: "16gb-qwen4",
      title: "Qwen4-35B-A3B · 16 Go",
      description:
        "MoE rapide (3 B actifs), compressé pour 16 Go ; téléchargement plus lourd. 16 Go VRAM (ou dès 8 Go + RAM) · Téléchargement 37,9 Go",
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

describe("profileFiles", () => {
  const cat = profile({
    name: "12gb",
    origin: { kind: "catalogue", modelId: "qwen-9b-q8", mmprojId: "qwen-9b-vision" },
  });

  it("treats manual and brought profiles as ready without checking models.state", () => {
    expect(profileFiles(profile({ origin: { kind: "manual" } }), null)).toEqual({ kind: "ready" });
    expect(
      profileFiles(
        profile({ origin: { kind: "brought", modelPath: "/home/me/m.gguf" } }),
        install("checking", []),
      ),
    ).toEqual({ kind: "ready" });
  });

  it("reports checking when the list is missing, empty, checking, or still holds another model", () => {
    expect(profileFiles(cat, null)).toEqual({ kind: "checking" });
    expect(profileFiles(cat, install("checking", []))).toEqual({ kind: "checking" });
    expect(profileFiles(cat, install("ready", []))).toEqual({ kind: "checking" });
    // Still holds the old profile's model id, not `qwen-9b-q8`.
    expect(
      profileFiles(cat, install("ready", [item("qwen-9b-q4", "language", { state: "ready" }, 10, 10)])),
    ).toEqual({ kind: "checking" });
    // Language present but vision projector not listed yet.
    expect(
      profileFiles(cat, install("running", [item("qwen-9b-q8", "language", { state: "ready" }, 10, 10)])),
    ).toEqual({ kind: "checking" });
  });

  it("reports an unreadable models folder as a failed install, not checking", () => {
    expect(profileFiles(cat, install("failed", [], null, "folder"))).toEqual({
      kind: "install",
      badge: "error",
      install: {
        phase: "failed",
        items: [],
        doneBytes: 0,
        totalBytes: 0,
        remainingMs: null,
        error: "folder",
      },
    });
  });

  it("reports ready once every file of the profile is ready, even when another model failed", () => {
    const state = install("failed", [
      item("qwen-9b-q8", "language", { state: "ready" }, 100, 100),
      item("qwen-9b-vision", "vision", { state: "ready" }, 20, 20),
      item("voice-fr", "voice", { state: "failed", failure: "server" }, 0, 50, "fr"),
    ]);
    expect(profileFiles(cat, state)).toEqual({ kind: "ready" });
  });

  it("narrows totals and keeps remainingMs when only this profile downloads", () => {
    const lang = item("qwen-9b-q8", "language", { state: "downloading" }, 4_200_000_000, 18_000_000_000);
    const vision = item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 1_200_000_000);
    const voice = item("voice-fr", "voice", { state: "ready" }, 500_000_000, 500_000_000, "fr");
    const state = install("running", [lang, vision, voice], 180_000);

    expect(profileFiles(cat, state)).toEqual({
      kind: "install",
      badge: "working",
      install: {
        phase: "running",
        items: [lang, vision],
        doneBytes: 4_200_000_000,
        totalBytes: 19_200_000_000,
        remainingMs: 180_000,
        error: null,
      },
    });
  });

  it("silences remainingMs when another model is also downloading or waiting", () => {
    const lang = item("qwen-9b-q8", "language", { state: "downloading" }, 4_200_000_000, 18_000_000_000);
    const vision = item("qwen-9b-vision", "vision", { state: "ready" }, 1_200_000_000, 1_200_000_000);
    const voice = item("voice-fr", "voice", { state: "waiting" }, 0, 500_000_000, "fr");
    const state = install("running", [lang, vision, voice], 240_000);

    const files = profileFiles(cat, state);
    expect(files.kind).toBe("install");
    if (files.kind === "install") {
      expect(files.install.remainingMs).toBeNull();
      expect(files.install.doneBytes).toBe(5_400_000_000);
      expect(files.install.totalBytes).toBe(19_200_000_000);
    }
  });

  it("judges the badge by the profile's own files while the run goes on for others", () => {
    const voice = item("voice-fr", "voice", { state: "downloading" }, 0, 50, "fr");
    const failed = item("qwen-9b-q8", "language", { state: "failed", failure: "server" }, 4_000, 10_000);
    const queued = item("qwen-9b-q8", "language", { state: "waiting" }, 0, 10_000);
    const vision = item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 1_000);

    expect(profileFiles(cat, install("running", [failed, vision, voice]))).toMatchObject({ badge: "error" });
    expect(profileFiles(cat, install("running", [queued, vision, voice]))).toMatchObject({ badge: "waiting" });
  });

  it("maps paused and failed downloads to their badge and phase", () => {
    const paused = install("paused", [
      item("qwen-9b-q8", "language", { state: "waiting" }, 4_000, 10_000),
      item("qwen-9b-vision", "vision", { state: "waiting" }, 0, 2_000),
    ]);
    expect(profileFiles(cat, paused)).toMatchObject({
      kind: "install",
      badge: "waiting",
      install: { phase: "paused", remainingMs: null },
    });

    const failed = install("failed", [
      item("qwen-9b-q8", "language", { state: "failed", failure: "server" }, 4_000, 10_000),
      item("qwen-9b-vision", "vision", { state: "ready" }, 2_000, 2_000),
    ]);
    expect(profileFiles(cat, failed)).toMatchObject({
      kind: "install",
      badge: "error",
      install: { phase: "failed", remainingMs: null },
    });
  });
});

describe("cardState", () => {
  const cat = profile({
    name: "12gb",
    origin: { kind: "catalogue", modelId: "qwen-9b-q8" },
  });
  const manual = profile({ name: "standard", origin: { kind: "manual" } });

  it("never marks a catalogue card active while files are missing or downloading, even if the old server is ready", () => {
    expect(
      cardState(cat, { active: "12gb", pending: null, health: { state: "ready" }, install: install("checking", []) }),
    ).toEqual({ kind: "checking" });

    const downloading = install(
      "running",
      [item("qwen-9b-q8", "language", { state: "downloading" }, 10, 100)],
      60_000,
    );
    expect(
      cardState(cat, { active: "12gb", pending: null, health: { state: "ready" }, install: downloading }),
    ).toMatchObject({ kind: "downloading", badge: "working" });
  });

  it("holds loading after download finishes until the server leaves ready", () => {
    const readyFiles = install("ready", [item("qwen-9b-q8", "language", { state: "ready" }, 100, 100)]);
    expect(
      cardState(cat, {
        active: "12gb",
        pending: null,
        health: { state: "ready" },
        install: readyFiles,
        awaitingRestart: true,
      }),
    ).toEqual({ kind: "loading", text: "Chargement du modèle…" });

    expect(
      cardState(cat, {
        active: "12gb",
        pending: null,
        health: { state: "ready" },
        install: readyFiles,
        awaitingRestart: false,
      }),
    ).toEqual({ kind: "active" });
  });

  it("reports a server that stopped or is down on the active card once files are ready", () => {
    const readyFiles = install("ready", [item("qwen-9b-q8", "language", { state: "ready" }, 100, 100)]);
    expect(
      cardState(cat, { active: "12gb", pending: null, health: { state: "stopped" }, install: readyFiles }),
    ).toEqual({ kind: "problem", text: "Le modèle est arrêté." });
    expect(
      cardState(cat, { active: "12gb", pending: null, health: { state: "down", reason: "oom" }, install: readyFiles }),
    ).toEqual({
      kind: "problem",
      text: "Le modèle ne répond plus : choisis-en un autre, ou relance Jarvis.",
    });
  });

  it("moves an already-installed pending card directly to loading on starting, and drops active from the old card", () => {
    const other = profile({ name: "light", origin: { kind: "manual" } });
    expect(
      cardState(other, { active: "standard", pending: "light", health: { state: "ready" }, install: null }),
    ).toEqual({ kind: "pending" });
    expect(
      cardState(manual, { active: "standard", pending: "light", health: { state: "ready" }, install: null }),
    ).toEqual({ kind: "active" });

    expect(
      cardState(other, { active: "standard", pending: "light", health: { state: "starting" }, install: null }),
    ).toEqual({ kind: "loading", text: "Chargement du modèle…" });
    expect(
      cardState(manual, { active: "standard", pending: "light", health: { state: "starting" }, install: null }),
    ).toEqual({ kind: "idle" });
  });
});

describe("modelStatus", () => {
  it("says nothing while the model runs or before the core reports", () => {
    expect([modelStatus(null), modelStatus({ state: "ready" })]).toEqual([null, null]);
  });

  it("shows the model loading during a profile switch", () => {
    expect(modelStatus({ state: "starting" })).toEqual({ kind: "progress", text: "Chargement du modèle…" });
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
