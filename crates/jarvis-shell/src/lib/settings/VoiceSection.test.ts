// @vitest-environment happy-dom
// The voice section against a fake core (JAR-151): each setting is sent as
// the core expects it, follows `settings.changed` and `voice.output`, and
// goes back to the core's value when the core refuses it. The voices come
// from `voice.list` and are tested with `voice.test` (JAR-171).
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { Event } from "../protocol/Event";
import { HudStore } from "../stores/hud.svelte";
import { find, render } from "../ui/test/mount";
import VoiceSection from "./VoiceSection.svelte";

const SETTINGS: CoreSettings = {
  revision: 4,
  language: "fr",
  idleTimeoutMs: 8000,
  autoPauseMs: 60000,
  followUpMs: 20000,
  wakeWord: true,
  wakeThreshold: 50,
  inputDevice: null,
  voices: {},
  voiceOutput: true,
  echoCancellation: true,
  thinking: false,
  quietHours: null,
  autoUpdateCheck: true,
  updateChannel: "live",
  reducedMotion: false,
  showTelemetry: true,
  memory: true,
  shortcuts: { wake: "Control+Space", pause: "Control+Shift+KeyP", stop: "Control+Shift+KeyS" },
};

const DEVICES: CommandOutcome = {
  status: "audio_devices",
  devices: [
    { id: "mic-a", name: "Micro interne", isDefault: true },
    { id: "mic-b", name: "Casque USB", isDefault: false },
  ],
};

const VOICES: CommandOutcome = {
  status: "voices",
  voices: [
    { id: "pocket-tts-fr-estelle", lang: "fr", name: "Estelle", installed: true },
    { id: "pocket-tts-en-azelma", lang: "en", name: "Azelma", installed: true },
    { id: "vits-coqui-fr-css10", lang: "fr", name: "Coqui CSS10", installed: false },
    { id: "fr-other", lang: "fr", name: "Autre", installed: true },
  ],
};

/** A core that reads `SETTINGS`, `DEVICES` and `VOICES`, and answers the rest with `answer`. */
function core(answer: CommandOutcome | Error = { status: "accepted" }): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
    if (command.type === "audio.devices") return DEVICES;
    if (command.type === "voice.list") return VOICES;
    if (answer instanceof Error) throw answer;
    return answer;
  });
  return { send, sent };
}

/**
 * A core that reads `SETTINGS`, `DEVICES` and `VOICES`, applies an accepted
 * `settings.update` and raises the settings' revision as the core does; a
 * change sent at an older revision is refused as a conflict (JAR-235).
 */
function advancingCore(): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  let settings: CoreSettings = SETTINGS;
  const send = vi.fn(async (command: Command): Promise<CommandOutcome> => {
    sent.push(command);
    if (command.type === "settings.get") return { status: "settings", settings };
    if (command.type === "audio.devices") return DEVICES;
    if (command.type === "voice.list") return VOICES;
    if (command.type === "settings.update") {
      if (command.settings.revision !== settings.revision) {
        return { status: "rejected", error: { code: "conflict", current: settings.revision } };
      }
      settings = { ...command.settings, revision: settings.revision + 1 };
      return { status: "accepted" };
    }
    if (command.type === "voice.output") {
      settings = { ...settings, voiceOutput: command.enabled, revision: settings.revision + 1 };
      return { status: "accepted" };
    }
    return { status: "accepted" };
  });
  return { send, sent };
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

/** The control of the row labelled `label`. */
function control<E extends HTMLElement>(root: HTMLElement, label: string): E {
  const name = [...root.querySelectorAll("label")].find((l) => l.textContent?.trim() === label);
  if (!name) throw new Error(`no row ${label}`);
  return find<E>(root, `#${CSS.escape(name.htmlFor)}`);
}

function toggle(input: HTMLInputElement): void {
  input.click();
}

function choose(element: HTMLInputElement | HTMLSelectElement, value: string): void {
  element.value = value;
  element.dispatchEvent(new window.Event("change", { bubbles: true }));
}

/** The last command of `type` sent. */
function last<T extends Command["type"]>(sent: Command[], type: T): Extract<Command, { type: T }> | undefined {
  return sent.filter((c): c is Extract<Command, { type: T }> => c.type === type).at(-1);
}

async function mounted(send: Send): Promise<{ root: HTMLElement; store: HudStore }> {
  const store = new HudStore({ now: () => 0 });
  const root = render(VoiceSection, { hud: store.state, send });
  await settle();
  return { root, store };
}

const WAKE = "Réveiller Jarvis en disant son nom";
const OUTPUT = "Réponses à voix haute";
const SENSITIVITY = "Sensibilité du réveil";
const MICROPHONE = "Micro";
const VOICE = "Voix de Jarvis";

function testButton(root: HTMLElement): HTMLButtonElement {
  const button = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Tester la voix");
  if (!button) throw new Error("no test button");
  return button;
}

describe("VoiceSection", () => {
  it("shows the core's settings", async () => {
    const { root } = await mounted(core().send);
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(true);
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(true);
    const slider = control<HTMLInputElement>(root, SENSITIVITY);
    expect([slider.min, slider.max, slider.value]).toEqual(["0", "100", "50"]);
    expect(slider.getAttribute("aria-valuetext")).toBe("50 sur 100, plus haut se réveille plus facilement");
    expect(control<HTMLSelectElement>(root, MICROPHONE).value).toBe("");
  });

  it("turns waking on the name off with settings.update, keeping the sensitivity", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, wakeWord: false } });
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(false);
    const slider = control<HTMLInputElement>(root, SENSITIVITY);
    expect(slider.disabled).toBe(true);
    expect(slider.value).toBe("50");
    expect(root.textContent).toContain("le raccourci réveille toujours Jarvis");
  });

  it("sends the sensitivity on the core's own scale, and follows settings.changed", async () => {
    const { send, sent } = core();
    const { root, store } = await mounted(send);
    choose(control(root, SENSITIVITY), "65");
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, wakeThreshold: 65 } });
    expect(control<HTMLInputElement>(root, SENSITIVITY).value).toBe("65");

    // The core applied another value meanwhile: its revision wins.
    publisher(store)({ type: "settings.changed", settings: { ...SETTINGS, revision: 5, wakeThreshold: 60 } });
    expect(control<HTMLInputElement>(root, SENSITIVITY).value).toBe("60");
    expect(control<HTMLInputElement>(root, SENSITIVITY).getAttribute("aria-valuetext")).toContain("60 sur 100");
  });

  it("says 0 never wakes Jarvis", async () => {
    const { root } = await mounted(core().send);
    choose(control(root, SENSITIVITY), "0");
    await settle();
    expect(control(root, SENSITIVITY).getAttribute("aria-valuetext")).toBe("0 sur 100 : Jarvis ne se réveille plus à son nom");
  });

  it("cuts the voice with voice.output, the switch moving with the core's event", async () => {
    const { send, sent } = core();
    const { root, store } = await mounted(send);
    expect(control(root, OUTPUT).getAttribute("role")).toBe("switch");
    toggle(control(root, OUTPUT));
    await settle();
    expect(last(sent, "voice.output")).toEqual({ type: "voice.output", enabled: false });
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(true);

    publisher(store)({ type: "voice.output", enabled: false });
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(false);
  });

  it("follows a voice cut and restored by voice, even right after a click", async () => {
    const { send } = core();
    const { root, store } = await mounted(send);
    toggle(control(root, OUTPUT));
    await settle();
    // The click's event and « reparle »'s reach the page in one batch.
    store.receive({ seq: 1, tsMs: 1, turnId: null, event: { type: "voice.output", enabled: false } });
    store.receive({ seq: 2, tsMs: 2, turnId: null, event: { type: "voice.output", enabled: true } });
    flushSync();
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(true);

    store.receive({ seq: 3, tsMs: 3, turnId: null, event: { type: "voice.output", enabled: false } });
    flushSync();
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(false);
  });

  it("lists the microphones after the system's own, and sends the one chosen", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    const select = control<HTMLSelectElement>(root, MICROPHONE);
    expect([...select.options].map((o) => [o.value, o.text])).toEqual([
      ["", "Micro du système"],
      ["mic-a", "Micro interne (par défaut)"],
      ["mic-b", "Casque USB"],
    ]);
    choose(select, "mic-b");
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, inputDevice: "mic-b" } });

    choose(control(root, MICROPHONE), "");
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, inputDevice: null } });
  });

  it("puts a refused change back and says why", async () => {
    const { send } = core({ status: "rejected", error: { code: "invalid_argument", reason: "no microphone mic-b" } });
    const { root } = await mounted(send);
    choose(control(root, MICROPHONE), "mic-b");
    await settle();
    expect(control<HTMLSelectElement>(root, MICROPHONE).value).toBe("");
    expect(find(root, "[role=status].live").textContent).toContain("Réglage refusé : no microphone mic-b");
  });

  it("reads the settings again after a conflict", async () => {
    const { send, sent } = core({ status: "rejected", error: { code: "conflict", current: 7 } });
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    await settle();
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(true);
    expect(root.textContent).toContain("Les réglages ont changé ailleurs");
  });

  it("sends a second change at the revision the first one made, with no event", async () => {
    const { send, sent } = advancingCore();
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    await settle();
    choose(control(root, MICROPHONE), "mic-b");
    await settle();
    const updates = sent.filter((c): c is Extract<Command, { type: "settings.update" }> => c.type === "settings.update");
    expect(updates.map((u) => u.settings.revision)).toEqual([SETTINGS.revision, SETTINGS.revision + 1]);
    expect(updates.at(-1)?.settings).toMatchObject({ wakeWord: false, inputDevice: "mic-b" });
    expect(control<HTMLSelectElement>(root, MICROPHONE).value).toBe("mic-b");
    expect(root.textContent).not.toContain("ont changé ailleurs");
  });

  it("sends a change at the revision the spoken answers' switch made, with no event", async () => {
    const { send, sent } = advancingCore();
    const { root } = await mounted(send);
    toggle(control(root, OUTPUT));
    await settle();
    choose(control(root, MICROPHONE), "mic-b");
    await settle();
    expect(last(sent, "settings.update")?.settings).toMatchObject({
      revision: SETTINGS.revision + 1,
      voiceOutput: false,
      inputDevice: "mic-b",
    });
    expect(root.textContent).not.toContain("ont changé ailleurs");
  });

  it("puts the voice back when the core cannot be reached", async () => {
    const { root } = await mounted(core(new Error("not in Tauri")).send);
    toggle(control(root, OUTPUT));
    await settle();
    expect(control<HTMLInputElement>(root, OUTPUT).checked).toBe(true);
    expect(root.textContent).toContain("Jarvis ne répond pas");
  });

  it("lists the voices of the settings' language by name, a voice to download not choosable", async () => {
    const { root } = await mounted(core().send);
    const select = control<HTMLSelectElement>(root, VOICE);
    expect(select.disabled).toBe(false);
    expect([...select.options].map((o) => [o.value, o.text, o.disabled])).toEqual([
      ["pocket-tts-fr-estelle", "Estelle", false],
      ["vits-coqui-fr-css10", "Coqui CSS10 (à télécharger)", true],
      ["fr-other", "Autre", false],
    ]);
    // No choice in the settings: the language's first voice, as the core.
    expect(select.value).toBe("pocket-tts-fr-estelle");
  });

  it("sends the voice chosen for the settings' language, keeping the others", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    choose(control(root, VOICE), "fr-other");
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, voices: { fr: "fr-other" } } });
    expect(control<HTMLSelectElement>(root, VOICE).value).toBe("fr-other");
  });

  it("tests the voice of the settings' language with voice.test", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    testButton(root).click();
    await settle();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "fr" });
    expect(find(root, "[role=status].live").textContent).toContain("Jarvis dit une phrase avec cette voix.");
  });

  it("says why the core refused the test", async () => {
    const { send } = core({ status: "rejected", error: { code: "invalid_argument", reason: "Je n'ai pas fini de répondre." } });
    const { root } = await mounted(send);
    testButton(root).click();
    await settle();
    expect(find(root, "[role=status].live").textContent).toContain("Test impossible : Je n'ai pas fini de répondre.");
  });

  it("says nothing of the voices while they load, and shows the chosen one as is when the list fails", async () => {
    let answer: (value: CommandOutcome) => void = () => {};
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: { ...SETTINGS, voices: { fr: "fr-other" } } };
      if (command.type === "voice.list") return await new Promise<CommandOutcome>((resolve) => (answer = resolve));
      return DEVICES;
    };
    const { root } = await mounted(send);
    expect(root.textContent).not.toContain("Aucune voix");
    expect([...control<HTMLSelectElement>(root, VOICE).options].map((o) => o.text)).toEqual(["fr-other"]);
    answer({ status: "rejected", error: { code: "voice_unavailable", reason: "Les voix installées ne peuvent pas être lues." } });
    await settle();
    expect(root.textContent).toContain("Les voix n'ont pas pu être lues.");
    expect([...control<HTMLSelectElement>(root, VOICE).options].map((o) => o.text)).toEqual(["fr-other"]);
  });

  it("keeps the voice list and its test off when the core lists no voice for the language", async () => {
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      if (command.type === "voice.list") return { status: "voices", voices: [] };
      return DEVICES;
    };
    const { root } = await mounted(send);
    expect(control<HTMLSelectElement>(root, VOICE).disabled).toBe(true);
    expect(testButton(root).disabled).toBe(true);
    expect(root.textContent).toContain("Aucune voix pour cette langue");
  });

  it("says no microphone was found when the core lists none", async () => {
    const send: Send = async (command) =>
      command.type === "settings.get" ? { status: "settings", settings: SETTINGS } : { status: "audio_devices", devices: [] };
    const { root } = await mounted(send);
    expect(root.textContent).toContain("Aucun micro trouvé");
    expect(root.textContent).not.toContain("n'ont pas pu être lus");
    expect(control<HTMLSelectElement>(root, MICROPHONE).disabled).toBe(false);
  });

  it("says the microphones cannot be read, never absent nor none found, and reads them again on demand", async () => {
    let fail = true;
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: { ...SETTINGS, inputDevice: "mic-b" } };
      if (command.type === "audio.devices") {
        if (fail) throw new Error("the voice has not started");
        return DEVICES;
      }
      return VOICES;
    };
    const { root } = await mounted(send);
    const select = control<HTMLSelectElement>(root, MICROPHONE);
    expect(root.textContent).toContain("Les micros n'ont pas pu être lus.");
    expect(root.textContent).not.toContain("Aucun micro trouvé");
    expect([...select.options].map((o) => o.text)).not.toContain("mic-b (absent)");
    expect(select.disabled).toBe(true);

    fail = false;
    [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Réessayer")?.click();
    await settle();
    expect(control<HTMLSelectElement>(root, MICROPHONE).disabled).toBe(false);
    expect([...control<HTMLSelectElement>(root, MICROPHONE).options].map((o) => o.text)).toContain("Casque USB");
  });

  it("says when the settings cannot be read, and reads them again on demand", async () => {
    let answer: CommandOutcome = { status: "rejected", error: { code: "unavailable", command: "settings.get" } };
    const send: Send = async (command) => (command.type === "audio.devices" ? DEVICES : answer);
    const { root } = await mounted(send);
    expect(find(root, "[role=alert]").textContent).toBe("Les réglages n'ont pas pu être lus.");
    answer = { status: "settings", settings: SETTINGS };
    find(root, "button").click();
    await settle();
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(true);
  });
});
