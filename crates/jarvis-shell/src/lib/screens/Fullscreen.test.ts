// @vitest-environment happy-dom
// The full screen's corner actions (JAR-194): the settings and the history
// open from the header, and no « Réduire » button is left (Escape, tested in
// `MainWindow.test.ts`, and the tray icon are the ways to the orb).
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../bridge/send";
import { Navigator } from "../nav/navigator.svelte";
import { DEFAULT_SECTION } from "../nav/screen";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { find, render } from "../ui/test/mount";
import Fullscreen from "./Fullscreen.svelte";

/** The core has no plugin host yet: `plugin.list` says `unavailable`. */
const noPlugins = async (): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: "plugin.list" },
});

function fullscreen(): { nav: Navigator; root: HTMLElement; sent: Command[] } {
  const windows = { reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}) };
  const nav = new Navigator(windows);
  const sent: Command[] = [];
  const send = vi.fn<Send>(async (command) => {
    sent.push(command);
    return noPlugins();
  });
  const root = render(Fullscreen, { nav, send });
  // The screen reads the plugin list when it mounts; only the keys matter.
  sent.length = 0;
  return { nav, root, sent };
}

/** A key press on the window, as a browser sends it. */
function press(event: "keydown" | "keyup", init: KeyboardEventInit = {}, target: EventTarget = document.body) {
  target.dispatchEvent(new KeyboardEvent(event, { key: " ", bubbles: true, cancelable: true, ...init }));
}

describe("the full screen's corner actions", () => {
  it("opens the settings and the history", () => {
    const { nav, root } = fullscreen();
    find(root, 'button[aria-label="Réglages"]').click();
    expect(nav.screen).toEqual({ name: "settings", section: DEFAULT_SECTION });
    find(root, 'button[aria-label="Historique"]').click();
    expect(nav.screen).toEqual({ name: "history" });
  });

  it("leaves no « Réduire » button", () => {
    expect(fullscreen().root.textContent).not.toContain("Réduire");
  });
});

describe("push to talk with Space (JAR-168)", () => {
  it("sends pressed once, then released once", () => {
    const { sent } = fullscreen();
    press("keydown");
    // The key's own repeats do not press again.
    press("keydown", { repeat: true });
    press("keyup");
    expect(sent).toEqual([
      { type: "voice.ptt", pressed: true },
      { type: "voice.ptt", pressed: false },
    ]);
  });

  it("leaves Space to a text field", () => {
    const { root, sent } = fullscreen();
    const field = document.createElement("input");
    root.append(field);
    field.focus();
    press("keydown", {}, field);
    press("keyup", {}, field);
    expect(sent).toEqual([]);
  });

  it("names the key in the footer", () => {
    expect(fullscreen().root.textContent).toContain("Maintiens Espace pour parler");
  });
});
