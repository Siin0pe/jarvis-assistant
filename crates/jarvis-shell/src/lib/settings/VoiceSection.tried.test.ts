// @vitest-environment happy-dom
// What the voice section says of « Tester la voix »: that the test started,
// for the voice and language still chosen, or why it did not.
import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { HudStore } from "../stores/hud.svelte";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find, render } from "../ui/test/mount";
import VoiceSection from "./VoiceSection.svelte";

const SETTINGS = settings({ revision: 4 });

const VOICES: CommandOutcome = {
  status: "voices",
  voices: [
    { id: "estelle", lang: "fr", name: "Estelle", installed: true },
    { id: "claire", lang: "fr", name: "Claire", installed: true },
    // One id in both languages: only the language tells the two apart.
    { id: "estelle", lang: "en", name: "Estelle", installed: true },
  ],
};

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

/** The section on a core whose `voice.test` answers when the test says so. */
async function mounted() {
  const answers: ((outcome: CommandOutcome) => void)[] = [];
  const failures: ((error: Error) => void)[] = [];
  const send: Send = async (command) => {
    if (command.type === "settings.get") return { status: "settings", settings: SETTINGS };
    if (command.type === "voice.list") return VOICES;
    if (command.type === "audio.devices") return { status: "audio_devices", devices: [] };
    if (command.type === "voice.test") {
      return await new Promise<CommandOutcome>((resolve, reject) => {
        answers.push(resolve);
        failures.push(reject);
      });
    }
    return { status: "accepted" };
  };
  const store = new HudStore({ now: () => 0 });
  const root = render(VoiceSection, { hud: store.state, send });
  await settle();

  const button = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === texts.voice.test);
  if (!button) throw new Error("no test button");
  return {
    said: () => find(root, "[role=status].live").textContent?.trim(),
    press: async () => {
      button.click();
      await settle();
    },
    answer: async () => {
      answers.at(-1)?.({ status: "accepted" });
      await settle();
    },
    fail: async (press = -1) => {
      failures.at(press)?.(new Error("the core does not answer"));
      await settle();
    },
    chooseVoice: async (id: string) => {
      const select = [...root.querySelectorAll("select")].find((s) => [...s.options].some((o) => o.value === id));
      if (!select) throw new Error(`no voice ${id}`);
      select.value = id;
      select.dispatchEvent(new window.Event("change", { bubbles: true }));
      await settle();
    },
    speakEnglish: async () => {
      store.receive({
        seq: 1,
        tsMs: 1,
        turnId: null,
        event: { type: "settings.changed", settings: { ...SETTINGS, revision: 9, language: "en" } },
      });
      await settle();
    },
    speakFrenchAgain: async () => {
      store.receive({
        seq: 2,
        tsMs: 2,
        turnId: null,
        event: { type: "settings.changed", settings: { ...SETTINGS, revision: 10 } },
      });
      await settle();
    },
  };
}

describe("the voice section's test line", () => {
  it("clears the line of a voice once another is chosen", async () => {
    const section = await mounted();
    await section.press();
    await section.answer();
    expect(section.said()).toBe(texts.voice.testStarted);

    await section.chooseVoice("claire");
    expect(section.said()).toBe("");
  });

  it("does not bring the line back with the voice it was said for", async () => {
    const section = await mounted();
    await section.press();
    await section.answer();

    await section.chooseVoice("claire");
    await section.chooseVoice("estelle");
    expect(section.said()).toBe("");
  });

  it("clears a failure once another voice is chosen", async () => {
    const section = await mounted();
    await section.press();
    await section.fail();

    await section.chooseVoice("claire");
    expect(section.said()).toBe("");
  });

  it("clears the line once the language changes elsewhere", async () => {
    const section = await mounted();
    await section.press();
    await section.answer();

    await section.speakEnglish();
    expect(section.said()).toBe("");
  });

  it("does not bring the line back with the language it was said for", async () => {
    const section = await mounted();
    await section.press();
    await section.answer();

    await section.speakEnglish();
    await section.speakFrenchAgain();
    expect(section.said()).toBe("");
  });

  it("says nothing of a test answered after another voice was chosen", async () => {
    const section = await mounted();
    await section.press();
    await section.chooseVoice("claire");

    await section.answer();
    expect(section.said()).toBe("");
  });

  it("says nothing of a test answered after the language changed", async () => {
    const section = await mounted();
    await section.press();
    await section.speakEnglish();

    await section.answer();
    expect(section.said()).toBe("");
  });

  it("empties the line at a second test, then writes it again", async () => {
    const section = await mounted();
    await section.press();
    await section.answer();

    await section.press();
    expect(section.said()).toBe("");
    await section.answer();
    expect(section.said()).toBe(texts.voice.testStarted);
  });

  it("keeps the line of the last test when an older one fails after it", async () => {
    const section = await mounted();
    await section.press();
    await section.press();
    await section.answer();

    await section.fail(0);
    expect(section.said()).toBe(texts.voice.testStarted);
  });

  it("says only that the core did not answer the test", async () => {
    const section = await mounted();
    await section.press();

    await section.fail();
    expect(section.said()).toBe(texts.voice.testUnreachable);
  });
});
