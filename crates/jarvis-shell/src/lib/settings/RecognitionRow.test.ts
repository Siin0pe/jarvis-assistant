// @vitest-environment happy-dom
// « Modèle de reconnaissance » against a fake core: the choice sent whole at
// the revision read, a refusal, the line of a model downloading, and the
// names its list gives each model.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import { recognitionDownload, recognitionOptions } from "./recognition";
import RecognitionRow from "./RecognitionRow.svelte";

type Answers = Partial<Record<Command["type"], CommandOutcome>>;

function core(answers: Answers): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    return answers[command.type] ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function pick(select: HTMLSelectElement, value: string): void {
  select.value = value;
  select.dispatchEvent(new Event("change", { bubbles: true }));
}

function item(part: ModelItem["part"], status: ModelItem["status"], doneBytes = 0): ModelItem {
  return { modelId: `${part}-model`, part, lang: null, status, doneBytes, totalBytes: 1_000 };
}

function install(items: ModelItem[]): ModelInstall {
  return { phase: "running", items, doneBytes: 0, totalBytes: 0, remainingMs: null, error: null };
}

describe("RecognitionRow", () => {
  it("sends the model chosen whole at the revision read, then reads the settings again", async () => {
    const read = settings({ revision: 4 });
    const { send, sent } = core({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    const changed = vi.fn();
    const root = render(RecognitionRow, { settings: null, models: null, send, changed });
    await settle();
    const list = find<HTMLSelectElement>(root, "select");
    expect([...list.options].map((o) => o.value)).toEqual(["light", "medium", "heavy"]);
    expect(list.value).toBe("light");

    pick(list, "heavy");
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, recognitionModel: "heavy" } });
    expect(find<HTMLSelectElement>(root, "select").value).toBe("heavy");
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
    expect(changed).toHaveBeenCalledOnce();
  });

  it("stays on the model the core keeps when the change is refused", async () => {
    const { send } = core({
      "settings.get": { status: "settings", settings: settings({ recognitionModel: "medium" }) },
      "settings.update": { status: "rejected", error: { code: "conflict", current: 2 } },
    });
    const root = render(RecognitionRow, { settings: null, models: null, send });
    await settle();

    pick(find<HTMLSelectElement>(root, "select"), "light");
    await settle();

    expect(find<HTMLSelectElement>(root, "select").value).toBe("medium");
    expect(root.textContent).toContain(texts.recognition.conflict);
  });

  it("says how far the model chosen has downloaded, and nothing once every listening model is in", () => {
    expect(recognitionDownload(null)).toBeNull();
    expect(
      recognitionDownload(install([item("listening", { state: "ready" }), item("language", { state: "downloading" })])),
    ).toBeNull();
    expect(recognitionDownload(install([item("listening", { state: "downloading" }, 425)]))).toBe(
      texts.recognition.downloading(42),
    );
    expect(recognitionDownload(install([item("listening", { state: "failed", failure: "server" })]))).toBe(
      texts.recognition.downloadFailed,
    );
  });

  it("names the model chosen « en cours » while it downloads, with its size only before", () => {
    const labels = (chosen: Parameters<typeof recognitionOptions>[0], models: ModelInstall | null) =>
      recognitionOptions(chosen, models).map((option) => option.label);

    expect(labels("light", null)).toEqual(["Léger", "Moyen (150 Mo à télécharger)", "Lourd (490 Mo à télécharger)"]);
    expect(labels("heavy", install([item("listening", { state: "ready" }), item("listening", { state: "downloading" })]))).toEqual([
      "Léger",
      "Moyen (150 Mo à télécharger)",
      "Lourd (en cours)",
    ]);
    expect(labels("heavy", install([item("listening", { state: "ready" })]))).toEqual([
      "Léger",
      "Moyen (150 Mo à télécharger)",
      "Lourd",
    ]);
    expect(labels("light", install([item("listening", { state: "waiting" })]))[0]).toBe("Léger (en cours)");
    expect(labels("medium", install([item("listening", { state: "failed", failure: "server" })]))[1]).toBe(
      "Moyen (150 Mo à télécharger)",
    );
  });

  it("says which model the journey recommends for the processor", () => {
    const labels = recognitionOptions("medium", null, "medium").map((option) => option.label);

    expect(labels).toEqual(["Léger", "Moyen (150 Mo à télécharger) · recommandé", "Lourd (490 Mo à télécharger)"]);
    expect(recognitionOptions("light", null, null).map((option) => option.label)[1]).toBe("Moyen (150 Mo à télécharger)");
  });

  it("puts its label above the list in the journey, without the line of progress", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings({ recognitionModel: "heavy" }) } });
    const root = render(RecognitionRow, {
      settings: null,
      models: install([item("listening", { state: "downloading" }, 425)]),
      send,
      stacked: true,
    });
    await settle();

    const field = find(root, ".field");
    expect(field.firstElementChild?.tagName).toBe("LABEL");
    expect(root.textContent).not.toContain(texts.recognition.downloading(42));
    expect(find<HTMLSelectElement>(root, "select").selectedOptions[0]?.textContent).toBe("Lourd (en cours)");
  });
});
