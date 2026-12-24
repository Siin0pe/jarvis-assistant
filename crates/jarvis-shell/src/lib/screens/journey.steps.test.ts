import { describe, expect, it } from "vitest";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import {
  downloadBar,
  mayFinish,
  mayGoNext,
  nextStep,
  previousStep,
  stepPosition,
} from "./journey";

const STEPS: OnboardingStep[] = [
  "folder",
  "welcome",
  "machine",
  "model",
  "voice",
  "microphone",
  "download",
  "ready",
];

function journey(step: OnboardingStep): OnboardingState {
  return { steps: STEPS, step, open: true, relaunched: false, machine: null, models: [], profileChosen: false, modelsFolder: null };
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
    expect(stepPosition(journey("folder"))).toBe(0);
    expect(stepPosition(journey("welcome"))).toBe(1);
    expect(stepPosition(journey("ready"))).toBe(7);
    expect(previousStep(journey("folder"))).toBeNull();
    expect(previousStep(journey("welcome"))).toBe("folder");
    expect(nextStep(journey("ready"))).toBeNull();
    expect(previousStep(journey("voice"))).toBe("model");
    expect(nextStep(journey("voice"))).toBe("microphone");
  });

  it("offers « Suivant » except past the last step and out of a running download", () => {
    expect(mayGoNext(journey("folder"), null)).toBe(true);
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
    for (const step of ["folder", "welcome", "model", "download"] as const) {
      expect(mayFinish({ ...journey(step), relaunched: true }, running), step).toBe(true);
      expect(mayFinish({ ...journey(step), relaunched: true }, null), step).toBe(true);
    }
  });
});

describe("the journey's download bar", () => {
  it("counts every model the install fetches, with its share, bytes and time left", () => {
    const running = {
      ...install("running", [
        item("language", { state: "downloading" }, 6_000_000_000, 10_000_000_000),
        item("listening", { state: "downloading" }, 100_000_000, 500_000_000),
        item("voice", { state: "ready" }, 300_000_000, 300_000_000),
      ]),
      remainingMs: 12 * 60_000,
    };

    expect(downloadBar(running)).toEqual({
      state: "running",
      share: 6_400_000_000 / 10_800_000_000,
      percent: "59 %",
      size: "6,4 Go sur 10,8 Go",
      status: "environ 12 minutes",
    });
  });

  it("shows nothing while the models are read or once every one is in", () => {
    expect(downloadBar(null)).toBeNull();
    expect(downloadBar(install("checking", [item("language", { state: "waiting" })]))).toBeNull();
    expect(downloadBar(install("ready", [item("language", { state: "ready" }, 100)]))).toBeNull();
    expect(downloadBar(install("running", [item("voice", { state: "ready" }, 100)]))).toBeNull();
  });

  it("says why it stands still in place of the time left", () => {
    const statusOf = (phase: InstallPhase, status: ModelItemStatus) =>
      downloadBar(install(phase, [item("listening", status, 50)]))?.status;
    expect(statusOf("paused", { state: "waiting" })).toBe("En pause");
    expect(statusOf("failed", { state: "failed", failure: "server" })).toBe("Interrompu");
    expect(statusOf("running", { state: "downloading" })).toBeNull();
  });

  it("leaves the share out until the core knows the sizes", () => {
    const bar = downloadBar(install("running", [item("language", { state: "waiting" }, 0, 0)]));

    expect(bar).toMatchObject({ share: undefined, percent: null, size: null });
  });
});
