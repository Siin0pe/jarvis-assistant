// @vitest-environment happy-dom
// « Lecture de l'écran » against a fake core: the core's reading pressed,
// its help, the choice sent whole at the revision read, and a refusal that
// leaves the core's reading.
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

function pressed(root: HTMLElement): Record<string, boolean> {
  return Object.fromEntries(
    [...root.querySelectorAll("[role=group] button")].map((b) => [b.textContent?.trim(), b.getAttribute("aria-pressed") === "true"]),
  );
}

const FAST = texts.screenReading.choices.fast.title;
const PRECISE = texts.screenReading.choices.precise.title;

function choose(root: HTMLElement, title: string): void {
  const found = [...root.querySelectorAll<HTMLButtonElement>("[role=group] button")].find((b) => b.textContent?.trim() === title);
  if (!found) throw new Error(`no choice ${title}`);
  found.click();
  flushSync();
}

describe("ScreenReadingRow", () => {
  it("presses the core's reading and says what it costs", async () => {
    const { send } = core({ "settings.get": { status: "settings", settings: settings() } });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    expect(pressed(root)).toEqual({ [FAST]: true, [PRECISE]: false });
    expect(root.textContent).toContain(texts.screenReading.title);
    expect(root.textContent).toContain(texts.screenReading.choices.fast.help);
    expect(root.textContent).not.toContain(texts.screenReading.choices.precise.help);
    const held = root.querySelector('[role=group] button[aria-pressed="true"]');
    const described = held?.getAttribute("aria-describedby") ?? "";
    expect(root.querySelector(`[id="${described}"]`)?.textContent).toContain(texts.screenReading.choices.fast.help);
  });

  it("sends the choice whole at the revision read, then reads the settings again", async () => {
    const read = settings({ revision: 4 });
    const { send, sent } = core({
      "settings.get": { status: "settings", settings: read },
      "settings.update": { status: "accepted" },
    });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    choose(root, PRECISE);
    await settle();

    expect(sent).toContainEqual({ type: "settings.update", settings: { ...read, screenReading: "precise" } });
    expect(pressed(root)).toEqual({ [FAST]: false, [PRECISE]: true });
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
  });

  it("marks the choices disabled with aria-disabled, and sends once while a change is on its way", async () => {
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

    choose(root, PRECISE);
    for (const button of root.querySelectorAll("[role=group] button")) {
      expect(button.getAttribute("aria-disabled")).toBe("true");
      expect(button.hasAttribute("disabled")).toBe(false);
    }
    choose(root, PRECISE);
    expect(sent.filter((command) => command.type === "settings.update")).toHaveLength(1);
    answer({ status: "accepted" });
    await settle();
  });

  it("stays on the core's reading when the change is refused", async () => {
    const { send } = core({
      "settings.get": { status: "settings", settings: settings({ screenReading: "precise" }) },
      "settings.update": { status: "rejected", error: { code: "conflict", current: 2 } },
    });
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    choose(root, FAST);
    await settle();

    expect(pressed(root)).toEqual({ [FAST]: false, [PRECISE]: true });
    expect(root.textContent).toContain(texts.screenReading.conflict);
  });

  it("shows nothing until the core's settings are read", async () => {
    const { send } = core({});
    const root = render(ScreenReadingRow, { settings: null, send });
    await settle();

    expect(pressed(root)).toEqual({});
  });
});
