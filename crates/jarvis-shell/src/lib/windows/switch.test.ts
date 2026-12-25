import { describe, expect, it, vi } from "vitest";

import capabilities from "../../../src-tauri/capabilities/default.json";
import orbCapabilities from "../../../src-tauri/capabilities/orb.json";
import macosConfig from "../../../src-tauri/tauri.macos.conf.json";
import config from "../../../src-tauri/tauri.conf.json";
import { MAIN_WINDOW, ORB_WINDOW, windowSwitch, type WindowHandle, type Windows } from "./switch";

/**
 * Fake windows that log what is done to them, in order; `refuseFullscreen`
 * makes asking full screen fail, `visible` and `minimized` are what they say
 * of themselves.
 */
function fakeWindows(
  labels: string[],
  { refuseFullscreen = false, visible = true, minimized = false } = {},
): { windows: Windows; log: string[] } {
  const log: string[] = [];
  const handle = (label: string): WindowHandle => ({
    show: async () => void log.push(`${label}.show`),
    hide: async () => void log.push(`${label}.hide`),
    unminimize: async () => void log.push(`${label}.unminimize`),
    setFocus: async () => void log.push(`${label}.focus`),
    setSimpleFullscreen: async (on) => {
      log.push(`${label}.fullscreen(${on})`);
      if (refuseFullscreen) throw new Error("refused");
    },
    isVisible: async () => visible,
    isMinimized: async () => minimized,
  });
  return {
    log,
    windows: { byLabel: async (label) => (labels.includes(label) ? handle(label) : null) },
  };
}

describe("windowSwitch", () => {
  it("shows the orb before hiding the main window", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    await windowSwitch(windows).reduce();
    expect(log).toEqual(["orb.show", "main.hide"]);
  });

  it("brings the main window back, from the task bar too, before hiding the orb", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    await windowSwitch(windows).restore();
    expect(log).toEqual(["main.show", "main.unminimize", "main.fullscreen(true)", "main.focus", "orb.hide"]);
  });

  it("leaves its size to the shell in a mode that does not fill the screen", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    let fills = false;
    const moves = windowSwitch(windows, undefined, () => fills);
    await moves.restore();
    expect(log).toEqual(["main.show", "main.unminimize", "main.focus", "orb.hide"]);
    // The mode is read at each switch: the user may have changed it.
    fills = true;
    await moves.restore();
    expect(log).toContain("main.fullscreen(true)");
  });

  it("still comes back, focused, when full screen is refused", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW], { refuseFullscreen: true });
    await windowSwitch(windows).restore();
    expect(log).toEqual(["main.show", "main.unminimize", "main.fullscreen(true)", "main.focus", "orb.hide"]);
    expect(warn).toHaveBeenCalledOnce();
    warn.mockRestore();
  });

  it("says when the windows have moved, so the shell looks at them again", async () => {
    // No event says a window was shown or hidden.
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    const moved = windowSwitch(windows, () => void log.push("moved"));
    await moved.reduce();
    await moved.restore();
    expect(log.filter((entry) => entry === "moved")).toHaveLength(2);
    expect(log.indexOf("moved")).toBeGreaterThan(log.indexOf("main.hide"));
    expect(log.at(-1)).toBe("moved");
  });

  it("says the orb shows while the main window is hidden or in the task bar", async () => {
    const shown = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    expect(await windowSwitch(shown.windows).reduced()).toBe(false);
    const hidden = fakeWindows([MAIN_WINDOW, ORB_WINDOW], { visible: false });
    expect(await windowSwitch(hidden.windows).reduced()).toBe(true);
    const minimized = fakeWindows([MAIN_WINDOW, ORB_WINDOW], { minimized: true });
    expect(await windowSwitch(minimized.windows).reduced()).toBe(true);
    expect([shown.log, hidden.log, minimized.log]).toEqual([[], [], []]);
  });

  it("hides nothing when the other window is missing", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW]);
    await expect(windowSwitch(windows).reduce()).rejects.toThrow("no window labelled orb");
    expect(log).toEqual([]);
  });
});

describe("the main window's full screen", () => {
  const windowOf = (windows: readonly { label: string }[], label: string) =>
    windows.find((w) => w.label === label);

  it("opens full screen on Windows and Linux, and the orb does not", () => {
    expect(windowOf(config.app.windows, MAIN_WINDOW)).toMatchObject({ fullscreen: true });
    expect(windowOf(config.app.windows, ORB_WINDOW)).not.toHaveProperty("fullscreen");
  });

  it("leaves macOS's native full screen out, and keeps every other setting", () => {
    // Tauri replaces the whole array from `tauri.macos.conf.json`: it must
    // differ from the common one by the main window's `fullscreen` only.
    const common = config.app.windows.map((w) => {
      const { fullscreen: _ignored, ...rest } = w as typeof w & { fullscreen?: boolean };
      return rest;
    });
    expect(macosConfig.app.windows).toEqual(common);
  });

  it("lets both windows ask for it, as the switch does", () => {
    for (const granted of [capabilities.permissions, orbCapabilities.permissions]) {
      expect(granted).toContain("core:window:allow-set-simple-fullscreen");
      // Showing a minimized window leaves it in the task bar.
      expect(granted).toContain("core:window:allow-unminimize");
    }
  });

  it("lets the main window read whether it is shown, as the switch does", () => {
    expect(capabilities.permissions).toContain("core:window:allow-is-visible");
    expect(capabilities.permissions).toContain("core:window:allow-is-minimized");
  });
});
