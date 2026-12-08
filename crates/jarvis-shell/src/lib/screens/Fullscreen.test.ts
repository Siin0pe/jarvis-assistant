// @vitest-environment happy-dom
// The full screen's corner actions (JAR-194): the settings and the history
// open from the header, and no « Réduire » button is left (Escape, tested in
// `MainWindow.test.ts`, and the tray icon are the ways to the orb).
import { describe, expect, it, vi } from "vitest";
import { Navigator } from "../nav/navigator.svelte";
import { DEFAULT_SECTION } from "../nav/screen";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import { find, render } from "../ui/test/mount";
import Fullscreen from "./Fullscreen.svelte";

/** The core has no plugin host yet: `plugin.list` says `unavailable`. */
const noPlugins = async (): Promise<CommandOutcome> => ({
  status: "rejected",
  error: { code: "unavailable", command: "plugin.list" },
});

function fullscreen(): { nav: Navigator; root: HTMLElement } {
  const windows = { reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}) };
  const nav = new Navigator(windows);
  const root = render(Fullscreen, { nav, send: noPlugins });
  return { nav, root };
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
