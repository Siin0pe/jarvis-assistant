import { describe, expect, it } from "vitest";

import { DEFAULT_SECTION, FOLDERS_PAGE, FULLSCREEN, SETTINGS_SECTIONS, fromKey, fromView, section, type Screen } from "./screen";

describe("fromView", () => {
  it("reduces to the orb", () => {
    expect(fromView(FULLSCREEN, { view: "orb" })).toEqual({ kind: "reduce" });
  });

  it("opens full screen, history and each settings section", () => {
    expect(fromView(FULLSCREEN, { view: "fullscreen" })).toEqual({ kind: "show", screen: FULLSCREEN });
    expect(fromView(FULLSCREEN, { view: "history" })).toEqual({ kind: "show", screen: { name: "history" } });
    for (const s of SETTINGS_SECTIONS) {
      expect(fromView(FULLSCREEN, { view: "settings", page: s })).toEqual({
        kind: "show",
        screen: { name: "settings", section: s },
      });
    }
  });

  it("opens the folders of the privacy section, where a refused deletion brings the user", () => {
    expect(fromView(FULLSCREEN, { view: "settings", page: FOLDERS_PAGE })).toEqual({
      kind: "show",
      screen: { name: "settings", section: "privacy", folders: true },
    });
  });

  it("opens the default section for no page or one the HUD does not know", () => {
    expect(section(null)).toBe(DEFAULT_SECTION);
    expect(section("voice")).toBe(DEFAULT_SECTION);
    expect(section("Model")).toBe(DEFAULT_SECTION);
  });

  it("keeps the journey open", () => {
    expect(fromView({ name: "onboarding" }, { view: "orb" })).toEqual({ kind: "stay" });
    expect(fromView({ name: "onboarding" }, { view: "history" })).toEqual({ kind: "stay" });
  });

  it("brings the journey back for the full screen, without leaving it", () => {
    expect(fromView({ name: "onboarding" }, { view: "fullscreen" })).toEqual({
      kind: "show",
      screen: { name: "onboarding" },
    });
  });

  it("closes the settings and the history, and nothing else", () => {
    expect(fromView({ name: "settings", section: "model" }, { view: "back" })).toEqual({ kind: "back" });
    expect(fromView({ name: "history" }, { view: "back" })).toEqual({ kind: "back" });
    expect(fromView(FULLSCREEN, { view: "back" })).toEqual({ kind: "stay" });
    expect(fromView({ name: "onboarding" }, { view: "back" })).toEqual({ kind: "stay" });
  });

  it("leaves a widget to the full screen", () => {
    expect(fromView(FULLSCREEN, { view: "widget", pluginId: "jarvis.web", widgetId: "results" })).toEqual({ kind: "stay" });
  });
});

describe("fromKey", () => {
  const settings: Screen = { name: "settings", section: "privacy" };

  it("reduces the full screen on Escape", () => {
    expect(fromKey(FULLSCREEN, "Escape")).toEqual({ kind: "reduce" });
  });

  it("closes the settings and the history", () => {
    expect(fromKey(settings, "Escape")).toEqual({ kind: "back" });
    expect(fromKey({ name: "history" }, "Escape")).toEqual({ kind: "back" });
  });

  it("reduces the journey on Escape, without ending it", () => {
    expect(fromKey({ name: "onboarding" }, "Escape")).toEqual({ kind: "reduce" });
  });

  it("ignores other keys", () => {
    expect(fromKey(FULLSCREEN, "Enter")).toEqual({ kind: "stay" });
    expect(fromKey(settings, "Backspace")).toEqual({ kind: "stay" });
  });
});
