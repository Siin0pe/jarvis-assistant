import { describe, expect, it, vi } from "vitest";

import capabilities from "../../../src-tauri/capabilities/default.json";
import orbCapabilities from "../../../src-tauri/capabilities/orb.json";
import macosConfig from "../../../src-tauri/tauri.macos.conf.json";
import config from "../../../src-tauri/tauri.conf.json";
import { MAIN_WINDOW, ORB_WINDOW, windowSwitch, type WindowHandle, type Windows } from "./switch";

/** Fake windows that log what is done to them, in order; `refuseFullscreen` makes asking full screen fail. */
function fakeWindows(
  labels: string[],
  { refuseFullscreen = false } = {},
): { windows: Windows; log: string[] } {
  const log: string[] = [];
  const handle = (label: string): WindowHandle => ({
    show: async () => void log.push(`${label}.show`),
    hide: async () => void log.push(`${label}.hide`),
    setFocus: async () => void log.push(`${label}.focus`),
    setSimpleFullscreen: async (on) => {
      log.push(`${label}.fullscreen(${on})`);
      if (refuseFullscreen) throw new Error("refused");
    },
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

  it("shows and focuses the main window before hiding the orb", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW]);
    await windowSwitch(windows).restore();
    expect(log).toEqual(["main.show", "main.fullscreen(true)", "main.focus", "orb.hide"]);
  });

  it("still comes back, focused, when full screen is refused", async () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const { windows, log } = fakeWindows([MAIN_WINDOW, ORB_WINDOW], { refuseFullscreen: true });
    await windowSwitch(windows).restore();
    expect(log).toEqual(["main.show", "main.fullscreen(true)", "main.focus", "orb.hide"]);
    expect(warn).toHaveBeenCalledOnce();
    warn.mockRestore();
  });

  it("hides nothing when the other window is missing", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW]);
    await expect(windowSwitch(windows).reduce()).rejects.toThrow("no window labelled orb");
    expect(log).toEqual([]);
  });
});

describe("the main window's full screen (JAR-181)", () => {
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
    }
  });
});
