// The « Le modèle » step's view logic (JAR-265): the catalogue as rows, the
// card's proposed profile preselected, a model too large for the card, and
// the GGUF file the user brings.
import { describe, expect, it } from "vitest";
import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { OnboardingState } from "../protocol/OnboardingState";
import { texts } from "../texts";
import {
  addRefusal,
  catalogueRow,
  customProfiles,
  customRow,
  fileName,
  initialModelChoice,
  modelRows,
  proposedProfile,
  vramText,
} from "./model-step";

function model(profile: string, name: string, cardGib: number, fits = true): CatalogueModel {
  return {
    profile,
    name,
    downloadBytes: 1_000_000_000,
    vramMib: cardGib * 1024,
    cardGib,
    strength: "balanced",
    fits,
  };
}

const MODELS: CatalogueModel[] = [
  model("4gb", "Qwen3.5-4B", 4),
  model("8gb", "Qwen3.5-9B", 8),
  model("16gb", "Qwen3.8-27B", 16),
  model("32gb", "Qwen4-35B-A3B", 32, false),
];

function journey(over: Partial<OnboardingState> = {}): OnboardingState {
  return {
    steps: ["welcome", "machine", "model", "voice", "microphone", "download", "ready"],
    step: "model",
    open: true,
    relaunched: false,
    machine: {
      card: {
        name: "NVIDIA GeForce RTX 5080",
        vramTotalMib: 16_303,
        vramFreeMib: 14_100,
        driverVersion: "580.65.06",
      },
      driverMinimum: 580,
      driverTooOld: false,
      proposedProfile: "16gb",
      belowSmallestTier: false,
    },
    models: MODELS,
    profileChosen: false,
    ...over,
  };
}

const custom = (path = "/home/me/Modeles/mine.gguf"): ModelProfile => ({
  name: "custom",
  kind: "standard",
  baseUrl: "http://127.0.0.1:8080",
  model: "mine.gguf",
  mmproj: null,
  modelPath: path,
  ctxSize: 32_768,
  local: true,
});

describe("the model step's list", () => {
  it("writes a model's size and memory in the HUD's units", () => {
    expect(vramText(14_848)).toBe("14,5 Go");
    expect(catalogueRow(MODELS[1] as CatalogueModel, "16gb")).toEqual({
      profile: "8gb",
      name: "Qwen3.5-9B",
      download: "1 Go",
      vram: "8 Go",
      strength: texts.journey.modelStep.strengths.balanced,
      reason: null,
      proposed: false,
      custom: false,
    });
  });

  it("marks the card's proposed tier and refuses the models that do not fit", () => {
    const proposed = proposedProfile(journey());
    expect(proposed).toBe("16gb");
    const rows = modelRows(journey(), []);
    expect(rows.map((row) => row.profile)).toEqual(["4gb", "8gb", "16gb", "32gb"]);
    expect(rows.find((row) => row.profile === "16gb")?.proposed).toBe(true);
    expect(rows.find((row) => row.profile === "32gb")?.reason).toBe(
      texts.journey.modelStep.tooBig(32),
    );
    expect(rows.find((row) => row.profile === "8gb")?.reason).toBeNull();
  });

  it("preselects the proposed tier on a first start, and the recorded choice after", () => {
    expect(initialModelChoice(journey(), "8gb")).toBe("16gb");
    expect(initialModelChoice(journey({ profileChosen: true }), "8gb")).toBe("8gb");
    // The card was not read: the active profile, or the first model.
    const unread = journey({ machine: null });
    expect(initialModelChoice(unread, "8gb")).toBe("8gb");
    expect(initialModelChoice(unread, null)).toBe("4gb");
  });

  it("puts a GGUF file the user brought after the catalogue, with its own name", () => {
    const rows = modelRows(journey(), [custom()]);
    expect(rows.at(-1)).toEqual({
      profile: "custom",
      name: "mine.gguf",
      download: null,
      vram: null,
      strength: null,
      reason: null,
      proposed: false,
      custom: true,
    });
    const windows = custom("/home/me/Modeles/mine.gguf");
    expect(fileName(windows.modelPath ?? "")).toBe("mine.gguf");
  });

  it("lists only the profiles that are a brought file", () => {
    const catalogue: ModelProfile = {
      name: "8gb",
      kind: "light",
      baseUrl: "http://127.0.0.1:8080",
      model: "8gb.gguf",
      mmproj: null,
      ctxSize: 32_768,
      local: true,
    };
    expect(customProfiles([catalogue, custom()])).toEqual([custom()]);
    expect(customRow(custom()).name).toBe("mine.gguf");
  });

  it("says a file the core refused as not a GGUF by its name alone", () => {
    const error: CommandError = { code: "not_a_gguf", path: "/home/me/notes.txt" };
    expect(addRefusal(error)).toBe(texts.journey.modelStep.notGguf("notes.txt"));
    expect(addRefusal({ code: "invalid_argument", reason: "no" })).toBe(
      texts.journey.modelStep.unreadable,
    );
    expect(addRefusal({ code: "unavailable", command: "profile.add" })).toBe(
      texts.journey.modelStep.refused,
    );
  });
});
