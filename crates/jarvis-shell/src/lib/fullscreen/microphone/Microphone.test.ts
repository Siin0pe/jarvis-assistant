// @vitest-environment happy-dom
// The microphone's buttons: the mode each click asks, the sound played only
// once the core took it, a refusal said without a sound, quick clicks, and
// push to talk held by the pointer or the keyboard.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import type { VoiceMode } from "../../protocol/VoiceMode";
import { find, render } from "../../ui/test/mount";
import { pushToTalk } from "./hold";
import Microphone from "./Microphone.svelte";
import { tonePlayer, type Tone } from "./tones";

const ACCEPTED: CommandOutcome = { status: "accepted" };
const REFUSED: CommandOutcome = { status: "rejected", error: { code: "voice_unavailable", reason: "x" } };

function shown(mode: VoiceMode, answer: () => Promise<CommandOutcome> = async () => ACCEPTED) {
  const sent: Command[] = [];
  const tones: Tone[] = [];
  const send: Send = (command) => {
    sent.push(command);
    return answer();
  };
  const root = render(Microphone, {
    mode,
    send,
    hold: pushToTalk(send),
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
      expect(toggle.getAttribute("aria-label")).toBe("Rétablir le micro");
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

describe("push to talk held on the screen", () => {
  const PRESSED: Command = { type: "voice.ptt", pressed: true };
  const RELEASED: Command = { type: "voice.ptt", pressed: false };

  function held() {
    const { root, sent } = shown("ptt");
    const button = find<HTMLButtonElement>(root, ".button");
    button.setPointerCapture = vi.fn();
    return { button, sent };
  }

  it("shows its button only in push to talk", () => {
    expect(held().button.textContent?.trim()).toBe("Maintenir pour parler");
    expect(shown("listen").root.querySelector(".button")).toBeNull();
    expect(shown("muted").root.querySelector(".button")).toBeNull();
  });

  it("is released once, however the hold ends", () => {
    for (const end of ["pointerup", "pointercancel", "lostpointercapture", "blur"]) {
      const { button, sent } = held();
      button.dispatchEvent(new PointerEvent("pointerdown", { button: 0, pointerId: 1, bubbles: true }));
      expect(button.setPointerCapture).toHaveBeenCalledWith(1);
      button.dispatchEvent(new Event(end, { bubbles: true }));
      button.dispatchEvent(new Event("lostpointercapture", { bubbles: true }));
      expect(sent, end).toEqual([PRESSED, RELEASED]);
    }
  });

  it("is released when its button goes away under the hold", async () => {
    const { root, sent, toggle } = shown("ptt");
    const hold = () =>
      find(root, ".hold .button").dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
      );
    hold();
    toggle.click();
    await settle();
    expect(root.querySelector(".hold")).toBeNull();
    expect(sent.at(-1)).toEqual(RELEASED);
    toggle.click();
    await settle();
    hold();
    expect(sent.at(-1), "the next hold is heard").toEqual(PRESSED);
  });

  it("ignores the other buttons of the mouse", () => {
    const { button, sent } = held();
    button.dispatchEvent(new PointerEvent("pointerdown", { button: 2, pointerId: 1, bubbles: true }));
    expect(sent).toEqual([]);
  });

  it("is held from the keyboard too", () => {
    for (const key of [" ", "Enter"]) {
      const { button, sent } = held();
      button.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      button.dispatchEvent(new KeyboardEvent("keydown", { key, repeat: true, bubbles: true, cancelable: true }));
      button.dispatchEvent(new KeyboardEvent("keyup", { key, bubbles: true }));
      expect(sent).toEqual([PRESSED, RELEASED]);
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
