// What the first launch shows of `models.state` (JAR-158): the rows per part
// and the whole's progress.
import { describe, expect, it } from "vitest";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelFailure } from "../protocol/ModelFailure";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { Lang } from "../protocol/Lang";
import type { ModelPart } from "../protocol/ModelPart";
import { canContinue, installRows, progressText, progressValue, remainingText, rowSize } from "./onboarding";
import { volumeText } from "./volume";

function item(part: ModelPart, status: ModelItemStatus, done = 0, total = 100, lang: Lang | null = null): ModelItem {
  return { modelId: `${part}-${lang ?? "model"}`, part, lang, status, doneBytes: done, totalBytes: total };
}

function install(phase: InstallPhase, items: ModelItem[], remainingMs: number | null = null, error: ModelFailure | null = null): ModelInstall {
  return {
    phase,
    items,
    doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
    totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
    remainingMs,
    error,
  };
}

const ready = (part: ModelPart, total = 100, lang: Lang | null = null) =>
  item(part, { state: "ready" }, total, total, lang);

/** The mockup's four rows at its instant. */
const mockup = install(
  "running",
  [
    item("language", { state: "downloading" }, 7_400_000_000, 11_600_000_000),
    item("vision", { state: "waiting" }, 0, 1_100_000_000),
    ready("listening", 475_276_334),
    ready("voice", 226_846_855, "fr"),
  ],
  180_000,
);

describe("installRows", () => {
  it("names the four parts of the mockup, a voice by its language", () => {
    expect(installRows(mockup).map((row) => [row.label, row.state])).toEqual([
      ["Modèle de langage", "working"],
      ["Vision (pour regarder l'écran)", "waiting"],
      ["Écoute et reconnaissance vocale", "ready"],
      ["Voix française", "ready"],
    ]);
  });

  it("has no row before the core lists the models", () => {
    expect(installRows(null)).toEqual([]);
    expect(installRows(install("checking", []))).toEqual([]);
  });

  it("makes a part working while one of its models downloads", () => {
    const rows = installRows(
      install("running", [
        ready("listening", 10),
        item("listening", { state: "downloading" }, 5, 20),
      ]),
    );
    expect(rows).toHaveLength(1);
    expect(rows[0].state).toBe("working");
  });

  it("shows a failure with what to do, over the other models of its part", () => {
    const rows = installRows(
      install("failed", [
        ready("listening", 10),
        item("listening", { state: "failed", failure: "server" }, 5, 20),
      ]),
    );
    expect(rows).toEqual([
      {
        key: "listening",
        label: "Écoute et reconnaissance vocale",
        state: "error",
        reason: "Le serveur de téléchargement ne répond pas. Vérifie ta connexion, puis réessaie.",
        doneBytes: 15,
        totalBytes: 30,
      },
    ]);
  });

  it("carries the bytes of each part, for the download step (JAR-268)", () => {
    const rows = installRows(mockup);
    expect(rows.map((row) => [row.doneBytes, row.totalBytes])).toEqual([
      [7_400_000_000, 11_600_000_000],
      [0, 1_100_000_000],
      [475_276_334, 475_276_334],
      [226_846_855, 226_846_855],
    ]);
  });

  it("keeps the English voice apart from the French one", () => {
    const rows = installRows(install("ready", [ready("voice", 10, "en"), ready("voice", 20, "fr")]));
    expect(rows.map((row) => row.label)).toEqual(["Voix française", "Voix anglaise"]);
    expect(rows.map((row) => row.key)).toEqual(["voice-fr", "voice-en"]);
  });
});

describe("the whole's progress", () => {
  it("writes the sizes as the mockup, « 8,1 Go sur 13,4 Go »", () => {
    expect(volumeText(8_100_000_000)).toBe("8,1 Go");
    expect(progressText(mockup)).toBe("8,1 Go sur 13,4 Go");
    expect(progressValue(mockup)).toBeCloseTo(8_102_123_189 / 13_402_123_189);
  });

  it("writes a part's bytes, and its size alone once it is installed", () => {
    const rows = installRows(mockup);
    expect(rowSize(rows[0])).toBe("7,4 Go sur 11,6 Go");
    expect(rowSize(rows[1])).toBe("0 Go sur 1,1 Go");
    expect(rowSize(rows[2])).toBe("0,5 Go");
  });

  it("says nothing while the total is unknown", () => {
    expect(progressText(null)).toBeNull();
    expect(volumeText(0)).toBe("0 Go");
    expect(progressText(install("checking", [], null, null))).toBeNull();
    expect(progressValue(install("checking", []))).toBeUndefined();
  });
});

describe("the time left", () => {
  it("says the core's estimate in words", () => {
    expect(remainingText(mockup)).toBe("environ 3 minutes");
    expect(remainingText(install("running", [], 45_000))).toBe("environ 45 secondes");
    expect(remainingText(install("running", [], 3_750_000))).toBe("environ 1 h 3");
  });

  it("is silent while the core has not measured a speed, and says the end", () => {
    expect(remainingText(install("running", []))).toBeNull();
    expect(remainingText(install("paused", []))).toBeNull();
    expect(remainingText(install("failed", []))).toBeNull();
    expect(remainingText(install("ready", []))).toBe("Terminé");
  });
});

describe("canContinue", () => {
  it("waits for every model ready", () => {
    expect(canContinue(null)).toBe(false);
    expect(canContinue(mockup)).toBe(false);
    expect(canContinue(install("failed", [item("language", { state: "failed", failure: "other" })]))).toBe(false);
    expect(canContinue(install("ready", [ready("language")]))).toBe(true);
  });
});
