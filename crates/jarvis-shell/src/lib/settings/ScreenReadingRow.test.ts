// @vitest-environment happy-dom
// « Lecture de l'écran » against a fake core: the core's reading checked,
// each choice with its measured time, the choice sent whole at the revision
// read, and a refusal that leaves the core's reading.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { render } from "../ui/test/mount";
import ScreenReadingRow from "./ScreenReadingRow.svelte";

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

function choose(root: HTMLElement, value: string): void {
  const radio = root.querySelector<HTMLInputElement>(`input[value=${value}]`);
  if (radio === null) throw new Error(`no radio ${value}`);
  radio.click();
  flushSync();
}

describe("ScreenReadingRow", () => {
  it("checks the core's reading and says each choice's time", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    expect(radios(root)).toEqual({ fast: true, precise: false });
    expect(root.textContent).toContain(texts.screenReading.title);
    expect(root.textContent).toContain(texts.screenReading.choices.fast.help);
    expect(root.textContent).toContain(texts.screenReading.choices.precise.help);
  });

  it("sends the choice whole at the revision read, then reads the settings again", async () => {
    const read = settings({ revision: 4 });
    const { send, sent } = core({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    choose(root, "precise");
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, screenReading: "precise" } });
    expect(radios(root)).toEqual({ fast: false, precise: true });
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
  });

  it("moves the choice with the arrow keys without sending it, and applies it with Enter", async () => {
    const read = settings({ revision: 4 });
    const { send, sent } = core({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();
    const fieldset = root.querySelector("fieldset");
    if (fieldset === null) throw new Error("no fieldset");

    fieldset.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }));
    choose(root, "precise");
    await settle();
    expect(sent.filter((c) => c.type === "settings.update")).toHaveLength(0);
    expect(root.textContent).toContain(texts.screenReading.apply);

    fieldset.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await settle();
    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, screenReading: "precise" } });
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
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    choose(root, "precise");
    for (const radio of root.querySelectorAll<HTMLInputElement>("input[type=radio]")) {
      expect(radio.getAttribute("aria-disabled")).toBe("true");
      expect(radio.hasAttribute("disabled")).toBe(false);
    }
    const fast = root.querySelector<HTMLInputElement>('input[value="fast"]');
    fast?.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true }));
    choose(root, "fast");
    expect(root.querySelector<HTMLInputElement>('input[value="fast"]')?.checked).toBe(false);
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();

    // The arrow refused while pending does not hold back the next click.
    choose(root, "fast");
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(2);
  });

  it("stays on the core's reading when the change is refused", async () => {
    const { send } = core({
      "settings.get": { status: "settings", settings: settings({ screenReading: "precise" }) },
      "settings.update": { status: "rejected", error: { code: "conflict", current: 2 } },
    });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    choose(root, "fast");
    await settle();

    expect(radios(root)).toEqual({ fast: false, precise: true });
    expect(root.textContent).toContain(texts.screenReading.conflict);
  });

  it("shows nothing until the core's settings are read", async () => {
    const { send } = core({});
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    expect(radios(root)).toEqual({});
  });
});
