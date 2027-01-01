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

function list(root: HTMLElement): HTMLSelectElement {
  const found = root.querySelector("select");
  if (found === null) throw new Error("no list");
  return found;
}

function pick(root: HTMLElement, value: string): void {
  list(root).value = value;
  list(root).dispatchEvent(new Event("change", { bubbles: true }));
  flushSync();
}

describe("ContextSizeRow", () => {
  it("offers the four sizes and says the one in use", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ContextSizeRow, { settings: null, send, used: 131_072, brought: false });
    await settle();

    expect([...list(root).options].map((option) => option.value)).toEqual(["automatic", "32k", "128k", "256k"]);
    expect(list(root).value).toBe("automatic");
    expect(root.textContent).toContain(texts.contextSize.intro);
    expect(root.textContent).toContain("Taille utilisée : 128k.");
    expect(root.textContent).not.toContain(texts.contextSize.brought);
    const ids = (list(root).getAttribute("aria-describedby") ?? "").split(" ");
    const described = ids.map((id) => root.querySelector(`[id="${id}"]`)?.textContent).join(" ");
    expect(described).toContain(texts.contextSize.intro);
    expect(described).toContain("Taille utilisée : 128k.");
  });

  it("says a brought model keeps 32k, and no size before the model runs", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ContextSizeRow, { settings: null, send, used: null, brought: true });
    await settle();

    expect(root.textContent).toContain(texts.contextSize.brought);
    expect(root.textContent).toContain(texts.contextSize.choices.automatic.help);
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

    pick(root, "256k");
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, contextSize: "256k" } });
    expect(list(root).value).toBe("256k");
  });

  it("marks the list pending with aria-disabled, and sends once while a change is on its way", async () => {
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

    pick(root, "256k");
    expect(list(root).getAttribute("aria-disabled")).toBe("true");
    expect(list(root).hasAttribute("disabled")).toBe(false);
    pick(root, "128k");
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });
});
