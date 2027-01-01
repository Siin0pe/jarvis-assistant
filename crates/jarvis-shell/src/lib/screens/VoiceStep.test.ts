// @vitest-environment happy-dom
// The « Langue et voix » step: the language and the voice of that
// language are written as one setting each through `settings.update`, the
// voices come from `voice.list` and never from a list in the code, only a
// voice the user can choose is shown, and the voice in use while it
// downloads, whose test plays the sample the HUD ships, and the test listen
// of an installed voice goes to the core with the chosen language
// (`voice.test`).
import { flushSync, mount, unmount } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import VoiceStep from "./steps/VoiceStep.svelte";
import VoiceStepFixture from "./test/VoiceStepFixture.svelte";

const SETTINGS = settings({ revision: 4 });

const VOICES: VoiceInfo[] = [
  { id: "estelle", lang: "fr", name: "Estelle", installed: true },
  { id: "azelma", lang: "en", name: "Azelma", installed: true },
  { id: "louise", lang: "fr", name: "Louise", installed: false },
  { id: "claire", lang: "fr", name: "Claire", installed: true },
];

interface Fake {
  send: Send;
  sent: Command[];
  /** The settings the fake core holds now. */
  current: () => CoreSettings;
}

/**
 * A core that reads `SETTINGS`, answers `voice.list` with `voices`, applies an
 * accepted `settings.update` and raises the revision as the core does. A
 * `refusal` is answered instead of an update's acceptance.
 */
function core(voices: VoiceInfo[] = VOICES, refusal?: CommandOutcome): Fake {
  const sent: Command[] = [];
  let current = SETTINGS;
  const send: Send = async (command) => {
    sent.push(command);
    switch (command.type) {
      case "voice.list":
        return { status: "voices", voices };
      case "settings.get":
        return { status: "settings", settings: current };
      case "settings.update":
        if (refusal !== undefined) return refusal;
        current = { ...command.settings, revision: current.revision + 1 };
        return { status: "accepted" };
      case "voice.test":
        return { status: "accepted" };
      default:
        return { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  };
  return { send, sent, current: () => current };
}

/** One voice of `models.state`, as the installer reports it. */
function install(phase: InstallPhase, state: ModelItemStatus): ModelInstall {
  const item: ModelItem = {
    modelId: "estelle",
    part: "voice",
    lang: "fr",
    status: state,
    doneBytes: state.state === "ready" ? 10 : 0,
    totalBytes: 10,
  };
  return {
    phase,
    items: [item],
    doneBytes: item.doneBytes,
    totalBytes: item.totalBytes,
    remainingMs: null,
    error: null,
  };
}

/** A core whose `settings.update` waits for `release`, to hold a choice in flight. */
function holdingCore(): { send: Send; release: () => void } {
  let release = () => {};
  const send: Send = async (command) => {
    if (command.type === "voice.list") return { status: "voices", voices: VOICES };
    if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
    return await new Promise<CommandOutcome>((resolve) => {
      release = () => resolve({ status: "accepted" });
    });
  };
  return { send, release: () => release() };
}

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

function pressed(root: HTMLElement, selector: string): string[] {
  return [...root.querySelectorAll<HTMLButtonElement>(`${selector}[aria-pressed="true"]`)].map(
    (one) => one.textContent?.trim() ?? "",
  );
}

function list(root: HTMLElement): HTMLSelectElement {
  return find<HTMLSelectElement>(root, ".step select");
}

/** The voices the list offers, as it names them. */
function offered(root: HTMLElement): (string | undefined)[] {
  return [...root.querySelectorAll(".step option")].map((one) => one.textContent?.trim());
}

/** The voice the list holds. */
function held(root: HTMLElement): string | undefined {
  return list(root).selectedOptions[0]?.textContent?.trim();
}

/** Picks a voice in the list, as the user does. */
function pick(root: HTMLElement, id: string): void {
  list(root).value = id;
  list(root).dispatchEvent(new Event("change", { bubbles: true }));
}

function named<T extends Element>(root: HTMLElement, selector: string, name: string): T {
  const found = [...root.querySelectorAll<T>(selector)].find(
    (one) => one.querySelector(".name")?.textContent?.trim() === name || one.textContent?.trim() === name,
  );
  if (!found) throw new Error(`nothing says ${name}`);
  return found;
}

describe("the language and voice step", () => {
  it("shows the current language and the voices of models.lock, never a list in the code", async () => {
    const { send } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    expect(pressed(root, ".language")).toEqual(["Français"]);
    expect(offered(root)).toEqual(["Estelle", "Claire"]);
    expect(held(root)).toBe("Estelle");
  });

  it("writes the language alone when another is chosen", async () => {
    const { send, sent, current } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    named<HTMLButtonElement>(root, ".language", "Anglais").click();
    await settled();

    const update = sent.find((command) => command.type === "settings.update");
    expect(update).toEqual({
      type: "settings.update",
      settings: { ...SETTINGS, language: "en" },
    });
    expect(current().language).toBe("en");
    expect(pressed(root, ".language")).toEqual(["Anglais"]);
    // The list follows the language: only its voice, the default one.
    expect(offered(root)).toEqual(["Azelma"]);
  });

  it("writes the voice of the language alone, at the revision the core holds", async () => {
    const { send, sent, current } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    pick(root, "claire");
    await settled();
    pick(root, "estelle");
    await settled();

    const updates = sent.filter((command) => command.type === "settings.update");
    expect(updates).toEqual([
      { type: "settings.update", settings: { ...SETTINGS, voices: { fr: "claire" } } },
      {
        type: "settings.update",
        settings: { ...SETTINGS, revision: 5, voices: { fr: "estelle" } },
      },
    ]);
    expect(current().voices).toEqual({ fr: "estelle" });
    expect(held(root)).toBe("Estelle");
  });

  it("shows no voice the user cannot choose, only the one in use while it downloads", async () => {
    const { send } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    const options = [...root.querySelectorAll<HTMLOptionElement>(".step option")];
    expect(options.map((one) => one.disabled)).toEqual([false, false]);
    expect(root.textContent).not.toContain("Louise");

    const downloading = VOICES.map((voice) => (voice.id === "estelle" ? { ...voice, installed: false } : voice));
    const second = render(VoiceStep, { settings: SETTINGS, send: core(downloading).send });
    await settled();
    const shown = [...second.querySelectorAll<HTMLOptionElement>(".step option")];
    expect(shown.map((one) => [one.textContent?.trim(), one.disabled])).toEqual([
      [`Estelle · ${texts.journey.voiceStep.downloading}`, true],
      ["Claire", false],
    ]);
  });

  it("says a sentence in the chosen language with voice.test", async () => {
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    find(root, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "fr" });
    expect(find(root, ".live").textContent?.trim()).toBe(texts.voice.testStarted);
    expect(find(root, ".live").querySelector('[data-tone="error"]')).toBeNull();

    named<HTMLButtonElement>(root, ".language", "Anglais").click();
    await settled();
    find(root, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "en" });
  });

  it("plays the sample of a voice still to download, offline, and asks the core nothing", async () => {
    const downloading = VOICES.map((voice) =>
      voice.lang === "fr" ? { ...voice, installed: false } : voice,
    );
    const { send, sent } = core(downloading);
    const played: string[] = [];
    const playSample = async (id: string) => {
      played.push(id);
      return true;
    };
    const root = render(VoiceStep, { settings: SETTINGS, send, playSample });
    await settled();

    expect(root.textContent).toContain(texts.journey.voiceStep.notDownloaded("Estelle"));
    find(root, ".listen button").click();
    await settled();

    expect(played).toEqual(["estelle"]);
    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
    expect(find(root, ".live").textContent?.trim()).toBe(texts.voice.testStarted);
  });

  it("says a voice still to download is not downloaded when the HUD has no sample of it", async () => {
    const downloading = VOICES.map((voice) =>
      voice.lang === "fr" ? { ...voice, installed: false } : voice,
    );
    const { send, sent } = core(downloading);
    const root = render(VoiceStep, { settings: SETTINGS, send, playSample: async () => false });
    await settled();

    find(root, ".listen button").click();
    await settled();

    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
    expect(find(root, ".live").textContent?.trim()).toBe(
      texts.journey.voiceStep.notDownloaded("Estelle"),
    );
  });

  it("shows the language's default voice when the settings name one the core does not list", async () => {
    const unlisted = settings({ revision: 4, voices: { fr: "une-voix-hors-liste" } });
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: unlisted, send });
    await settled();

    expect(offered(root)).toEqual(["Estelle", "Claire"]);
    expect(held(root)).toBe("Estelle");

    find(root, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "fr" });
  });

  it("says when the language has no voice at all, once, and offers no test", async () => {
    const english = VOICES.filter((voice) => voice.lang === "en");
    const { send } = core(english);
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    expect(root.querySelector(".step select")).toBeNull();
    const said = [...root.querySelectorAll("p")].filter(
      (one) => one.textContent?.trim() === texts.journey.voiceStep.noVoice,
    );
    expect(said).toHaveLength(1);
    expect(find(root, ".listen button").getAttribute("aria-disabled")).toBe("true");
  });

  it("says when the voices cannot be read, and reads them again on « Réessayer »", async () => {
    const sent: Command[] = [];
    let fail = true;
    const send: Send = async (command) => {
      sent.push(command);
      switch (command.type) {
        case "voice.list":
          if (fail) return { status: "rejected", error: { code: "voice_unavailable", reason: "no manifest" } };
          return { status: "voices", voices: VOICES };
        case "settings.get":
          return { status: "settings", settings: SETTINGS };
        default:
          return { status: "accepted" };
      }
    };
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    expect(root.textContent).toContain(texts.journey.voiceStep.failed);
    fail = false;
    find(root, "button.compact").click();
    await settled();

    expect(root.textContent).toContain("Estelle");
    expect(sent.filter((command) => command.type === "voice.list")).toHaveLength(2);
  });

  it("shows a refused change and keeps the core's choice", async () => {
    const { send } = core(VOICES, {
      status: "rejected",
      error: { code: "invalid_argument", reason: "voice is not downloaded" },
    });
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    named<HTMLButtonElement>(root, ".language", "Anglais").click();
    await settled();

    expect(find(root, '[role="alert"]').textContent).toBe(texts.voice.refused.invalid);
    expect(pressed(root, ".language")).toEqual(["Français"]);
  });

  it("reads the settings that arrive after the mount, then the voices", async () => {
    const { send, sent } = core();
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(VoiceStepFixture, { target, props: { settings: null, send } });
    flushSync();

    expect(target.textContent).toContain(texts.voice.loading);
    expect(sent).toEqual([]);

    const shown = fixture as unknown as { showSettings: (next: CoreSettings) => void };
    shown.showSettings(SETTINGS);
    flushSync();
    await settled();

    expect(sent).toEqual([{ type: "voice.list" }]);
    expect(target.textContent).toContain("Estelle");
    void unmount(fixture);
  });

  it("reads the voices again when one finishes downloading", async () => {
    let installed = false;
    const sent: Command[] = [];
    const send: Send = async (command) => {
      sent.push(command);
      switch (command.type) {
        case "voice.list":
          return {
            status: "voices",
            voices: [{ id: "estelle", lang: "fr", name: "Estelle", installed }],
          };
        case "settings.get":
          return { status: "settings", settings: SETTINGS };
        case "voice.test":
          return { status: "accepted" };
        default:
          return { status: "accepted" };
      }
    };
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(VoiceStepFixture, {
      target,
      props: { settings: SETTINGS, install: install("running", { state: "downloading" }), send },
    });
    flushSync();
    await settled();

    expect(target.textContent).toContain(texts.journey.voiceStep.downloading);
    expect(find<HTMLOptionElement>(target, ".step option").disabled).toBe(true);
    expect(sent.filter((command) => command.type === "voice.list")).toHaveLength(1);

    installed = true;
    const shown = fixture as unknown as { showInstall: (next: ModelInstall) => void };
    shown.showInstall(install("ready", { state: "ready" }));
    flushSync();
    await settled();

    expect(sent.filter((command) => command.type === "voice.list")).toHaveLength(2);
    expect(find<HTMLOptionElement>(target, ".step option").disabled).toBe(false);
    expect(target.textContent).not.toContain(texts.journey.voiceStep.downloading);

    find(target, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "fr" });
    void unmount(fixture);
  });

  it("keeps the voices on screen while they are read again, and when that read fails", async () => {
    let reads = 0;
    const hold: { release: () => void } = { release: () => {} };
    const send: Send = async (command) => {
      if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
      if (command.type !== "voice.list") return { status: "accepted" };
      reads += 1;
      if (reads === 1) return { status: "voices", voices: VOICES };
      if (reads === 2) {
        await new Promise<void>((done) => {
          hold.release = done;
        });
        return { status: "voices", voices: VOICES };
      }
      throw new Error("the core does not answer");
    };
    const target = document.createElement("div");
    document.body.append(target);
    const fixture = mount(VoiceStepFixture, {
      target,
      props: { settings: SETTINGS, install: install("running", { state: "downloading" }), send },
    });
    flushSync();
    await settled();
    const row = list(target);
    row.focus();

    const shown = fixture as unknown as { showInstall: (next: ModelInstall) => void };
    shown.showInstall(install("running", { state: "ready" }));
    flushSync();
    await settled();
    // The second read is still open: the very same row stays, no « Lecture ».
    expect(reads).toBe(2);
    expect(list(target)).toBe(row);
    expect(target.textContent).not.toContain(texts.journey.voiceStep.loading);

    hold.release();
    await settled();
    shown.showInstall(install("ready", { state: "downloading" }));
    flushSync();
    await settled();
    // A third read that fails keeps the list already read.
    expect(reads).toBe(3);
    expect(list(target)).toBe(row);
    expect(target.textContent).not.toContain(texts.journey.voiceStep.failed);
    void unmount(fixture);
  });

  it("keeps the focus on a choice while it is sent, marking it aria-disabled", async () => {
    for (const choose of [
      (root: HTMLElement) => {
        const button = named<HTMLButtonElement>(root, ".language", "Anglais");
        button.focus();
        button.click();
        return button;
      },
      (root: HTMLElement) => {
        list(root).focus();
        pick(root, "claire");
        return list(root);
      },
    ]) {
      const { send, release } = holdingCore();
      const root = render(VoiceStep, { settings: SETTINGS, send });
      await settled();

      const control = choose(root);
      flushSync();

      expect(document.activeElement).toBe(control);
      expect(control.getAttribute("aria-disabled")).toBe("true");
      expect(control.disabled).toBe(false);

      release();
      await settled();
      expect(control.getAttribute("aria-disabled")).not.toBe("true");
    }
  });

  it("puts the list back on the core's voice when the change is refused", async () => {
    const { send } = core(VOICES, {
      status: "rejected",
      error: { code: "invalid_argument", reason: "voice is not downloaded" },
    });
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    pick(root, "claire");
    await settled();

    expect(held(root)).toBe("Estelle");
  });

  it("puts the list back on the core's voice when one is picked during a change", async () => {
    const { send, release } = holdingCore();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    named<HTMLButtonElement>(root, ".language", "Anglais").click();
    flushSync();
    pick(root, "claire");
    await settled();

    expect(held(root)).toBe("Estelle");
    release();
    await settled();
  });

  it("says why the core refused the test listen", async () => {
    const send: Send = async (command) => {
      if (command.type === "voice.list") return { status: "voices", voices: VOICES };
      if (command.type === "voice.test") {
        return { status: "rejected", error: { code: "voice_unavailable", reason: "no voice" } };
      }
      return { status: "accepted" };
    };
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    find(root, ".listen button").click();
    await settled();

    expect(find(root, ".live").textContent).toBe(texts.voice.testRefused);
  });

  it("waits without asking a core that published no settings", () => {
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: null, send });

    expect(root.textContent).toContain(texts.voice.loading);
    expect(sent).toEqual([]);
  });
});
