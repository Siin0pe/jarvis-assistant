// @vitest-environment happy-dom
// The full screen's corner actions (JAR-194): the settings and the history
// open from the header, and no « Réduire » button is left (Escape, the tray
// icon and the orb's menu are the ways to the orb).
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

function fullscreen(): { nav: Navigator; root: HTMLElement; reduce: () => void } {
  const windows = { reduce: vi.fn(async () => {}), restore: vi.fn(async () => {}) };
  const nav = new Navigator(windows);
  const root = render(Fullscreen, { nav, send: noPlugins });
  return { nav, root, reduce: windows.reduce };
}

describe("the full screen's corner actions", () => {
  it("opens the settings and the history", () => {
    const { nav, root } = fullscreen();
    find(root, 'button[aria-label="Réglages"]').click();
    expect(nav.screen).toEqual({ name: "settings", section: DEFAULT_SECTION });
    find(root, 'button[aria-label="Historique"]').click();
    expect(nav.screen).toEqual({ name: "history" });
  });

  it("keeps Escape to reach the orb, and leaves no « Réduire » button", async () => {
    const { nav, root, reduce } = fullscreen();
    expect(root.textContent).not.toContain("Réduire");
    await nav.key("Escape");
    expect(reduce).toHaveBeenCalledTimes(1);
  });
});
