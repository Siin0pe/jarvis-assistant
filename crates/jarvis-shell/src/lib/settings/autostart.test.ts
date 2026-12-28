// @vitest-environment happy-dom
// « Lancer au démarrage » against a fake core: the switch follows
// what the system says, and the first launch's question goes once answered.
import { setLanguage } from "../language.svelte";
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import MainWindow from "../windows/MainWindow.svelte";
import AutostartQuestion from "./AutostartQuestion.svelte";
import AutostartRow from "./AutostartRow.svelte";

const state = (enabled: boolean, ask = false): CommandOutcome => ({
  status: "autostart",
  autostart: { enabled, ask },
});
const rejected = (code: "autostart_failed"): CommandOutcome => ({ status: "rejected", error: { code } });

/** A core that gives each command type its answers in order, the last one again after. */
function core(answers: Partial<Record<Command["type"], (CommandOutcome | Error)[]>>) {
  const sent: Command[] = [];
  const send: Send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    const queue = answers[command.type];
    const answer = queue && queue.length > 1 ? queue.shift() : queue?.[0];
    if (answer instanceof Error) throw answer;
    return answer ?? { status: "rejected", error: { code: "unavailable", command: command.type } };
  });
  return { send, sent };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const toggle = (root: HTMLElement) => find<HTMLInputElement>(root, 'input[role="switch"]');
const button = (root: HTMLElement, text: string) =>
  [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === text);

describe("AutostartRow", () => {
  it("says on Windows that the icon may sit under the clock's arrow", async () => {
    const { send } = core({ "autostart.get": [state(true)] });
    const root = render(AutostartRow, { send, system: "windows" });
    await settle();
    expect(root.textContent).toContain("sous la flèche ^");
    const linux = render(AutostartRow, { send, system: "linux" });
    await settle();
    expect(linux.textContent).toContain(texts.autostart.help.linux);
    expect(linux.textContent).not.toContain("flèche");
  });

  it("says on each system that Jarvis opens as the orb", () => {
    for (const help of Object.values(texts.autostart.help)) expect(help).toContain("s'ouvre en orbe");
  });

  it("reads the system again after a failed change", async () => {
    const { send } = core({
      "autostart.get": [state(false), state(true)],
      "autostart.set": [rejected("autostart_failed")],
    });
    const root = render(AutostartRow, { send });
    await settle();
    toggle(root).click();
    await settle();
    expect(toggle(root).checked).toBe(true);
    expect(root.textContent).toContain(texts.autostart.changeFailed);
    expect(toggle(root).disabled).toBe(false);
  });

  it("shows what the system says, and asks for a change", async () => {
    const { send, sent } = core({ "autostart.get": [state(true)], "autostart.set": [state(false)] });
    const root = render(AutostartRow, { send });
    await settle();
    expect(toggle(root).checked).toBe(true);
    toggle(root).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "autostart.set", enabled: false });
    expect(toggle(root).checked).toBe(false);
  });

  it("stays where the system left it, and says so", async () => {
    const { send } = core({ "autostart.get": [state(true)], "autostart.set": [state(true)] });
    const root = render(AutostartRow, { send });
    await settle();
    toggle(root).click();
    await settle();
    expect(toggle(root).checked).toBe(true);
    expect(root.textContent).toContain(texts.autostart.kept);
  });

  it("does not move on a refusal", async () => {
    const { send } = core({ "autostart.get": [state(false)], "autostart.set": [rejected("autostart_failed")] });
    const root = render(AutostartRow, { send });
    await settle();
    toggle(root).click();
    await settle();
    expect(toggle(root).checked).toBe(false);
    expect(toggle(root).disabled).toBe(false);
    expect(root.textContent).toContain(texts.autostart.changeFailed);
  });

  it("shows no switch when the start entry cannot be read, and reads it again on demand", async () => {
    const { send, sent } = core({ "autostart.get": [rejected("autostart_failed"), state(true)] });
    const root = render(AutostartRow, { send });
    await settle();
    expect(root.querySelector('input[role="switch"]')).toBeNull();
    expect(root.textContent).toContain(texts.autostart.loadFailed);

    button(root, texts.autostart.retry)?.click();
    await settle();
    expect(sent.filter((c) => c.type === "autostart.get")).toHaveLength(2);
    expect(toggle(root).checked).toBe(true);
  });

  it("shows no switch for a development build, never one announced off", async () => {
    const { send } = core({ "autostart.get": undefined });
    const root = render(AutostartRow, { send });
    await settle();
    expect(root.querySelector('input[role="switch"]')).toBeNull();
    expect(root.textContent).toContain(texts.autostart.unavailable);
    expect(button(root, texts.autostart.retry)).toBeUndefined();
    setLanguage("en");
    flushSync();
    expect(root.textContent).toContain("This version of Jarvis cannot launch at start-up.");
    setLanguage("fr");
  });
});

describe("AutostartQuestion", () => {
  it.each([
    [texts.autostart.yes, true, state(true), texts.autostart.accepted],
    [texts.autostart.no, false, state(false), texts.autostart.declined],
  ])("sends « %s » and goes away", async (label, enabled, answer, announced) => {
    const { send, sent } = core({ "autostart.get": [state(false, true)], "autostart.set": [answer] });
    const root = render(AutostartQuestion, { send });
    await settle();
    expect(sent).toEqual([{ type: "autostart.get" }]);
    button(root, label)?.click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "autostart.set", enabled });
    expect(root.textContent).not.toContain(texts.autostart.question);
    expect(root.querySelector('[role="status"]')?.textContent).toBe(announced);
    expect(document.activeElement).toBe(root.querySelector('[role="status"]'));
  });

  it("is not asked when the core does not ask", async () => {
    const { send } = core({ "autostart.get": [state(false, false)] });
    const root = render(AutostartQuestion, { send });
    await settle();
    expect(root.textContent).not.toContain(texts.autostart.question);
  });

  it("stays, with the reason, when a yes does not take", async () => {
    const { send } = core({
      "autostart.get": [state(false, true)],
      "autostart.set": [rejected("autostart_failed")],
    });
    const root = render(AutostartQuestion, { send });
    await settle();
    button(root, texts.autostart.yes)?.click();
    await settle();
    expect(root.textContent).toContain(texts.autostart.question);
    expect(root.textContent).toContain(texts.autostart.changeFailed);
  });

  it("goes after a no the system could not apply: the core keeps it", async () => {
    const { send } = core({
      "autostart.get": [state(false, true)],
      "autostart.set": [rejected("autostart_failed")],
    });
    const root = render(AutostartQuestion, { send });
    await settle();
    button(root, texts.autostart.no)?.click();
    await settle();
    expect(root.textContent).not.toContain(texts.autostart.question);
  });
});

describe("the main window", () => {
  it("asks on the full screen of the app", async () => {
    const { send, sent } = core({ "autostart.get": [state(false, true)] });
    const root = render(MainWindow, { send, windows: { reduce: async () => {}, restore: async () => {}, reduced: async () => false } });
    await settle();
    expect(sent.map((c) => c.type)).toContain("autostart.get");
    expect(root.textContent).toContain(texts.autostart.question);
  });
});
