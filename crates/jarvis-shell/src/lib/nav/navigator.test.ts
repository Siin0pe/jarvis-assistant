import { describe, expect, it } from "vitest";

import type { HudView } from "../protocol/HudView";
import type { Since } from "../stores/hud";
import type { WindowSwitch } from "../windows/switch";
import { Navigator } from "./navigator.svelte";
import { FULLSCREEN } from "./screen";

/** Records the switches asked for; fails them while `broken`. */
class FakeSwitch implements WindowSwitch {
  calls: string[] = [];
  broken = false;
  reduce(): Promise<void> {
    return this.#call("reduce");
  }
  restore(): Promise<void> {
    return this.#call("restore");
  }
  #call(name: string): Promise<void> {
    this.calls.push(name);
    return this.broken ? Promise.reject(new Error("no window labelled orb")) : Promise.resolve();
  }
}

const shown = (value: HudView, sinceMs: number): Since<HudView> => ({ value, sinceMs });

describe("Navigator", () => {
  it("starts on the full screen", () => {
    expect(new Navigator(new FakeSwitch()).screen).toEqual(FULLSCREEN);
  });

  it("moves between screens without touching the windows", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    nav.open({ name: "settings", section: "updates" });
    expect(nav.screen).toEqual({ name: "settings", section: "updates" });
    await nav.key("Escape");
    expect(nav.screen).toEqual(FULLSCREEN);
    expect(windows.calls).toEqual([]);
  });

  it("reduces the full screen on Escape", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    await nav.key("Escape");
    expect(windows.calls).toEqual(["reduce"]);
    expect(nav.screen).toEqual(FULLSCREEN);
  });

  it("follows the core's ui.show and brings the main window back", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    await nav.follow(shown({ view: "settings", page: "privacy" }, 10));
    expect(nav.screen).toEqual({ name: "settings", section: "privacy" });
    await nav.follow(shown({ view: "orb" }, 20));
    await nav.follow(shown({ view: "history" }, 30));
    expect(nav.screen).toEqual({ name: "history" });
    expect(windows.calls).toEqual(["restore", "reduce", "restore"]);
  });

  it("follows each ui.show once, so the user can move away from it", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    const view = shown({ view: "history" }, 10);
    await nav.follow(view);
    nav.open(FULLSCREEN);
    await nav.follow(view);
    expect(nav.screen).toEqual(FULLSCREEN);
    expect(windows.calls).toEqual(["restore"]);
    await nav.follow(null);
    expect(windows.calls).toEqual(["restore"]);
  });

  it("follows two ui.show of the same millisecond", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    await nav.follow(shown({ view: "settings", page: "model" }, 10));
    await nav.follow(shown({ view: "history" }, 10));
    expect(nav.screen).toEqual({ name: "history" });
  });

  it("keeps the first launch open when the core asks for a view", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows, { name: "onboarding" });
    await nav.follow(shown({ view: "orb" }, 10));
    await nav.follow(shown({ view: "history" }, 20));
    expect(nav.screen).toEqual({ name: "onboarding" });
    expect(windows.calls).toEqual([]);
  });

  it("brings the first launch back when the core asks for the full screen", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows, { name: "onboarding" });
    await nav.follow(shown({ view: "fullscreen" }, 10));
    expect(nav.screen).toEqual({ name: "onboarding" });
    expect(windows.calls).toEqual(["restore"]);
  });

  it("says why a switch failed, and clears it once one works", async () => {
    const windows = new FakeSwitch();
    const nav = new Navigator(windows);
    windows.broken = true;
    await nav.reduce();
    expect(nav.failure).toBe("no window labelled orb");
    windows.broken = false;
    await nav.reduce();
    expect(nav.failure).toBeNull();
  });
});
