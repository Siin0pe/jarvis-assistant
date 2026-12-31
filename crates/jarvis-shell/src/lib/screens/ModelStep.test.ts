// @vitest-environment happy-dom
// « Le modèle » inside the journey: the proposed model first and
// preselected, the rest of the catalogue folded, a model too large for the
// card, and a GGUF file the core refuses. The step only reports the choice; the frame sends it.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { OnboardingState } from "../protocol/OnboardingState";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import ModelStep from "./steps/ModelStep.svelte";

/** Each profile's video memory per token of context, as the catalogue gives it. */
const PER_TOKEN: Record<string, number> = { "4gb": 17_408, "8gb": 17_408, "12gb": 17_408, "16gb": 34_816, "32gb": 10_880 };

function model(
  profile: string,
  name: string,
  cardGib: number,
  downloadBytes: number,
  vramMib: number,
  fits = true,
): CatalogueModel {
  return {
    profile,
    name,
    downloadBytes,
    vramMib,
    contextBytesPerToken: PER_TOKEN[profile] ?? 0,
    cardGib,
    strength: "balanced",
    fits,
    fitsDisk: true,
  };
}

const MODELS: CatalogueModel[] = [
  model("4gb", "Qwen3.5-4B", 4, 3_413_361_504, 4_301),
  model("8gb", "Qwen3.5-9B", 8, 6_598_688_544, 6_861),
  model("12gb", "Qwen3.5-9B", 12, 10_445_668_128, 10_035),
  model("16gb", "Qwen3.8-27B", 16, 14_074_000_992, 14_848),
  model("32gb", "Qwen4-35B-A3B", 32, 33_512_032_704, 21_709, false),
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
      recommendedRecognition: "medium",
    },
    models: MODELS,
    profileChosen: false,
    modelsFolder: null,
    ...over,
  };
}

const catalogueProfile = (name: string): ModelProfile => ({
  name,
  origin: { kind: "catalogue", modelId: name },
  baseUrl: "http://127.0.0.1:8080",
  model: `${name}.gguf`,
  mmproj: null,
  ctxSize: 32_768,
  local: true,
});

const CUSTOM: ModelProfile = {
  name: "custom",
  origin: { kind: "brought", modelPath: "/home/me/Modeles/mine.gguf" },
  baseUrl: "http://127.0.0.1:8080",
  model: "mine.gguf",
  mmproj: null,
  ctxSize: 32_768,
  local: true,
};

/** A core whose `profile.list` and `profile.add` the test sets. */
function core(add?: CommandOutcome): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send: Send = async (command) => {
    sent.push(command);
    if (command.type === "profile.list") {
      return {
        status: "profiles",
        profiles: MODELS.map((one) => catalogueProfile(one.profile)),
        active: "8gb",
      };
    }
    if (command.type === "profile.add") {
      return add ?? { status: "rejected", error: { code: "unavailable", command: "profile.add" } };
    }
    return { status: "accepted" };
  };
  return { send, sent };
}

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

function radios(root: HTMLElement): Record<string, HTMLInputElement> {
  return Object.fromEntries(
    [...root.querySelectorAll<HTMLInputElement>("input[type=radio]")].map((input) => [input.value, input]),
  );
}

describe("the model step", () => {
  it("lists the catalogue with its size and what it brings", async () => {
    const { send } = core();
    const root = render(ModelStep, {
      journey: journey(),
      choice: null,
      onchoose: () => {},
      send,
    });
    await settled();

    const inputs = radios(root);
    expect(Object.keys(inputs)).toEqual(["16gb", "4gb", "8gb", "12gb", "32gb"]);
    expect(inputs["16gb"]?.checked).toBe(true);
    expect(inputs["8gb"]?.checked).toBe(false);
    expect(root.textContent).toContain("Qwen3.5-9B");
    expect(root.textContent).toContain("Téléchargement 6,6 Go");
    expect(root.textContent).toContain(texts.journey.modelStep.strengths.balanced);
    expect(root.textContent).toContain(texts.journey.modelStep.proposed);
  });

  it("shows the proposed model first in plain words, and folds the others", async () => {
    const { send } = core();
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose: () => {}, send });
    await settled();

    const recommended = find(root, "[data-model-recommended]");
    expect(recommended.querySelector<HTMLInputElement>("input")?.value).toBe("16gb");
    expect(recommended.textContent).toContain(texts.journey.modelStep.proposed);
    expect(recommended.textContent).toContain("Qwen3.8-27B");
    expect(recommended.textContent).toContain(texts.journey.modelStep.strengths.balanced);
    expect(recommended.textContent).toContain("16 Go VRAM (ou dès 8 Go + RAM)");
    expect(recommended.textContent).toContain("Téléchargement 14,1 Go");
    const fold = find<HTMLDetailsElement>(root, "details");
    expect(fold.open).toBe(false);
    expect(fold.querySelector("summary")?.textContent).toBe(texts.journey.modelStep.others);
    expect(fold.querySelectorAll("input[type=radio]")).toHaveLength(4);
  });

  it("opens the fold when the recorded choice is one of its models", async () => {
    const { send } = core();
    const root = render(ModelStep, {
      journey: journey({ profileChosen: true }),
      choice: null,
      onchoose: () => {},
      send,
    });
    await settled();

    expect(find<HTMLDetailsElement>(root, "details").open).toBe(true);
  });

  it("lists every model openly when the card was not read", async () => {
    const { send } = core();
    const root = render(ModelStep, {
      journey: journey({ machine: null }),
      choice: null,
      onchoose: () => {},
      send,
    });
    await settled();

    expect(root.querySelector("[data-model-recommended]")).toBeNull();
    expect(root.querySelector("details")).toBeNull();
    expect(Object.keys(radios(root))).toEqual(["4gb", "8gb", "12gb", "16gb", "32gb"]);
  });

  it("keeps a model larger than the card visible, with the reason and no way to choose it", async () => {
    const { send } = core();
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose: () => {}, send });
    await settled();

    const big = radios(root)["32gb"];
    expect(big?.disabled).toBe(true);
    expect(root.textContent).toContain("Qwen4-35B-A3B");
    expect(root.textContent).toContain(texts.journey.modelStep.tooBig(32, "16 Go"));
  });

  it("reports the model the user picks, and sends nothing itself", async () => {
    const { send, sent } = core();
    const onchoose = vi.fn();
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose, send });
    await settled();

    radios(root)["8gb"]?.click();
    flushSync();

    expect(onchoose).toHaveBeenCalledWith("8gb");
    expect(sent).toEqual([{ type: "profile.list" }]);
    // A model too large for the card cannot be chosen.
    radios(root)["32gb"]?.click();
    flushSync();
    expect(onchoose).toHaveBeenCalledTimes(1);
  });

  it("shows a recorded choice as selected, never the first start's default", async () => {
    const { send } = core();
    const root = render(ModelStep, {
      journey: journey({ profileChosen: true }),
      choice: null,
      onchoose: () => {},
      send,
    });
    await settled();

    expect(radios(root)["8gb"]?.checked).toBe(true);
    expect(radios(root)["16gb"]?.checked).toBe(false);
  });

  it("adds the GGUF file the user brings and selects it, keeping the file where it is", async () => {
    const add: CommandOutcome = {
      status: "profile_added",
      profiles: [...MODELS.map((one) => catalogueProfile(one.profile)), CUSTOM],
      active: "8gb",
      exceedsCard: false,
    };
    const { send, sent } = core(add);
    const onchoose = vi.fn();
    const broughtPath = CUSTOM.origin.kind === "brought" ? CUSTOM.origin.modelPath : "";
    const pick = vi.fn(async () => broughtPath);
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose, send, pick });
    await settled();

    const bring = [...root.querySelectorAll("button")].find(
      (one) => one.textContent?.trim() === texts.journey.modelStep.bring,
    );
    bring?.click();
    await settled();

    expect(pick).toHaveBeenCalledOnce();
    expect(sent).toContainEqual({ type: "profile.add", path: broughtPath });
    expect(onchoose).toHaveBeenCalledWith("custom");
    expect(root.textContent).toContain("mine.gguf");
    expect(radios(root)["custom"]).toBeDefined();
    expect(root.querySelector('[data-tone="wait"]')).toBeNull();
  });

  it("says a file that is not a GGUF by its name", async () => {
    const add: CommandOutcome = {
      status: "rejected",
      error: { code: "not_a_gguf", path: "/home/me/Modeles/notes.txt" },
    };
    const { send } = core(add);
    const root = render(ModelStep, {
      journey: journey(),
      choice: null,
      onchoose: () => {},
      send,
      pick: async () => "/home/me/Modeles/notes.txt",
    });
    await settled();

    [...root.querySelectorAll("button")]
      .find((one) => one.textContent?.trim() === texts.journey.modelStep.bring)
      ?.click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(
      texts.journey.modelStep.notGguf("notes.txt"),
    );
  });

  it("warns without blocking when the brought model exceeds the card's memory, and clears on another choice", async () => {
    let exceeds = true;
    const send: Send = async (command) => {
      if (command.type === "profile.list") {
        return {
          status: "profiles",
          profiles: MODELS.map((one) => catalogueProfile(one.profile)),
          active: "8gb",
        };
      }
      if (command.type === "profile.add") {
        return {
          status: "profile_added",
          profiles: [...MODELS.map((one) => catalogueProfile(one.profile)), CUSTOM],
          active: "8gb",
          exceedsCard: exceeds,
        };
      }
      return { status: "accepted" };
    };
    const onchoose = vi.fn();
    const root = render(ModelStep, {
      journey: journey(),
      choice: null,
      onchoose,
      send,
      pick: async () => "/home/me/Modeles/gros.gguf",
    });
    await settled();

    const bringButton = [...root.querySelectorAll("button")].find(
      (one) => one.textContent?.trim() === texts.journey.modelStep.bring,
    );
    bringButton?.click();
    await settled();

    expect(onchoose).toHaveBeenCalledWith("custom");
    expect(radios(root)["custom"]?.disabled).toBe(false);
    expect(find(root, '[role="status"] > [data-tone="wait"]').textContent).toBe(
      "Ce modèle dépasse la mémoire de ta carte : il sera lent.",
    );
    expect(root.querySelector('[role="alert"]')).toBeNull();

    // Choosing another model clears the warning.
    radios(root)["8gb"]?.click();
    flushSync();
    expect(root.querySelector('[data-tone="wait"]')).toBeNull();

    // Bringing a smaller model afterwards keeps no stale warning.
    bringButton?.click();
    await settled();
    expect(root.querySelector('[data-tone="wait"]')).not.toBeNull();
    exceeds = false;
    bringButton?.click();
    await settled();
    expect(root.querySelector('[data-tone="wait"]')).toBeNull();
  });

  it("marks the model radios pending with aria-disabled, cancels a click, and sends no second bring", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const sent: Command[] = [];
    const send: Send = (command) => {
      sent.push(command);
      if (command.type === "profile.list") {
        return Promise.resolve({
          status: "profiles",
          profiles: MODELS.map((one) => catalogueProfile(one.profile)),
          active: "8gb",
        });
      }
      if (command.type === "profile.add") return new Promise<CommandOutcome>((done) => (answer = done));
      return Promise.resolve({ status: "accepted" });
    };
    const onchoose = vi.fn();
    const broughtPath = CUSTOM.origin.kind === "brought" ? CUSTOM.origin.modelPath : "";
    const pick = vi.fn(async () => broughtPath);
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose, send, pick });
    await settled();

    const bring = [...root.querySelectorAll("button")].find(
      (one) => one.textContent?.trim() === texts.journey.modelStep.bring,
    );
    if (bring === undefined) throw new Error("no bring button");
    bring.click();
    await settled();

    const pending = radios(root);
    for (const value of ["16gb", "8gb"]) {
      expect(pending[value]?.getAttribute("aria-disabled")).toBe("true");
      expect(pending[value]?.hasAttribute("disabled")).toBe(false);
    }
    expect(pending["32gb"]?.disabled).toBe(true);

    // happy-dom does not give the check back to the other radio of the group
    // when the click is cancelled, as a browser does: only this one is asserted.
    pending["8gb"]?.click();
    flushSync();
    expect(radios(root)["8gb"]?.checked).toBe(false);
    // The recommended radio, apart from the folded rows, cancels its click too.
    const click = new MouseEvent("click", { bubbles: true, cancelable: true });
    pending["16gb"]?.dispatchEvent(click);
    expect(click.defaultPrevented).toBe(true);
    expect(onchoose).not.toHaveBeenCalled();

    bring.click();
    flushSync();
    expect(pick).toHaveBeenCalledTimes(1);
    expect(sent.filter((command) => command.type === "profile.add")).toHaveLength(1);

    answer({
      status: "profile_added",
      profiles: [...MODELS.map((one) => catalogueProfile(one.profile)), CUSTOM],
      active: "8gb",
      exceedsCard: false,
    });
    await settled();
    expect(radios(root)["16gb"]?.hasAttribute("aria-disabled")).toBe(false);
    expect(onchoose).toHaveBeenCalledWith("custom");
  });

  it("shows under the button what file it takes, tied to the button", async () => {
    const { send } = core();
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose: () => {}, send });
    await settled();

    const hint = find(root, "#journey-model-hint");
    expect(hint.textContent).toBe(
      "Un modèle de conversation, en un seul fichier .gguf.",
    );
    const bring = find(root, "[data-model-bring]");
    expect(bring.getAttribute("aria-describedby")).toBe("journey-model-hint");
  });

  it("says when the profiles cannot be read, and reads them again on demand", async () => {
    let refused = true;
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "profile.list" && refused) {
        return { status: "rejected", error: { code: "unavailable", command: "profile.list" } };
      }
      return { status: "profiles", profiles: [], active: "8gb" };
    };
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose: () => {}, send });
    await settled();
    expect(root.textContent).toContain(texts.journey.modelStep.failed);

    refused = false;
    [...root.querySelectorAll("button")]
      .find((one) => one.textContent?.trim() === texts.journey.modelStep.retry)
      ?.click();
    await settled();

    expect(sent.filter((command) => command.type === "profile.list")).toHaveLength(2);
    expect(root.textContent).not.toContain(texts.journey.modelStep.failed);
  });

  it("asks for one GGUF file, through the system's picker", async () => {
    const { send } = core();
    const pick = vi.fn(async () => null);
    const root = render(ModelStep, { journey: journey(), choice: null, onchoose: () => {}, send, pick });
    await settled();

    [...root.querySelectorAll("button")]
      .find((one) => one.textContent?.trim() === texts.journey.modelStep.bring)
      ?.click();
    await settled();

    expect(pick).toHaveBeenCalledOnce();
  });
});
