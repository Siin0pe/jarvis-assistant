import { describe, expect, it } from "vitest";
import { keyLabels } from "../keys";
import { currentKeySystem } from "../platform";
import { keyHints, togglesMinimalView } from "./keys";

describe("the help names only keys that work", () => {
  it("writes keys as a French keyboard shows them, one by one", () => {
    expect(keyLabels("Control+Space", "windows")).toEqual(["Ctrl", "Espace"]);
    expect(keyLabels("Control+Shift+KeyP", "windows")).toEqual(["Ctrl", "Maj", "P"]);
    expect(keyLabels("Alt+Digit1", "windows")).toEqual(["Alt", "1"]);
    expect(keyLabels("F5", "windows")).toEqual(["F5"]);
  });

  it("names the Super key as each system does", () => {
    expect(keyLabels("Super+Space", "windows")).toEqual(["Win", "Espace"]);
    expect(keyLabels("Super+Space", "macos")).toEqual(["Cmd", "Espace"]);
    expect(keyLabels("Meta+KeyJ", "linux")).toEqual(["Super", "J"]);
    expect(currentKeySystem("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)")).toBe("macos");
    expect(currentKeySystem("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("windows");
    expect(currentKeySystem("Mozilla/5.0 (X11; Linux x86_64)")).toBe("linux");
  });

  it("names Échap, Entrée, an arrow and the keypad as the settings do", () => {
    const hint = keyHints([{ action: "wake", keys: "Escape+Enter+ArrowUp+Numpad1", state: "active" }], "windows")[0];
    expect(hint).toEqual({ keys: ["Échap", "Entrée", "↑", "Pavé 1"], action: "M'appeler" });
  });

  it("names the active global shortcuts, then the window's keys", () => {
    expect(
      keyHints([
        { action: "wake", keys: "Control+Space", state: "active" },
        { action: "pause", keys: "Control+Shift+KeyP", state: "refused" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "unavailable" },
      ], "windows"),
    ).toEqual([
      { keys: ["Ctrl", "Espace"], action: "M'appeler" },
      { keys: ["Espace"], action: "Parler, touche maintenue" },
      { keys: ["A…Z"], action: "Écrire une demande" },
      { keys: ["Échap"], action: "Réduire en orbe", move: "reduce" },
      { keys: ["Ctrl", "E"], action: "Vue épurée", move: "minimal" },
    ]);
  });

  it("leaves out the keys a closed microphone does not answer", () => {
    const wake = [{ action: "wake", keys: "Control+Space", state: "active" }] as const;
    const actions = (mode: "listen" | "muted" | "ptt") => keyHints(wake, "windows", mode).map((h) => h.action);
    const typed = ["Écrire une demande", "Réduire en orbe", "Vue épurée"];
    expect(actions("listen")).toEqual(["M'appeler", "Parler, touche maintenue", ...typed]);
    expect(actions("ptt")).toEqual(["Parler, touche maintenue", ...typed]);
    expect(actions("muted")).toEqual(typed);
  });

  it("switches the view with Ctrl+E, Cmd+E on macOS, never with AltGr", () => {
    const e = (more: Partial<KeyboardEvent> = {}) => ({
      key: "e",
      ctrlKey: false,
      altKey: false,
      metaKey: false,
      shiftKey: false,
      ...more,
    });
    expect(togglesMinimalView(e({ ctrlKey: true }), "windows")).toBe(true);
    expect(togglesMinimalView(e({ metaKey: true }), "macos")).toBe(true);
    expect(togglesMinimalView(e({ ctrlKey: true }), "macos")).toBe(false);
    // AltGr+E types « € »: Windows reads it as Ctrl+Alt.
    expect(togglesMinimalView(e({ ctrlKey: true, altKey: true, key: "€" }), "windows")).toBe(false);
    expect(togglesMinimalView(e({ ctrlKey: true, altKey: true }), "windows")).toBe(false);
    expect(togglesMinimalView(e(), "linux")).toBe(false);
  });

  it("offers push to talk, held with Space in the window", () => {
    expect(keyHints(null, "linux")).toContainEqual({ keys: ["Espace"], action: "Parler, touche maintenue" });
  });
});
