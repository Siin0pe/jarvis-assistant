import { describe, expect, it } from "vitest";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import {
  downloadFigure,
  languageDownload,
  mayFinish,
  mayGoNext,
  nextStep,
  previousStep,
  stepPosition,
} from "./journey";

const STEPS: OnboardingStep[] = [
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

function journey(step: OnboardingStep): OnboardingState {
  return { steps: STEPS, step, open: true, relaunched: false, machine: null, models: [], profileChosen: false };
}

function item(
  part: ModelPart,
  status: ModelItemStatus,
  doneBytes = 0,
  totalBytes = 100,
): ModelItem {
  return { modelId: `${part}-model`, part, lang: null, status, doneBytes, totalBytes };
}

function install(phase: InstallPhase, items: ModelItem[]): ModelInstall {
  return {
    phase,
    items,
    doneBytes: items.reduce((sum, one) => sum + one.doneBytes, 0),
    totalBytes: items.reduce((sum, one) => sum + one.totalBytes, 0),
    remainingMs: null,
    error: null,
  };
}

describe("the journey's steps", () => {
  it("walks the list the core sent, from the first to the last", () => {
    expect(stepPosition(journey("welcome"))).toBe(0);
    expect(stepPosition(journey("ready"))).toBe(6);
    expect(previousStep(journey("welcome"))).toBeNull();
    expect(nextStep(journey("ready"))).toBeNull();
    expect(previousStep(journey("voice"))).toBe("model");
    expect(nextStep(journey("voice"))).toBe("microphone");
  });

  it("offers « Suivant » except past the last step and out of a running download", () => {
    expect(mayGoNext(journey("welcome"), null)).toBe(true);
    // The HUD does not know whether a profile was written: the core refuses.
    expect(mayGoNext(journey("model"), null)).toBe(true);
    expect(mayGoNext(journey("download"), install("running", [item("language", { state: "downloading" })]))).toBe(false);
    expect(mayGoNext(journey("download"), install("ready", [item("language", { state: "ready" })]))).toBe(true);
    expect(mayGoNext(journey("ready"), install("ready", [item("language", { state: "ready" })]))).toBe(false);
  });

  it("offers « Terminer » on the last step once the models are ready, and at every step of a relaunch", () => {
    const ready = install("ready", [item("language", { state: "ready" })]);
    const running = install("running", [item("language", { state: "downloading" })]);

    expect(mayFinish(journey("ready"), ready)).toBe(true);
    expect(mayFinish(journey("ready"), running)).toBe(false);
    expect(mayFinish(journey("ready"), null)).toBe(false);
    // A first run ends only from its last step.
    expect(mayFinish(journey("welcome"), ready)).toBe(false);
    expect(mayFinish(journey("voice"), ready)).toBe(false);
    // A relaunch ends from any step, whatever the download says: its models
    // are installed (ADR-0072 point 6).
    for (const step of ["welcome", "model", "download"] as const) {
      expect(mayFinish({ ...journey(step), relaunched: true }, running), step).toBe(true);
      expect(mayFinish({ ...journey(step), relaunched: true }, null), step).toBe(true);
    }
  });
});

describe("the language model's download line", () => {
  const others = [
    item("listening", { state: "ready" }, 10, 10),
    item("voice", { state: "ready" }, 20, 20),
  ];

  it("counts the language model and its vision part, never the other models", () => {
    const line = languageDownload(
      install("running", [
        item("language", { state: "downloading" }, 7_400_000_000, 11_600_000_000),
        item("vision", { state: "waiting" }, 0, 1_100_000_000),
        ...others,
      ]),
    );

    expect(line).toEqual({
      state: "running",
      doneBytes: 7_400_000_000,
      totalBytes: 12_700_000_000,
      share: 7_400_000_000 / 12_700_000_000,
    });
  });

  it("shows nothing before the core lists the language model", () => {
    expect(languageDownload(null)).toBeNull();
    expect(languageDownload(install("checking", []))).toBeNull();
    expect(languageDownload(install("ready", others))).toBeNull();
  });

  it("says a failure first, then the pause, the end and the wait", () => {
    const stateOf = (phase: InstallPhase, status: ModelItemStatus) =>
      languageDownload(install(phase, [item("language", status)]))?.state;
    expect(stateOf("running", { state: "failed", failure: "server" })).toBe("failed");
    expect(stateOf("paused", { state: "waiting" })).toBe("paused");
    expect(stateOf("ready", { state: "ready" })).toBe("ready");
    expect(stateOf("running", { state: "downloading" })).toBe("running");
    expect(stateOf("checking", { state: "waiting" })).toBe("waiting");
  });

  it("writes the bytes done while it runs, and its state otherwise", () => {
    const figure = (phase: InstallPhase, status: ModelItemStatus, done = 0, total = 0) => {
      const line = languageDownload(install(phase, [item("language", status, done, total)]));
      if (line === null) throw new Error("no line");
      return downloadFigure(line);
    };

    expect(figure("running", { state: "downloading" }, 7_400_000_000, 11_600_000_000)).toBe(
      "7,4 Go sur 11,6 Go",
    );
    expect(figure("running", { state: "downloading" })).toBe("En cours");
    expect(figure("ready", { state: "ready" })).toBe("Prêt");
    expect(figure("paused", { state: "waiting" })).toBe("En pause");
    expect(figure("running", { state: "failed", failure: "other" })).toBe("Interrompu");
    expect(figure("checking", { state: "waiting" })).toBe("En attente");
  });
});
