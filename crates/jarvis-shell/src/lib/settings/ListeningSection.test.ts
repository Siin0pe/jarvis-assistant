// @vitest-environment happy-dom
// The listening section against a fake core: the keys recorded
// and sent, the core's refusals, the shortcuts' states, the automatic pause.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { Event } from "../protocol/Event";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import settingsFixture from "../protocol/fixtures/outcomes/settings.get.json";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import ListeningSection from "./ListeningSection.svelte";

const SETTINGS = (settingsFixture as Extract<CommandOutcome, { status: "settings" }>).settings;

const ACTIVE: ShortcutStatus[] = [
  { action: "wake", keys: "Control+Space", state: "active" },
  { action: "pause", keys: "Control+Shift+KeyP", state: "active" },
  { action: "stop", keys: "Control+Shift+KeyS", state: "active" },
];

/**
 * A core that lists `ACTIVE` and its settings, and answers changes from
 * `answers`, in order. An accepted change raises the settings' revision as
 * the core does, and a `settings.update` at an older revision is a conflict.
 */
function core(answers: (CommandOutcome | Error)[] = []): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  let settings: CoreSettings = SETTINGS;
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "shortcut.list") return { status: "shortcuts", shortcuts: ACTIVE };
    if (command.type === "settings.get") return { status: "settings", settings };
    if (command.type === "settings.update" && command.settings.revision !== settings.revision) {
      return { status: "rejected", error: { code: "conflict", current: settings.revision } };
    }
    const answer = answers.shift() ?? { status: "accepted" };
    if (answer instanceof Error) throw answer;
    if (answer.status === "accepted") {
      const next = command.type === "settings.update" ? command.settings : settings;
      settings = { ...next, revision: settings.revision + 1 };
    }
    return answer;
  });
  return { send, sent };
}

/** Picks `ms` in the automatic pause's list. */
async function choose(root: HTMLElement, ms: number): Promise<void> {
  const select = find<HTMLSelectElement>(root, "select");
  select.value = String(ms);
  select.dispatchEvent(new window.Event("change", { bubbles: true }));
  await settle();
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

function publisher(store: HudStore): (event: Event) => void {
  let seq = 0;
  return (event) => {
    seq += 1;
    store.receive({ seq, tsMs: seq, turnId: null, event });
    flushSync();
  };
}

/** The card of a command, by the words said. */
function card(root: HTMLElement, say: string): HTMLElement {
  const found = [...root.querySelectorAll<HTMLElement>(".command")].find((c) => c.querySelector(".title")?.textContent === say);
  if (!found) throw new Error(`no card ${say}`);
  return found;
}

/** The last command of `type` sent. */
function last<T extends Command["type"]>(sent: Command[], type: T): Extract<Command, { type: T }> | undefined {
  return sent.filter((c): c is Extract<Command, { type: T }> => c.type === type).at(-1);
}

const keysOf = (c: HTMLElement) => [...c.querySelectorAll(".kbds kbd")].map((k) => k.textContent);
const button = (c: HTMLElement) => find<HTMLButtonElement>(c, "button");

/** Presses keys on the card's button, as a keyboard would. */
async function press(c: HTMLElement, code: string, mods: Partial<KeyboardEventInit> = {}): Promise<KeyboardEvent> {
  const event = new KeyboardEvent("keydown", { code, key: code, bubbles: true, cancelable: true, ...mods });
  button(c).dispatchEvent(event);
  await settle();
  return event;
}

async function mounted(send: Send, store = new HudStore({ now: () => 0 })): Promise<HTMLElement> {
  const root = render(ListeningSection, { hud: store.state, send });
  await settle();
  return root;
}

describe("ListeningSection", () => {
  it("shows the three commands with their keys, from shortcut.list", async () => {
    const root = await mounted(core().send);
    expect(keysOf(card(root, "« Jarvis »"))).toEqual(["Ctrl", "Espace"]);
    expect(keysOf(card(root, "« Jarvis, pause »"))).toEqual(["Ctrl", "Maj", "P"]);
    expect(keysOf(card(root, "« Jarvis, stop »"))).toEqual(["Ctrl", "Maj", "S"]);
    expect(card(root, "« Jarvis, stop »").textContent).toContain("Arrête d'écouter et ferme la conversation.");
  });

  it("records the keys pressed after « Modifier » and sends them", async () => {
    const { send, sent } = core([{ status: "accepted" }]);
    const root = await mounted(send);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();
    expect(button(pause).getAttribute("aria-pressed")).toBe("true");
    await press(pause, "ControlLeft", { ctrlKey: true });
    expect(sent.filter((c) => c.type === "shortcut.set")).toEqual([]);
    const event = await press(pause, "KeyJ", { ctrlKey: true, shiftKey: true });
    expect(event.defaultPrevented).toBe(true);
    expect(last(sent, "shortcut.set")).toEqual({ type: "shortcut.set", action: "pause", keys: "Control+Shift+KeyJ" });
    expect(keysOf(pause)).toEqual(["Ctrl", "Maj", "J"]);
    expect(button(pause).getAttribute("aria-pressed")).toBe("false");
  });

  it("shows each refusal as the core gives it, keeps the old keys and goes on recording", async () => {
    const { send, sent } = core([
      { status: "rejected", error: { code: "shortcut_invalid", keys: "KeyJ" } },
      { status: "rejected", error: { code: "shortcut_in_use", keys: "Control+Space", action: "wake" } },
      { status: "rejected", error: { code: "shortcut_refused", keys: "Alt+F4" } },
    ]);
    const root = await mounted(send);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();

    await press(pause, "KeyJ");
    expect(pause.textContent).toContain("J : ajoute Ctrl, Alt ou");
    await press(pause, "Space", { ctrlKey: true });
    expect(pause.textContent).toContain("Ctrl + Espace : ces touches sont déjà celles de « Jarvis ».");
    await press(pause, "F4", { altKey: true });
    expect(pause.textContent).toContain("Alt + F4 : ces touches sont déjà prises.");

    expect(sent.filter((c) => c.type === "shortcut.set").map((c) => (c as { keys: string }).keys)).toEqual([
      "KeyJ",
      "Control+Space",
      "Alt+F4",
    ]);
    expect(button(pause).getAttribute("aria-pressed")).toBe("true");
    await press(pause, "Escape");
    expect(keysOf(pause)).toEqual(["Ctrl", "Maj", "P"]);
  });

  it("gives up on Escape without sending, and Escape never leaves the settings", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    const stop = card(root, "« Jarvis, stop »");
    button(stop).click();
    flushSync();
    const event = await press(stop, "Escape");
    expect(event.defaultPrevented).toBe(true);
    expect(sent.some((c) => c.type === "shortcut.set")).toBe(false);
    expect(button(stop).getAttribute("aria-pressed")).toBe("false");
  });

  it("says the core cannot be reached when the command fails", async () => {
    const root = await mounted(core([new Error("no core")]).send);
    const wake = card(root, "« Jarvis »");
    button(wake).click();
    flushSync();
    await press(wake, "KeyK", { altKey: true });
    expect(wake.textContent).toContain("Jarvis ne répond pas : le raccourci n'a pas changé.");
  });

  it("follows shortcuts.state over the list, with the state of each shortcut", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = await mounted(core().send, store);
    publisher(store)({
      type: "shortcuts.state",
      shortcuts: [
        { action: "wake", keys: "Control+Space", state: "unavailable" },
        { action: "pause", keys: "Alt+KeyP", state: "refused" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "active" },
      ],
    });
    expect(card(root, "« Jarvis »").textContent).toContain("Les raccourcis ne marchent pas sur ce système.");
    expect(keysOf(card(root, "« Jarvis, pause »"))).toEqual(["Alt", "P"]);
    expect(card(root, "« Jarvis, pause »").textContent).toContain("Ces touches sont déjà prises : ce raccourci ne marche pas");
    expect(card(root, "« Jarvis, stop »").querySelector('[data-tone="error"]')).toBeNull();
  });

  it("lets the core's shortcuts replace the keys it accepted", async () => {
    const store = new HudStore({ now: () => 0 });
    const root = await mounted(core().send, store);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();
    await press(pause, "KeyJ", { ctrlKey: true, shiftKey: true });
    expect(keysOf(pause)).toEqual(["Ctrl", "Maj", "J"]);

    // The system finally refused the keys accepted: the card shows the core.
    publisher(store)({
      type: "shortcuts.state",
      shortcuts: [
        { action: "wake", keys: "Control+Space", state: "active" },
        { action: "pause", keys: "Control+Shift+KeyP", state: "refused" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "active" },
      ],
    });
    expect(keysOf(pause)).toEqual(["Ctrl", "Maj", "P"]);
    expect(pause.textContent).toContain("Ces touches sont déjà prises : ce raccourci ne marche pas");
  });

  it("sends the automatic pause chosen with the settings read, and shows it", async () => {
    const { send, sent } = core([{ status: "accepted" }]);
    const root = await mounted(send);
    const select = find<HTMLSelectElement>(root, "select");
    expect(select.value).toBe("60000");
    select.value = "300000";
    select.dispatchEvent(new window.Event("change", { bubbles: true }));
    await settle();
    const update = last(sent, "settings.update");
    expect(update?.settings).toEqual({ ...SETTINGS, autoPauseMs: 300_000 } satisfies CoreSettings);
    expect(find<HTMLSelectElement>(root, "select").value).toBe("300000");
  });

  it("drops the load failure once the core reports the settings", async () => {
    const answers = core().send;
    const send: Send = async (command) => {
      if (command.type === "settings.get") throw new Error("unreachable");
      return answers(command);
    };
    const store = new HudStore({ now: () => 0 });
    const root = await mounted(send, store);
    expect(root.querySelector(".listening-problem")).not.toBeNull();
    publisher(store)({ type: "settings.changed", settings: SETTINGS });
    expect(root.querySelector("select")).not.toBeNull();
    expect(root.querySelector(".listening-problem")).toBeNull();
  });

  it("applies a second pause chosen before the first one is answered", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    const select = find<HTMLSelectElement>(root, "select");
    for (const ms of ["300000", "120000"]) {
      select.value = ms;
      select.dispatchEvent(new window.Event("change", { bubbles: true }));
    }
    await settle();
    await settle();
    expect(last(sent, "settings.update")?.settings).toMatchObject({ revision: SETTINGS.revision + 1, autoPauseMs: 120_000 });
    expect(root.textContent).not.toContain("ont changé entre-temps");
  });

  it("puts the core's value back when it refuses the automatic pause", async () => {
    const { send } = core([{ status: "rejected", error: { code: "invalid_argument", reason: "autoPauseMs cannot be 0" } }]);
    const root = await mounted(send);
    const select = find<HTMLSelectElement>(root, "select");
    select.value = "30000";
    select.dispatchEvent(new window.Event("change", { bubbles: true }));
    await settle();
    expect(find<HTMLSelectElement>(root, "select").value).toBe("60000");
    expect(root.textContent).toContain("Jarvis refuse cette durée : choisis-en une autre.");
    expect(root.textContent).not.toContain("autoPauseMs");
  });

  it("sends a second change at the revision the first one made, with no event", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    await choose(root, 300_000);
    await choose(root, 120_000);
    const updates = sent.filter((c): c is Extract<Command, { type: "settings.update" }> => c.type === "settings.update");
    expect(updates.map((u) => u.settings.revision)).toEqual([SETTINGS.revision, SETTINGS.revision + 1]);
    expect(root.textContent).not.toContain("ont changé entre-temps");
    expect(find<HTMLSelectElement>(root, "select").value).toBe("120000");
  });

  it("sends the pause at the revision a new shortcut made", async () => {
    const { send, sent } = core();
    const root = await mounted(send);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();
    await press(pause, "KeyJ", { ctrlKey: true, shiftKey: true });
    await choose(root, 300_000);
    expect(last(sent, "settings.update")?.settings.revision).toBe(SETTINGS.revision + 1);
  });

  it("keeps a change accepted earlier when a later one fails", async () => {
    const root = await mounted(core([{ status: "accepted" }, new Error("no core")]).send);
    await choose(root, 300_000);
    await choose(root, 600_000);
    expect(root.textContent).toContain("Jarvis ne répond pas : le retour au repos n'a pas changé.");
    expect(find<HTMLSelectElement>(root, "select").value).toBe("300000");
  });

  it("keeps every key from the page while keys are being sent", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const send: Send = async (command) => {
      if (command.type === "shortcut.list") return { status: "shortcuts", shortcuts: ACTIVE };
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      return await new Promise<CommandOutcome>((resolve) => (answer = resolve));
    };
    const root = await mounted(send);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();
    await press(pause, "KeyJ", { ctrlKey: true, shiftKey: true });
    const escape = await press(pause, "Escape");
    const repeat = await press(pause, "Enter", { repeat: true });
    expect([escape.defaultPrevented, repeat.defaultPrevented]).toEqual([true, true]);
    answer({ status: "accepted" });
    await settle();
  });

  it("ends the recording when the focus left the card while keys were sent", async () => {
    let answer: (outcome: CommandOutcome) => void = () => {};
    const send: Send = async (command) => {
      if (command.type === "shortcut.list") return { status: "shortcuts", shortcuts: ACTIVE };
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      return await new Promise<CommandOutcome>((resolve) => (answer = resolve));
    };
    const root = await mounted(send);
    const pause = card(root, "« Jarvis, pause »");
    button(pause).click();
    flushSync();
    await press(pause, "Space", { ctrlKey: true });
    button(card(root, "« Jarvis »")).focus();
    answer({ status: "rejected", error: { code: "shortcut_in_use", keys: "Control+Space", action: "wake" } });
    await settle();
    expect(button(pause).getAttribute("aria-pressed")).toBe("false");
    expect(pause.textContent).toContain("ces touches sont déjà celles de « Jarvis »");
  });
});
