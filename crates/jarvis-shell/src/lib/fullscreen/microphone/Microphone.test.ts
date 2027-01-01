// @vitest-environment happy-dom
// The microphone's button: the mode each click asks, the sound played only
// once the core took it, a refusal said without a sound, quick clicks, and
// what it shows with no microphone.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import type { VoiceHealth } from "../../protocol/VoiceHealth";
import type { VoiceMode } from "../../protocol/VoiceMode";
import { find, render } from "../../ui/test/mount";
import Microphone from "./Microphone.svelte";
import { tonePlayer, type Tone } from "./tones";

const ACCEPTED: CommandOutcome = { status: "accepted" };
const REFUSED: CommandOutcome = { status: "rejected", error: { code: "voice_unavailable", reason: "x" } };
const READY: VoiceHealth = { state: "ready" };

function shown(
  mode: VoiceMode,
  answer: () => Promise<CommandOutcome> = async () => ACCEPTED,
  options: { voice?: VoiceHealth | null } = {},
) {
  const sent: Command[] = [];
  const tones: Tone[] = [];
  const send: Send = (command) => {
    sent.push(command);
    return answer();
  };
  const root = render(Microphone, {
    mode,
    voice: options.voice === undefined ? READY : options.voice,
    send,
    playTone: (tone) => void tones.push(tone),
  });
  return { root, sent, tones, toggle: find<HTMLButtonElement>(root, ".toggle") };
}

async function settle(): Promise<void> {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

describe("the microphone's button", () => {
  it("cuts the microphone, then opens it, and leaves the mode to the core", async () => {
    for (const mode of ["listen", "ptt"] as const) {
      const { sent, tones, toggle } = shown(mode);
      expect(toggle.getAttribute("aria-label")).toBe("Couper le micro");
      toggle.click();
      await settle();
      // A pressed toggle keeps its name; the tooltip says the next press.
      expect(toggle.getAttribute("aria-label")).toBe("Couper le micro");
      expect(toggle.getAttribute("aria-pressed")).toBe("true");
      expect(find(toggle, ".tooltip").textContent).toBe("Rétablir le micro");
      toggle.click();
      await settle();
      expect(sent).toEqual([
        { type: "voice.mute", muted: true },
        { type: "voice.mute", muted: false },
      ]);
      expect(tones).toEqual(["cut", "open"]);
    }
  });

  it("plays nothing and changes nothing before the core answers, whatever the clicks", async () => {
    let accept = (_: CommandOutcome) => {};
    const { sent, tones, toggle } = shown("listen", () => new Promise((resolve) => (accept = resolve)));
    toggle.click();
    toggle.click();
    flushSync();
    expect(sent).toHaveLength(1);
    expect(tones).toEqual([]);
    expect(toggle.getAttribute("aria-label")).toBe("Couper le micro");
    // Not `disabled`: the focus would be thrown to the page.
    expect(toggle.getAttribute("aria-disabled")).toBe("true");
    expect(toggle.disabled).toBe(false);
    accept(ACCEPTED);
    await settle();
    expect(tones).toEqual(["cut"]);
    expect(toggle.hasAttribute("aria-disabled")).toBe(false);
  });

  it("says a refusal, without a sound", async () => {
    for (const [answer, text] of [
      [async () => REFUSED, "Le micro n'a pas changé. Réessaie dans un instant."],
      [async () => Promise.reject(new Error("gone")), "Jarvis ne répond pas : le micro n'a pas changé."],
    ] as const) {
      const { root, tones, toggle } = shown("listen", answer);
      toggle.click();
      await settle();
      expect(find(root, '[role="alert"]').textContent).toBe(text);
      expect(toggle.querySelector(".tooltip"), "over the refusal").toBeNull();
      expect(toggle.getAttribute("aria-label")).toBe("Couper le micro");
      expect(tones).toEqual([]);
    }
  });

  it("leaves the focus where it was under a pointer, so Space goes on talking", () => {
    const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    shown("listen").toggle.dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
  });
});

describe("with no voice to cut", () => {
  it("shows the cut microphone, says why, and does nothing", async () => {
    for (const [voice, why] of [
      [{ state: "no_device" }, "Aucun micro"],
      [{ state: "failed", reason: "no model" }, "Voix indisponible"],
    ] as const) {
      const { sent, toggle } = shown("listen", async () => ACCEPTED, { voice });
      expect(toggle.getAttribute("aria-label")).toBe(why);
      expect(toggle.getAttribute("aria-disabled")).toBe("true");
      expect(toggle.classList.contains("warning")).toBe(true);
      toggle.click();
      await settle();
      expect(sent).toEqual([]);
    }
  });
});

describe("the two sounds", () => {
  /** An audio context that records its notes. */
  function fake() {
    const notes: number[] = [];
    const param = { setValueAtTime: vi.fn(), linearRampToValueAtTime: vi.fn() };
    const node = {
      frequency: { setValueAtTime: (hz: number) => notes.push(hz) },
      gain: param,
      connect: vi.fn(() => node),
      start: vi.fn(),
      stop: vi.fn(),
    };
    const context = {
      state: "running",
      currentTime: 0,
      destination: {},
      createOscillator: () => node,
      createGain: () => node,
    } as unknown as AudioContext;
    return { notes, make: vi.fn(() => context) };
  }

  it("fall when it is cut and rise when it opens, over one context", () => {
    const { notes, make } = fake();
    const play = tonePlayer(make);
    play("cut");
    play("open");
    expect(notes[0]).toBeGreaterThan(notes[1]);
    expect(notes[2]).toBeLessThan(notes[3]);
    expect(make).toHaveBeenCalledTimes(1);
  });

  it("leave the button working when the webview plays nothing", () => {
    const log = vi.spyOn(console, "error").mockImplementation(() => {});
    tonePlayer(() => {
      throw new Error("no audio device");
    })("cut");
    expect(log).toHaveBeenCalledTimes(1);
    log.mockRestore();
  });
});
