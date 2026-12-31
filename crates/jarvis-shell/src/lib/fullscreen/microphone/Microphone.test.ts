// @vitest-environment happy-dom
// The microphone's buttons: the mode each click asks, the sound played only
// once the core took it, a refusal said without a sound, quick clicks, the
// permanent « Parler » button in every state, and push to talk held by the
// pointer or the keyboard.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import type { VoiceHealth } from "../../protocol/VoiceHealth";
import type { VoiceMode } from "../../protocol/VoiceMode";
import { find, render } from "../../ui/test/mount";
import type { CoreMode } from "../core/mode";
import { pushToTalk } from "./hold";
import Microphone from "./Microphone.svelte";
import { tonePlayer, type Tone } from "./tones";

const ACCEPTED: CommandOutcome = { status: "accepted" };
const REFUSED: CommandOutcome = { status: "rejected", error: { code: "voice_unavailable", reason: "x" } };
const READY: VoiceHealth = { state: "ready" };

function shown(
  mode: VoiceMode,
  answer: () => Promise<CommandOutcome> = async () => ACCEPTED,
  options: { coreMode?: CoreMode; voice?: VoiceHealth | null } = {},
) {
  const sent: Command[] = [];
  const tones: Tone[] = [];
  const send: Send = (command) => {
    sent.push(command);
    return answer();
  };
  const root = render(Microphone, {
    mode,
    coreMode: options.coreMode ?? "rest",
    voice: options.voice === undefined ? READY : options.voice,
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

describe("the « Parler » button", () => {
  it("shows « Parler » when ready and sends listen.wake on click", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, { coreMode: "rest", voice: READY });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Parler");
    expect(button.type).toBe("button");
    expect(button.disabled).toBe(false);
    expect(button.hasAttribute("aria-disabled")).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([{ type: "listen.wake" }]);
  });

  it("shows « Je t'écoute » while listening", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, { coreMode: "listening", voice: READY });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Je t'écoute");
    expect(find(root, ".talk").classList.contains("listening")).toBe(true);
    expect(button.hasAttribute("aria-disabled")).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([{ type: "listen.wake" }]);
  });

  it("stays active as « Parler » while Jarvis speaks", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, { coreMode: "speaking", voice: READY });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Parler");
    expect(button.hasAttribute("aria-disabled")).toBe(false);
    expect(button.disabled).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([{ type: "listen.wake" }]);
  });

  it("is disabled with « Micro coupé » when the microphone is muted", async () => {
    const { root, sent } = shown("muted", async () => ACCEPTED, { coreMode: "rest", voice: READY });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Micro coupé");
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([]);
  });

  it("is disabled with « Aucun micro » when no microphone is found", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, {
      coreMode: "rest",
      voice: { state: "no_device" },
    });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Aucun micro");
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([]);
  });

  it("is disabled with « Voix indisponible » when the voice failed", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, {
      coreMode: "rest",
      voice: { state: "failed", reason: "no model" },
    });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("Voix indisponible");
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([]);
  });

  it("is disabled with « La voix démarre » before voice health is announced", async () => {
    const { root, sent } = shown("listen", async () => ACCEPTED, { coreMode: "rest", voice: null });
    const button = find<HTMLButtonElement>(root, ".talk .button");
    expect(button.textContent?.trim()).toBe("La voix démarre");
    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    button.click();
    await settle();
    expect(sent).toEqual([]);
  });

  it("is replaced by the hold button in push to talk", () => {
    const { root } = shown("ptt", async () => ACCEPTED, { coreMode: "rest", voice: READY });
    expect(root.querySelector(".talk")).toBeNull();
    expect(find(root, ".hold .button").textContent?.trim()).toBe("Maintenir pour parler");
    const listening = shown("ptt", async () => ACCEPTED, { coreMode: "listening", voice: READY });
    expect(find(listening.root, ".hold .button").textContent?.trim()).toBe("Je t'écoute");
  });

  it("leaves the focus where it was under a pointer", () => {
    const press = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    find(shown("listen").root, ".talk .button").dispatchEvent(press);
    expect(press.defaultPrevented).toBe(true);
  });

  it("shows a refusal of listen.wake in the microphone's error slot", async () => {
    for (const [answer, text] of [
      [async () => REFUSED, "L'écoute n'a pas démarré. Réessaie dans un instant."],
      [async () => Promise.reject(new Error("gone")), "Jarvis ne répond pas : l'écoute n'a pas démarré."],
    ] as const) {
      const { root } = shown("listen", answer);
      const button = find<HTMLButtonElement>(root, ".talk .button");
      button.click();
      await settle();
      const alert = find(root, '[role="alert"]');
      expect(alert.textContent).toBe(text);
      expect(button.getAttribute("aria-describedby")).toBe(alert.id);
    }
  });
});

describe("push to talk held on the screen", () => {
  const PRESSED: Command = { type: "voice.ptt", pressed: true };
  const RELEASED: Command = { type: "voice.ptt", pressed: false };
  const HINT = "Pour parler, maintiens Espace, Entrée ou le bouton de la souris enfoncé.";

  function held() {
    const { root, sent } = shown("ptt");
    const button = find<HTMLButtonElement>(root, ".hold .button");
    button.setPointerCapture = vi.fn();
    return { root, button, sent };
  }

  it("shows its button only in push to talk when the voice is ready", () => {
    expect(held().button.textContent?.trim()).toBe("Maintenir pour parler");
    expect(shown("listen").root.querySelector(".hold")).toBeNull();
    expect(shown("muted").root.querySelector(".hold")).toBeNull();
    expect(shown("ptt", async () => ACCEPTED, { voice: null }).root.querySelector(".hold")).toBeNull();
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

  it("explains how to hold when a click comes without a held press", () => {
    const { root, button } = held();
    const status = find(root, '[role="status"]');
    expect(status.textContent).toBe("");

    button.click();
    flushSync();

    expect(status.textContent).toBe(HINT);
  });

  it("explains how to hold on the click a tool sends with its pointer events at once", () => {
    const { root, button, sent } = held();
    button.dispatchEvent(new PointerEvent("pointerdown", { button: 0, pointerId: 1, bubbles: true }));
    button.dispatchEvent(new Event("pointerup", { bubbles: true }));
    button.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    flushSync();

    expect(find(root, '[role="status"]').textContent).toBe(HINT);
    expect(sent).toEqual([PRESSED, RELEASED]);
  });

  it("shows no hint after a held press, and clears it at the next press", async () => {
    const { root, button } = held();
    const status = find(root, '[role="status"]');
    button.click();
    flushSync();
    expect(status.textContent).toBe(HINT);

    button.dispatchEvent(new PointerEvent("pointerdown", { button: 0, pointerId: 1, bubbles: true }));
    flushSync();
    expect(status.textContent).toBe("");
    await settle();
    button.dispatchEvent(new Event("pointerup", { bubbles: true }));
    button.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    flushSync();
    expect(status.textContent).toBe("");
  });

  it("is held from the keyboard too", () => {
    for (const key of [" ", "Enter"]) {
      const { root, button, sent } = held();
      button.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));
      button.dispatchEvent(new KeyboardEvent("keydown", { key, repeat: true, bubbles: true, cancelable: true }));
      button.dispatchEvent(new KeyboardEvent("keyup", { key, bubbles: true }));
      expect(sent).toEqual([PRESSED, RELEASED]);
      expect(find(root, '[role="status"]').textContent).toBe("");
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
