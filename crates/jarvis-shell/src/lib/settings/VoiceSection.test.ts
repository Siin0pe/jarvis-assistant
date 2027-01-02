// @vitest-environment happy-dom
// The voice section against a fake core: each setting is sent as
// the core expects it, follows `settings.changed` and `voice.output`, and
// goes back to the core's value when the core refuses it. The voices come
// from `voice.list` and are tested with `voice.test`.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { Event } from "../protocol/Event";
import { HudStore } from "../stores/hud.svelte";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import VoiceSection from "./VoiceSection.svelte";

const SETTINGS: CoreSettings = {
  revision: 4,
  language: "fr",
  idleTimeoutMs: 8000,
  autoPauseMs: 60000,
  followUpMs: 20000,
  wakeWord: true,
  pushToTalk: false,
  inputDevice: null,
  voices: {},
  voiceOutput: true,
  echoCancellation: true,
  recognitionModel: "light",
  thinking: false,
  quietHours: null,
  autoUpdateCheck: true,
  updateChannel: "live",
  reducedMotion: false,
  showTelemetry: true,
  functionBar: "left",
  display: { mode: "fullscreen", screen: null, resolution: null, windowSize: null, hiddenHomeLines: [], minimalView: false },
  screenReading: "fast",
  contextSize: "automatic",
  graphics: "automatic",
  toolSearch: true,
  memory: true,
  shortcuts: { wake: "Control+Space", pause: "Control+Shift+KeyP", stop: "Control+Shift+KeyS" },
};

const DEVICES: CommandOutcome = {
  status: "audio_devices",
  devices: [
    { id: "mic-a", name: "Micro interne", isDefault: true, processed: false },
    { id: "mic-b", name: "Casque USB", isDefault: false, processed: false },
  ],
};

const VOICES: CommandOutcome = {
  status: "voices",
  voices: [
    { id: "pocket-tts-fr-estelle", lang: "fr", name: "Estelle", installed: true },
    { id: "pocket-tts-en-azelma", lang: "en", name: "Azelma", installed: true },
    { id: "fr-louise", lang: "fr", name: "Louise", installed: false },
    { id: "fr-other", lang: "fr", name: "Autre", installed: true },
  ],
};

/** `VOICES` while the French voices are still to download. */
const downloading = VOICES.status === "voices"
  ? VOICES.voices.map((voice) => (voice.lang === "fr" ? { ...voice, installed: false } : voice))
  : [];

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
 * change sent at an older revision is refused as a conflict.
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
    // No slider: the name is read in the transcript (ADR-0245).
    expect(root.querySelector('input[type="range"]')).toBeNull();
    expect(control<HTMLSelectElement>(root, MICROPHONE).value).toBe("");
  });

  it("turns waking on the name off with settings.update, saying the shortcut still wakes Jarvis", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, wakeWord: false } });
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(false);
    expect(root.textContent).toContain("Le raccourci réveille toujours Jarvis.");
  });

  it("turns push to talk on with settings.update, saying the name wakes nobody then", async () => {
    const { send, sent } = core();
    const { root } = await mounted(send);
    toggle(control(root, "Appuyer pour parler"));
    await settle();
    expect(last(sent, "settings.update")).toEqual({ type: "settings.update", settings: { ...SETTINGS, pushToTalk: true } });
    expect(control<HTMLInputElement>(root, "Appuyer pour parler").checked).toBe(true);
    expect(root.textContent).toContain("Sans effet quand « Appuyer pour parler » est activé.");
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
    expect(find(root, "[role=status].live").textContent).toContain("Jarvis refuse ce réglage.");
  });

  it("reads the settings again after a conflict", async () => {
    const { send, sent } = core({ status: "rejected", error: { code: "conflict", current: 7 } });
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    await settle();
    expect(sent.filter((c) => c.type === "settings.get")).toHaveLength(2);
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(true);
    expect(root.textContent).toContain("Les réglages ont changé entre-temps");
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

  it("applies a second change made before the first one is answered", async () => {
    const { send, sent } = advancingCore();
    const { root } = await mounted(send);
    toggle(control(root, WAKE));
    choose(control(root, MICROPHONE), "mic-b");
    await settle();
    await settle();
    expect(last(sent, "settings.update")?.settings).toMatchObject({
      revision: SETTINGS.revision + 1,
      wakeWord: false,
      inputDevice: "mic-b",
    });
    expect(root.textContent).not.toContain("ont changé entre-temps");
  });

  it("shows the newest of a refused spoken answers' switch and a refused setting", async () => {
    const answers = advancingCore().send;
    const send: Send = async (command) => {
      if (command.type === "voice.output") return { status: "rejected", error: { code: "unavailable", command: command.type } };
      if (command.type === "settings.update") return { status: "rejected", error: { code: "invalid_argument", reason: "x" } };
      return answers(command);
    };
    const { root } = await mounted(send);
    toggle(control(root, OUTPUT));
    toggle(control(root, WAKE));
    await settle();
    await settle();
    expect(root.textContent).toContain(texts.voice.refused.invalid);
    expect(root.textContent).not.toContain(texts.voice.refused.other);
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

  it("lists the downloaded voices of the settings' language by name, never one to download", async () => {
    const { root } = await mounted(core().send);
    const select = control<HTMLSelectElement>(root, VOICE);
    expect(select.disabled).toBe(false);
    expect([...select.options].map((o) => [o.value, o.text, o.disabled])).toEqual([
      ["pocket-tts-fr-estelle", "Estelle", false],
      ["fr-other", "Autre", false],
    ]);
    // No choice in the settings: the language's first voice, as the core.
    expect(select.value).toBe("pocket-tts-fr-estelle");
  });

  it("shows the language's default voice when the settings name one the core does not list", async () => {
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: { ...SETTINGS, voices: { fr: "une-voix-hors-liste" } } };
      if (command.type === "voice.list") return VOICES;
      return DEVICES;
    };
    const { root } = await mounted(send);
    const select = control<HTMLSelectElement>(root, VOICE);
    expect([...select.options].map((o) => o.value)).toEqual(["pocket-tts-fr-estelle", "fr-other"]);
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
    expect(find(root, "[role=status].live").textContent?.trim()).toBe("Essai lancé : Jarvis dit une phrase avec cette voix.");
    expect(find(root, "[role=status].live").querySelector('[data-tone="error"]')).toBeNull();
  });

  it("plays the sample of a voice still to download, and asks the core nothing", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      if (command.type === "audio.devices") return DEVICES;
      if (command.type === "voice.list") return { status: "voices", voices: downloading };
      return { status: "accepted" };
    };
    const played: string[] = [];
    const playSample = async (id: string) => {
      played.push(id);
      return played.length === 1;
    };
    const store = new HudStore({ now: () => 0 });
    const root = render(VoiceSection, { hud: store.state, send, playSample });
    await settle();

    testButton(root).click();
    await settle();
    expect(played).toEqual(["pocket-tts-fr-estelle"]);
    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
    expect(find(root, "[role=status].live").textContent?.trim()).toBe("Essai lancé : Jarvis dit une phrase avec cette voix.");

    // A HUD without the voice's sample says the voice is not downloaded.
    testButton(root).click();
    await settle();
    expect(find(root, "[role=status].live").textContent?.trim()).toBe("Cette voix n'est pas encore téléchargée.");
    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
  });

  it("says why the core refused the test", async () => {
    const { send } = core({ status: "rejected", error: { code: "invalid_argument", reason: "Je n'ai pas fini de répondre." } });
    const { root } = await mounted(send);
    testButton(root).click();
    await settle();
    expect(find(root, "[role=status].live").textContent?.trim()).toBe("Jarvis répond encore : réessaie après sa réponse.");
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
    expect(root.textContent).toContain("Jarvis n'a pas pu lire les voix.");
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

  it("says a processed microphone is heard badly and takes the direct one in one click", async () => {
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      if (command.type === "audio.devices") {
        return {
          status: "audio_devices",
          devices: [
            { id: "mic-nb", name: "Microphone (NVIDIA Broadcast)", isDefault: true, processed: true },
            { id: "mic-a", name: "Micro interne", isDefault: false, processed: false },
          ],
        };
      }
      return { status: "accepted" };
    };
    const { root } = await mounted(send);
    expect(root.textContent).toContain("Ce micro filtre ta voix et Jarvis l'entend mal.");
    const direct = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Utiliser Micro interne");
    if (!direct) throw new Error("no direct microphone offered");
    direct.click();
    await settle();
    expect(last(sent, "settings.update")).toEqual({
      type: "settings.update",
      settings: { ...SETTINGS, inputDevice: "mic-a" },
    });
    expect(root.textContent).not.toContain("Jarvis l'entend mal");
  });

  it("places the processed microphone warning under the Micro row, outside it", async () => {
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      if (command.type === "audio.devices") {
        return {
          status: "audio_devices",
          devices: [
            { id: "mic-nb", name: "Microphone (NVIDIA Broadcast)", isDefault: true, processed: true },
            { id: "mic-a", name: "Micro interne", isDefault: false, processed: false },
          ],
        };
      }
      return { status: "accepted" };
    };
    const { root } = await mounted(send);
    const row = control(root, MICROPHONE).closest(".row");
    const line = [...root.querySelectorAll("p")].find((p) => p.textContent === "Ce micro filtre ta voix et Jarvis l'entend mal.");
    const direct = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Utiliser Micro interne");
    if (!row || !line || !direct) throw new Error("processed microphone warning missing");
    expect(row.contains(line)).toBe(false);
    expect(row.contains(direct)).toBe(false);
    expect(row.nextElementSibling?.contains(line)).toBe(true);
    expect(row.nextElementSibling?.contains(direct)).toBe(true);
  });

  it("says nothing of a direct microphone", async () => {
    const { root } = await mounted(core().send);
    expect(root.textContent).not.toContain("Jarvis l'entend mal");
  });

  it("says no microphone was found when the core lists none", async () => {
    const send: Send = async (command) =>
      command.type === "settings.get" ? { status: "settings", settings: SETTINGS } : { status: "audio_devices", devices: [] };
    const { root } = await mounted(send);
    expect(root.textContent).toContain("Aucun micro trouvé");
    expect(root.textContent).not.toContain("Jarvis n'a pas pu lire les micros");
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
    expect(root.textContent).toContain("Jarvis n'a pas pu lire les micros.");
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
    expect(find(root, "[role=alert]").textContent).toBe("Jarvis n'a pas pu lire les réglages.");
    answer = { status: "settings", settings: SETTINGS };
    find(root, "button").click();
    await settle();
    expect(control<HTMLInputElement>(root, WAKE).checked).toBe(true);
  });
});
