// The « Le modèle » step's view logic: the catalogue as rows, the
// card's proposed profile preselected, a model too large for the card, and
// the GGUF file the user brings.
import { describe, expect, it } from "vitest";
import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { OnboardingState } from "../protocol/OnboardingState";
import { fileName } from "../file-name";
import { texts } from "../texts";
import {
  addRefusal,
  bringHint,
  cardMemory,
  catalogueRow,
  customProfiles,
  customRow,
  initialModelChoice,
  modelRows,
  otherRows,
  proposedProfile,
  recommendedRow,
} from "./model-step";

/** Each profile's video memory per token of context, as the catalogue gives it. */
const PER_TOKEN: Record<string, number> = { "4gb": 17_408, "8gb": 17_408, "12gb": 17_408, "16gb": 34_816, "32gb": 10_880 };

function model(profile: string, name: string, cardGib: number, fits = true): CatalogueModel {
  return {
    profile,
    name,
    downloadBytes: 1_000_000_000,
    vramMib: cardGib * 1024,
    contextBytesPerToken: PER_TOKEN[profile] ?? 0,
    cardGib,
    strength: "balanced",
    fits,
    fitsDisk: true,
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
    steps: ["folder", "welcome", "machine", "model", "voice", "microphone", "download", "ready"],
    step: "model",
    open: true,
    relaunched: false,
    machine: {
      card: {
        name: "NVIDIA GeForce RTX 5080",
        backend: "cuda",
        vramTotalMib: 16_303,
        vramFreeMib: 14_100,
        driverVersion: "580.65.06",
      },
      processor: null,
      memoryTotalMib: null,
      driverMinimum: 580,
      driverTooOld: false,
      proposedProfile: "16gb",
      belowSmallestTier: false,
      broughtModelMaxMib: 15_279,
      recommendedRecognition: "medium",
    },
    models: MODELS,
    profileChosen: false,
    modelsFolder: null,
    ...over,
  };
}

const custom = (path = "/home/me/Modeles/mine.gguf"): ModelProfile => ({
  name: "custom",
  origin: { kind: "brought", modelPath: path },
  baseUrl: "http://127.0.0.1:8080",
  model: "mine.gguf",
  mmproj: null,
  ctxSize: 32_768,
  local: true,
});

describe("the model step's list", () => {
  it("writes a model's size in the HUD's units", () => {
    expect(catalogueRow(MODELS[1] as CatalogueModel, "16gb")).toEqual({
      profile: "8gb",
      title: "Qwen3.5-9B",
      name: "Qwen3.5-9B",
      memory: "Dès 8 Go VRAM",
      download: "1 Go",
      strength: texts.journey.modelStep.strengths.balanced,
      reason: null,
      proposed: false,
      custom: false,
    });
  });

  it("says « ou dès 8 Go + RAM » on every model above 8 Go, and on none below", () => {
    const memory = (gib: number) => texts.journey.modelStep.memory(gib);
    expect([4, 8].map(memory)).toEqual(["Dès 4 Go VRAM", "Dès 8 Go VRAM"]);
    expect([12, 16, 24, 32].map(memory)).toEqual([
      "12 Go VRAM (ou dès 8 Go + RAM)",
      "16 Go VRAM (ou dès 8 Go + RAM)",
      "24 Go VRAM (ou dès 8 Go + RAM)",
      "32 Go VRAM (ou dès 8 Go + RAM)",
    ]);
  });

  it("marks the card's proposed tier and refuses the models that do not fit", () => {
    const proposed = proposedProfile(journey());
    expect(proposed).toBe("16gb");
    const rows = modelRows(journey(), []);
    expect(rows.map((row) => row.profile)).toEqual(["4gb", "8gb", "16gb", "32gb"]);
    expect(rows.find((row) => row.profile === "16gb")?.proposed).toBe(true);
    expect(rows.find((row) => row.profile === "32gb")?.reason).toBe(
      texts.journey.modelStep.tooBig(32, "16 Go"),
    );
    expect(rows.find((row) => row.profile === "8gb")?.reason).toBeNull();
  });

  it("refuses a model the disk has no room for, the card's reason first", () => {
    const models = MODELS.map((one) => ({ ...one, fitsDisk: one.cardGib <= 4 }));
    const reasons = modelRows(journey({ models }), []).map((row) => row.reason);
    const { noRoom, tooBig } = texts.journey.modelStep;
    expect(reasons).toEqual([null, noRoom, noRoom, tooBig(32, "16 Go")]);
  });

  it("names the card a model asks for, beside the user's, and the asked card alone when the memory is unread", () => {
    const machine = journey().machine;
    const unread = journey({
      machine:
        machine === null || machine.card === null
          ? null
          : { ...machine, card: { ...machine.card, vramTotalMib: null } },
    });
    expect(texts.journey.modelStep.tooBig(32, "16 Go")).toBe(
      "Demande une carte de 32 Go, la tienne en a 16 Go.",
    );
    expect(modelRows(unread, []).find((row) => row.profile === "32gb")?.reason).toBe(
      "Demande une carte de 32 Go.",
    );
    expect(cardMemory(journey())).toBe("16 Go");
    expect(cardMemory(journey({ machine: null }))).toBeNull();
  });

  it("puts the proposed model first, and folds the others", () => {
    const rows = modelRows(journey(), [custom()]);
    const recommended = recommendedRow(rows);
    expect(recommended?.profile).toBe("16gb");
    expect(otherRows(rows, recommended).map((row) => row.profile)).toEqual([
      "4gb",
      "8gb",
      "32gb",
      "custom",
    ]);
  });

  it("recommends nothing when the card was not read, or its proposal does not fit", () => {
    const unread = modelRows(journey({ machine: null }), []);
    expect(recommendedRow(unread)).toBeNull();
    expect(otherRows(unread, null)).toHaveLength(MODELS.length);
    const machine = journey().machine;
    const tooBig = modelRows(
      journey({ machine: machine === null ? null : { ...machine, proposedProfile: "32gb" } }),
      [],
    );
    expect(recommendedRow(tooBig)).toBeNull();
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
      title: "mine.gguf",
      name: "mine.gguf",
      memory: null,
      download: null,
      strength: null,
      reason: null,
      proposed: false,
      custom: true,
    });
    const windows = custom("/home/me/Modeles/mine.gguf");
    const broughtPath = windows.origin.kind === "brought" ? windows.origin.modelPath : "";
    expect(fileName(broughtPath)).toBe("mine.gguf");
  });

  it("lists only the profiles that are a brought file", () => {
    const catalogue: ModelProfile = {
      name: "8gb",
      origin: { kind: "catalogue", modelId: "qwen3.5-9b-q4-k-m" },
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
    expect(addRefusal({ code: "split_gguf", path: "/home/me/m-00001-of-00002.gguf" })).toBe(
      texts.journey.modelStep.splitGguf("m-00001-of-00002.gguf"),
    );
    expect(
      addRefusal({ code: "model_too_large", path: "C:\\Modeles\\gros.gguf", sizeMib: 20_480, maxMib: 15_279 }),
    ).toBe("gros.gguf fait 20 Go : ta carte en prend 14,9 Go au plus.");
    // A file a MiB past the limit never reads as small as it.
    expect(
      addRefusal({ code: "model_too_large", path: "/m.gguf", sizeMib: 15_280, maxMib: 15_279 }),
    ).toBe("m.gguf fait 15 Go : ta carte en prend 14,9 Go au plus.");
    expect(addRefusal({ code: "invalid_argument", reason: "no" })).toBe(
      texts.journey.modelStep.unreadable,
    );
    expect(addRefusal({ code: "unavailable", command: "profile.add" })).toBe(
      texts.journey.modelStep.refused,
    );
  });

  it("says under the button what file it takes, with the card's largest once read", () => {
    expect(bringHint(journey())).toBe(
      "Un modèle de conversation, en un seul fichier .gguf de 14,9 Go au plus.",
    );
    expect(bringHint(journey({ machine: null }))).toBe(
      "Un modèle de conversation, en un seul fichier .gguf.",
    );
  });
});
