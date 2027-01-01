// @vitest-environment happy-dom
// What the « Langue et voix » step says of « Écouter un essai »: that the test
// started, for the voice and language still chosen.
import { flushSync, mount, unmount } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { VoiceInfo } from "../protocol/VoiceInfo";
import { settings } from "../stores/test/settings";
import { texts } from "../texts";
import { find } from "../ui/test/mount";
import VoiceStepFixture from "./test/VoiceStepFixture.svelte";

const SETTINGS = settings({ revision: 4 });

const VOICES: VoiceInfo[] = [
  { id: "estelle", lang: "fr", name: "Estelle", installed: true },
  { id: "claire", lang: "fr", name: "Claire", installed: true },
  // One id in both languages: only the language tells the two apart.
  { id: "estelle", lang: "en", name: "Estelle", installed: true },
];

async function settled(): Promise<void> {
  await new Promise((done) => setTimeout(done, 0));
  flushSync();
}

let unmountStep = () => {};
afterEach(() => unmountStep());

/** The step on a core whose `voice.test` answers when the test says so. */
async function mounted() {
  const answers: ((outcome: CommandOutcome) => void)[] = [];
  const failures: ((error: Error) => void)[] = [];
  let current = SETTINGS;
  let refusing = false;
  const send: Send = async (command) => {
    if (command.type === "voice.list") return { status: "voices", voices: VOICES };
    if (command.type === "settings.get") return { status: "settings", settings: current };
    if (command.type === "settings.update" && refusing) {
      return { status: "rejected", error: { code: "model_unavailable" } };
    }
    if (command.type === "settings.update") current = { ...command.settings, revision: current.revision + 1 };
    if (command.type === "voice.test") {
      return await new Promise<CommandOutcome>((resolve, reject) => {
        answers.push(resolve);
        failures.push(reject);
      });
    }
    return { status: "accepted" };
  };
  const target = document.createElement("div");
  document.body.append(target);
  const fixture = mount(VoiceStepFixture, { target, props: { settings: SETTINGS, send } });
  unmountStep = () => {
    void unmount(fixture);
    target.remove();
  };
  flushSync();
  await settled();

  const shown = fixture as unknown as { showSettings: (next: CoreSettings) => void };
  return {
    said: () => find(target, ".live").textContent?.trim(),
    press: async () => {
      find(target, ".listen button").click();
      await settled();
    },
    answer: async () => {
      answers.at(-1)?.({ status: "accepted" });
      await settled();
    },
    fail: async (press = -1) => {
      failures.at(press)?.(new Error("the core does not answer"));
      await settled();
    },
    chooseVoice: async (name: string) => {
      const option = [...target.querySelectorAll<HTMLOptionElement>(".step option")].find(
        (one) => one.textContent?.trim() === name,
      );
      if (!option) throw new Error(`no voice ${name}`);
      const list = find<HTMLSelectElement>(target, ".step select");
      list.value = option.value;
      list.dispatchEvent(new Event("change", { bubbles: true }));
      await settled();
    },
    refuseChanges: () => {
      refusing = true;
    },
    speakEnglish: async () => {
      shown.showSettings({ ...SETTINGS, revision: 9, language: "en" });
      await settled();
    },
    speakFrenchAgain: async () => {
      shown.showSettings({ ...SETTINGS, revision: 10 });
      await settled();
    },
  };
}

describe("the language and voice step's test line", () => {
  it("clears the line once another voice is chosen", async () => {
    const step = await mounted();
    await step.press();
    await step.answer();
    expect(step.said()).toBe(texts.voice.testStarted);

    await step.chooseVoice("Claire");
    expect(step.said()).toBe("");
  });

  it("keeps the line when the choice of another voice is refused", async () => {
    const step = await mounted();
    await step.press();
    await step.answer();

    step.refuseChanges();
    await step.chooseVoice("Claire");
    expect(step.said()).toBe(texts.voice.testStarted);
  });

  it("clears the line once the language changes elsewhere", async () => {
    const step = await mounted();
    await step.press();
    await step.answer();

    await step.speakEnglish();
    expect(step.said()).toBe("");
  });

  it("does not bring the line back with the language it was said for", async () => {
    const step = await mounted();
    await step.press();
    await step.answer();

    await step.speakEnglish();
    await step.speakFrenchAgain();
    expect(step.said()).toBe("");
  });

  it("says nothing of a test answered after another voice was chosen", async () => {
    const step = await mounted();
    await step.press();
    await step.chooseVoice("Claire");

    await step.answer();
    expect(step.said()).toBe("");
  });

  it("says nothing of a test answered after the language changed", async () => {
    const step = await mounted();
    await step.press();
    await step.speakEnglish();

    await step.answer();
    expect(step.said()).toBe("");
  });

  it("empties the line at a second test, then writes it again", async () => {
    const step = await mounted();
    await step.press();
    await step.answer();

    await step.press();
    expect(step.said()).toBe("");
    await step.answer();
    expect(step.said()).toBe(texts.voice.testStarted);
  });

  it("keeps the line of the last test when an older one fails after it", async () => {
    const step = await mounted();
    await step.press();
    await step.press();
    await step.answer();

    await step.fail(0);
    expect(step.said()).toBe(texts.voice.testStarted);
  });

  it("says only that the core did not answer the test", async () => {
    const step = await mounted();
    await step.press();

    await step.fail();
    expect(step.said()).toBe(texts.voice.testUnreachable);
  });
});
