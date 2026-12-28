// @vitest-environment happy-dom
// « Contexte » against a fake core: the four sizes, the one really used, the
// line of a brought model, and the choice sent whole at the revision read.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { render } from "../ui/test/mount";
import ContextSizeRow from "./ContextSizeRow.svelte";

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

function radios(root: HTMLElement): Record<string, boolean> {
  return Object.fromEntries([...root.querySelectorAll<HTMLInputElement>("input[type=radio]")].map((r) => [r.value, r.checked]));
}

describe("ContextSizeRow", () => {
  it("offers the four sizes and says the one in use", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ContextSizeRow, { settings: null, send, used: 131_072, brought: false });
    await settle();

    expect(radios(root)).toEqual({ automatic: true, "32k": false, "128k": false, "256k": false });
    expect(root.textContent).toContain("Taille utilisée : 128k.");
    expect(root.textContent).not.toContain(texts.contextSize.brought);
    expect(root.textContent).toContain(texts.contextSize.choices["256k"].help);
  });

  it("says a brought model keeps 32k, and no size before the model runs", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ContextSizeRow, { settings: null, send, used: null, brought: true });
    await settle();

    expect(root.textContent).toContain(texts.contextSize.brought);
    expect(root.textContent).not.toContain("Taille utilisée");
  });

  it("sends the choice whole at the revision read", async () => {
    const read = settings({ revision: 4 });
    const { send, sent } = core({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    const root = render(ContextSizeRow, { settings: null, send, used: 32_768, brought: false });
    await settle();

    root.querySelector<HTMLInputElement>('input[value="256k"]')?.click();
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, contextSize: "256k" } });
    expect(radios(root)["256k"]).toBe(true);
  });

  it("marks the choices pending with aria-disabled, and sends once while a change is on its way", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const read = settings({ revision: 4 });
    const sent: Command[] = [];
    const send = vi.fn((command: Command): Promise<CommandOutcome> => {
      sent.push(command);
      if (command.type === "settings.get") return Promise.resolve({ status: "settings", settings: read });
      if (command.type === "settings.update") return new Promise((resolve) => (answer = resolve));
      return Promise.resolve({ status: "rejected", error: { code: "unavailable", command: command.type } });
    });
    const root = render(ContextSizeRow, { settings: null, send, used: 32_768, brought: false });
    await settle();

    root.querySelector<HTMLInputElement>('input[value="256k"]')?.click();
    flushSync();
    for (const radio of root.querySelectorAll<HTMLInputElement>("input[type=radio]")) {
      expect(radio.getAttribute("aria-disabled")).toBe("true");
      expect(radio.hasAttribute("disabled")).toBe(false);
    }
    const other = root.querySelector<HTMLInputElement>('input[value="128k"]');
    other?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    other?.click();
    flushSync();
    expect(other?.checked).toBe(false);
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();

    // The arrow refused while pending does not hold back the next click.
    other?.click();
    flushSync();
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(2);
  });
});
