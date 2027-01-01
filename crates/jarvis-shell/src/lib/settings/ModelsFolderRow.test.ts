// @vitest-environment happy-dom
// « Dossier des modèles » against a fake core: the folder and its size,
// opening it, choosing another folder and moving with progress and cancel,
// a refusal and the missing-folder actions.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelsFolderState } from "../protocol/ModelsFolderState";
import { HudStore } from "../stores/hud.svelte";
import { volumeText } from "../screens/volume";
import { texts } from "../texts";
import { render } from "../ui/test/mount";
import ModelsFolderRow from "./ModelsFolderRow.svelte";

const STATE: ModelsFolderState = {
  folder: {
    folder: "/data/Jarvis/models",
    sizeBytes: 1_500_000_000,
    freeBytes: 250_000_000_000,
    present: true,
    isDefault: true,
  },
  moving: { phase: "idle" },
};

const CHECK: CommandOutcome = {
  status: "models_folder",
  check: { state: STATE, destination: null },
};

const DESTINATION = {
  folder: "/new/Jarvis/models",
  neededBytes: 1_500_000_000,
  freeBytes: 500_000_000_000,
  failure: null,
} as const;

function core(answer: Partial<Record<Command["type"], CommandOutcome>> = {}) {
  const sent: Command[] = [];
  const send: Send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "modelsFolder.check") {
      if (answer["modelsFolder.check"] !== undefined) return answer["modelsFolder.check"];
      return command.folder === null
        ? CHECK
        : {
            status: "models_folder",
            check: { state: STATE, destination: { ...DESTINATION } },
          };
    }
    return answer[command.type] ?? { status: "accepted" };
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function button(root: HTMLElement, label: string): HTMLButtonElement {
  const found = [...root.querySelectorAll("button")].find((one) => one.textContent?.trim() === label);
  if (found === undefined) throw new Error(`no button ${label}`);
  return found;
}

function mount(
  answers: Partial<Record<Command["type"], CommandOutcome>> = {},
  pick: () => Promise<string | null> = async () => "/new",
) {
  const store = new HudStore({ now: () => 0 });
  const { send, sent } = core(answers);
  const root = render(ModelsFolderRow, { hud: store.state, send, pick });
  return { root, sent, store };
}

describe("ModelsFolderRow", () => {
  it("shows the folder, its size and opens it", async () => {
    const { root, sent } = mount();
    await settle();
    expect(sent[0]).toEqual({ type: "modelsFolder.check", folder: null });
    expect(root.textContent).toContain("/data/Jarvis/models");
    // The folder and its size are one line, in the caption's size.
    const line = [...root.querySelectorAll(".line")].find((one) => one.textContent?.includes("/data/Jarvis/models"));
    expect(line?.textContent).toContain("Taille");
    expect(line?.classList).toContain("text-caption");
    expect(root.textContent).toContain(
      texts.modelsFolder.size(
        volumeText(1_500_000_000),
        volumeText(250_000_000_000),
      ),
    );

    button(root, texts.modelsFolder.open).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "folder.open", folder: "models" });
  });

  it("chooses a folder and moves with progress and a cancel", async () => {
    const { root, sent, store } = mount();
    await settle();
    button(root, texts.modelsFolder.move).click();
    await settle();
    expect(sent).toContainEqual({ type: "modelsFolder.check", folder: "/new" });
    expect(sent.at(-1)).toEqual({ type: "modelsFolder.move", folder: "/new" });

    store.receive({
      seq: 1,
      tsMs: 1,
      turnId: null,
      event: {
        type: "modelsFolder.state",
        state: {
          folder: STATE.folder,
          moving: {
            phase: "moving",
            destination: "/new/Jarvis/models",
            doneBytes: 500_000_000,
            totalBytes: 1_500_000_000,
          },
        },
      },
    });
    flushSync();
    expect(root.textContent).toContain("Déplacement vers /new/Jarvis/models…");
    expect(root.textContent).toContain("0,5 Go sur 1,5 Go");
    expect(root.querySelectorAll('[role="status"]')).toHaveLength(1);

    button(root, texts.modelsFolder.cancel).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "modelsFolder.cancel" });
  });

  it("says why a destination is refused before moving", async () => {
    const { root, sent } = mount({
      "modelsFolder.check": {
        status: "models_folder",
        check: {
          state: STATE,
          destination: { ...DESTINATION, failure: "disk_full" },
        },
      },
    });
    await settle();
    button(root, texts.modelsFolder.move).click();
    await settle();
    expect(root.textContent).toContain(texts.modelsFolder.failures.disk_full);
    expect(sent.some((command) => command.type === "modelsFolder.move")).toBe(false);
  });

  it("offers a single retry when the folder cannot be read", async () => {
    const { root } = mount({
      "modelsFolder.check": {
        status: "rejected",
        error: { code: "models_folder_failed", failure: "folder" },
      },
    });
    await settle();
    expect(root.textContent).toContain(texts.modelsFolder.loadFailed);
    const retries = [...root.querySelectorAll("button")].filter(
      (button) => button.textContent?.trim() === texts.modelsFolder.retry,
    );
    expect(retries).toHaveLength(1);
  });

  it("offers the default folder only when the models live elsewhere", async () => {
    const at = (isDefault: boolean) =>
      mount({
        "modelsFolder.check": {
          status: "models_folder",
          check: {
            state: { folder: { ...STATE.folder, isDefault }, moving: { phase: "idle" } },
            destination: null,
          },
        },
      });
    const home = at(true);
    await settle();
    expect(home.root.textContent).not.toContain(texts.modelsFolder.default);

    const { root, sent } = at(false);
    await settle();
    button(root, texts.modelsFolder.default).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "modelsFolder.move", folder: null });
  });

  it("offers retry, another folder and the default when the folder is missing", async () => {
    const { root } = mount({
      "modelsFolder.check": {
        status: "models_folder",
        check: {
          state: {
            folder: { ...STATE.folder, present: false, isDefault: false, sizeBytes: 0 },
            moving: { phase: "idle" },
          },
          destination: null,
        },
      },
    });
    await settle();
    expect(root.textContent).toContain(texts.modelsFolder.missing);
    expect(button(root, texts.modelsFolder.retry)).toBeDefined();
    expect(button(root, texts.modelsFolder.other)).toBeDefined();
    expect(button(root, texts.modelsFolder.default)).toBeDefined();
  });
});
