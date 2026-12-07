import { describe, expect, it } from "vitest";

import { MAIN_WINDOW, ORB_WINDOW, windowSwitch, type WindowHandle, type Windows } from "./switch";

/** Two fake windows that log what is done to them, in order. */
function fakeWindows(labels: string[]): { windows: Windows; log: string[] } {
  const log: string[] = [];
  const handle = (label: string): WindowHandle => ({
    show: async () => void log.push(`${label}.show`),
    hide: async () => void log.push(`${label}.hide`),
    setFocus: async () => void log.push(`${label}.focus`),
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
    expect(log).toEqual(["main.show", "main.focus", "orb.hide"]);
  });

  it("hides nothing when the other window is missing", async () => {
    const { windows, log } = fakeWindows([MAIN_WINDOW]);
    await expect(windowSwitch(windows).reduce()).rejects.toThrow("no window labelled orb");
    expect(log).toEqual([]);
  });
});
