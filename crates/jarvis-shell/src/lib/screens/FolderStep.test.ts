// @vitest-environment happy-dom
// « Le dossier » inside the journey: the folder, its disk and free space
// beside the space the proposed model needs, « Changer de dossier » sent to
// the core, and the refusal shown.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { OnboardingState } from "../protocol/OnboardingState";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import FolderStep from "./steps/FolderStep.svelte";

function journey(report: OnboardingState["modelsFolder"]): OnboardingState {
  return {
    steps: ["folder", "welcome", "machine", "model", "voice", "microphone", "download", "ready"],
    step: "folder",
    open: true,
    relaunched: false,
    machine: null,
    models: [],
    profileChosen: false,
    modelsFolder: report,
  };
}

const REPORT = {
  folder: "/data/Jarvis/models",
  disk: "/",
  freeBytes: 50_000_000_000,
  neededBytes: 14_074_000_992,
  changeable: true,
  lighterModel: false,
};

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

describe("the folder step", () => {
  it("shows the disk, the folder, its free space and the space needed", () => {
    const root = render(FolderStep, { journey: journey(REPORT) });

    expect([...root.querySelectorAll(".label")].map((one) => one.textContent)).toEqual([
      "Disque",
      "Dossier",
      "Place libre",
      "Place nécessaire",
    ]);
    expect(root.textContent).toContain("/data/Jarvis/models");
    expect(root.textContent).toContain("50 Go");
    expect(root.textContent).toContain("14,1 Go");
    expect(root.textContent).toContain(texts.journey.folderStep.change);
  });

  it("says when the folder already holds every model", () => {
    const root = render(FolderStep, { journey: journey({ ...REPORT, neededBytes: 0 }) });

    expect(root.textContent).toContain(texts.journey.folderStep.nothing);
  });

  it("says when only a lighter model has room", () => {
    const root = render(FolderStep, { journey: journey({ ...REPORT, lighterModel: true }) });
    expect(find(root, ".lighter").textContent).toBe(texts.journey.folderStep.lighter);

    const enough = render(FolderStep, { journey: journey(REPORT) });
    expect(enough.querySelector(".lighter")).toBeNull();
  });

  it("offers no other folder once the core no longer takes one", () => {
    const root = render(FolderStep, { journey: journey({ ...REPORT, changeable: false }) });

    expect(root.textContent).toContain("/data/Jarvis/models");
    expect(root.querySelector("button")).toBeNull();
  });

  it("waits for the core before showing the folder", () => {
    const root = render(FolderStep, { journey: journey(null) });

    expect(find(root, ".reading").textContent).toBe(texts.journey.folderStep.reading);
    expect(() => find(root, "dl")).toThrow();
  });

  it("sends the picked folder to the core", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      return { status: "accepted" };
    };
    const root = render(FolderStep, {
      journey: journey(REPORT),
      send,
      pick: async () => "/mnt/data",
    });

    find<HTMLButtonElement>(root, "button").click();
    await settled();

    expect(sent).toEqual([{ type: "onboarding.models_folder", folder: "/mnt/data" }]);
  });

  it("says why a folder is refused", async () => {
    const answers: Record<string, CommandOutcome> = {
      full: { status: "rejected", error: { code: "models_folder_refused", reason: "disk_full" } },
      locked: {
        status: "rejected",
        error: { code: "onboarding_refused", step: "folder", reason: "the models folder is chosen before any download starts" },
      },
    };
    for (const [name, answer] of Object.entries(answers)) {
      const root = render(FolderStep, {
        journey: journey(REPORT),
        send: async () => answer,
        pick: async () => "/mnt/data",
      });
      find<HTMLButtonElement>(root, "button").click();
      await settled();
      expect(find(root, '[role="alert"]').textContent, name).toBe(
        name === "full" ? texts.journey.folderStep.refused.disk_full : texts.journey.folderStep.locked,
      );
    }
  });
});
