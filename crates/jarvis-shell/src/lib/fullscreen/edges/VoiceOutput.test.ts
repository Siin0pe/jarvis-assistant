// @vitest-environment happy-dom
// The footer's voice button: a click sends `voice.output`, the words follow
// the core's value only, and a change that did not happen is said.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import { Navigator } from "../../nav/navigator.svelte";
import type { Command } from "../../protocol/Command";
import Fullscreen from "../../screens/Fullscreen.svelte";
import { HudStore } from "../../stores/hud.svelte";
import { find, render } from "../../ui/test/mount";
import VoiceOutput from "./VoiceOutput.svelte";

const button = (root: HTMLElement): HTMLButtonElement => find(root, ".voice-output button");
const words = (root: HTMLElement): string | undefined => button(root).textContent?.trim();

/** A `send` that accepts everything and logs the voice's commands. */
function fakeSend(): { send: Send; sent: Command[] } {
  const sent: Command[] = [];
  const send: Send = async (command) => {
    if (command.type === "voice.output") sent.push(command);
    return { status: "accepted" };
  };
  return { send, sent };
}

describe("the voice button of the full screen", () => {
  it("sends voice.output, its words following the value the core publishes", async () => {
    const { send, sent } = fakeSend();
    const store = new HudStore({ now: () => 0 });
    const nav = new Navigator({ reduce: async () => {}, restore: async () => {}, reduced: async () => false });
    const root = render(Fullscreen, { nav, store, send });
    const publish = (seq: number, enabled: boolean): void => {
      store.receive({ seq, tsMs: 0, turnId: null, event: { type: "voice.output", enabled } });
      flushSync();
    };
    // Nothing is offered before the core said whether it answers aloud.
    expect(root.querySelector(".voice-output")).toBeNull();

    publish(1, true);
    expect(words(root)).toBe("Couper le son");
    button(root).click();
    flushSync();
    expect(button(root).getAttribute("aria-disabled")).toBe("true");
    await vi.waitFor(() => expect(button(root).getAttribute("aria-disabled")).toBeNull());
    expect(sent).toEqual([{ type: "voice.output", enabled: false }]);
    // Accepted, but the core has not said it changed.
    expect(words(root)).toBe("Couper le son");

    publish(2, false);
    expect(words(root)).toBe("Rétablir le son");
    expect(button(root).getAttribute("aria-label")).toBe("Couper le son");
    expect(button(root).getAttribute("aria-pressed")).toBe("true");
    button(root).click();
    expect(sent.at(-1)).toEqual({ type: "voice.output", enabled: true });
  });

  it("sends one command per answer of the core", async () => {
    let answer: () => void = () => {};
    const send = vi.fn<Send>(
      () => new Promise((resolve) => (answer = () => resolve({ status: "accepted" }))),
    );
    const root = render(VoiceOutput, { on: true, send });
    button(root).click();
    button(root).click();
    flushSync();
    expect(send).toHaveBeenCalledOnce();
    expect(button(root).getAttribute("aria-disabled")).toBe("true");
    answer();
    await vi.waitFor(() => expect(button(root).getAttribute("aria-disabled")).toBeNull());
    button(root).click();
    expect(send).toHaveBeenCalledTimes(2);
  });

  it("says why the voice did not change", async () => {
    const cases: [Send, string][] = [
      [
        async () => ({ status: "rejected", error: { code: "unavailable", command: "voice.output" } }),
        "La voix n'a pas changé. Réessaie dans un instant.",
      ],
      [
        async () => {
          throw new Error("gone");
        },
        "Jarvis ne répond pas : la voix n'a pas changé.",
      ],
    ];
    for (const [send, said] of cases) {
      const root = render(VoiceOutput, { on: true, send });
      button(root).click();
      await vi.waitFor(() => expect(root.querySelector('[role="alert"]')?.textContent).toBe(said));
      expect(root.querySelector(".tooltip"), "over the refusal").toBeNull();
      expect(button(root).getAttribute("aria-label")).toBe("Couper le son");
    }
  });

  it("leaves the focus where it was on a mouse press, so Space goes on talking", () => {
    const root = render(VoiceOutput, { on: true, send: fakeSend().send });
    const down = new MouseEvent("mousedown", { bubbles: true, cancelable: true });
    button(root).dispatchEvent(down);
    expect(down.defaultPrevented).toBe(true);
  });
});
