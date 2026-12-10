// @vitest-environment happy-dom
// The « Langue et voix » step (JAR-266): the language and the voice of that
// language are written as one setting each through `settings.update`, the
// voices come from `voice.list` and never from a list in the code, a voice
// still to download cannot be chosen, and the test listen goes to the core
// with the chosen language (`voice.test`).
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import VoiceStep from "./steps/VoiceStep.svelte";

const SETTINGS = settings({ revision: 4 });

const VOICES: VoiceInfo[] = [
  { id: "estelle", lang: "fr", name: "Estelle", installed: true },
  { id: "azelma", lang: "en", name: "Azelma", installed: true },
  { id: "coqui", lang: "fr", name: "Coqui CSS10", installed: false },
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

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

function pressed(root: HTMLElement, selector: string): string[] {
  return [...root.querySelectorAll<HTMLButtonElement>(`${selector}[aria-pressed="true"]`)].map(
    (one) => one.textContent?.trim() ?? "",
  );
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
    const rows = [...root.querySelectorAll(".voice")].map((one) => one.textContent?.trim());
    expect(rows).toEqual(["Estelle", "Coqui CSS10 À télécharger", "Claire"]);
    expect(pressed(root, ".voice")).toEqual(["Estelle"]);
    expect(named<HTMLButtonElement>(root, ".voice", "Coqui CSS10").disabled).toBe(true);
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
    expect([...root.querySelectorAll(".voice")].map((one) => one.textContent?.trim())).toEqual([
      "Azelma",
    ]);
  });

  it("writes the voice of the language alone, at the revision the core holds", async () => {
    const { send, sent, current } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    named<HTMLButtonElement>(root, ".voice", "Claire").click();
    await settled();
    named<HTMLButtonElement>(root, ".voice", "Estelle").click();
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
    expect(pressed(root, ".voice")).toEqual(["Estelle"]);
  });

  it("never sends a choice for a voice still to download", async () => {
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    named<HTMLButtonElement>(root, ".voice", "Coqui CSS10").click();
    await settled();

    expect(sent.filter((command) => command.type === "settings.update")).toEqual([]);
  });

  it("says a sentence in the chosen language with voice.test", async () => {
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    find(root, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "fr" });
    expect(find(root, '[role="status"]').textContent).toContain(
      texts.journey.voiceStep.testing,
    );

    named<HTMLButtonElement>(root, ".language", "Anglais").click();
    await settled();
    find(root, ".listen button").click();
    await settled();
    expect(sent.at(-1)).toEqual({ type: "voice.test", lang: "en" });
  });

  it("says a voice still to download and sends nothing when the test is asked", async () => {
    const downloading = VOICES.map((voice) =>
      voice.lang === "fr" ? { ...voice, installed: false } : voice,
    );
    const { send, sent } = core(downloading);
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    expect(root.textContent).toContain(texts.journey.voiceStep.notDownloaded("Estelle"));
    find(root, ".listen button").click();
    await settled();

    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
    expect(find(root, '[role="status"]').textContent).toContain(
      texts.journey.voiceStep.notDownloaded("Estelle"),
    );
  });

  it("keeps a voice the core no longer lists, says so, and sends no test for it", async () => {
    const gone = settings({ revision: 4, voices: { fr: "voix-disparue" } });
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: gone, send });
    await settled();

    const row = named<HTMLButtonElement>(root, ".voice", "voix-disparue");
    expect(row.textContent).toContain(texts.journey.voiceStep.absent);
    expect(root.textContent).toContain(texts.journey.voiceStep.absentVoice("voix-disparue"));

    find(root, ".listen button").click();
    await settled();

    expect(sent.filter((command) => command.type === "voice.test")).toEqual([]);
    expect(find(root, '[role="status"]').textContent).toContain(
      texts.journey.voiceStep.absentVoice("voix-disparue"),
    );
  });

  it("says when the language has no voice at all, and offers no test", async () => {
    const english = VOICES.filter((voice) => voice.lang === "en");
    const { send } = core(english);
    const root = render(VoiceStep, { settings: SETTINGS, send });
    await settled();

    expect(root.querySelectorAll(".voice")).toHaveLength(0);
    expect(root.textContent).toContain(texts.journey.voiceStep.noVoice);
    expect(find<HTMLButtonElement>(root, ".listen button").disabled).toBe(true);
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

    expect(find(root, '[role="alert"]').textContent).toBe(
      texts.voice.refused.invalid("voice is not downloaded"),
    );
    expect(pressed(root, ".language")).toEqual(["Français"]);
  });

  it("waits without asking a core that published no settings", () => {
    const { send, sent } = core();
    const root = render(VoiceStep, { settings: null, send });

    expect(root.textContent).toContain(texts.voice.loading);
    expect(sent).toEqual([]);
  });
});
