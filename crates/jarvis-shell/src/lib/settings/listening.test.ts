// What the listening section shows, and the keys a press gives.
import { describe, expect, it } from "vitest";
import { keyLabels } from "../keys";
import { currentKeySystem } from "../platform";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import { autoPauseOptions, delayText, recorded, shortcutOf, shortcutRefusal, stateNote, SUPER_KEY, type Press } from "./listening";

const press = (code: string, mods: Partial<Omit<Press, "code">> = {}): Press => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

describe("keyLabels", () => {
  it("names the core's keys as a French keyboard labels them", () => {
    expect(keyLabels("Control+Space", "linux")).toEqual(["Ctrl", "Espace"]);
    expect(keyLabels("Control+Shift+KeyP", "linux")).toEqual(["Ctrl", "Maj", "P"]);
    expect(keyLabels("Alt+Super+Digit7", "linux")).toEqual(["Alt", "Super", "7"]);
    expect(keyLabels("Ctrl+Alt+F5", "linux")).toEqual(["Ctrl", "Alt", "F5"]);
    expect(keyLabels("Control+Numpad7", "linux")).toEqual(["Ctrl", "Pavé 7"]);
    expect(keyLabels("Super+KeyK", "macos")).toEqual(["Cmd", "K"]);
  });

  it("names the Super key as the system does, the same name as the help", () => {
    expect(keyLabels("Super", currentKeySystem())).toEqual([SUPER_KEY]);
  });

  it("keeps a key it does not know as the core wrote it", () => {
    expect(keyLabels("Control+Banana", "linux")).toEqual(["Ctrl", "Banana"]);
  });
});

describe("recorded", () => {
  it("waits while only modifiers are held, and shows them", () => {
    expect(recorded(press("ControlLeft", { ctrlKey: true }))).toEqual({ kind: "holding", keys: "Control" });
    expect(recorded(press("ShiftRight", { ctrlKey: true, shiftKey: true }))).toEqual({
      kind: "holding",
      keys: "Control+Shift",
    });
  });

  it("gives the physical key with its modifiers, in the core's order", () => {
    expect(recorded(press("KeyJ", { shiftKey: true, ctrlKey: true }))).toEqual({
      kind: "keys",
      keys: "Control+Shift+KeyJ",
    });
    expect(recorded(press("Space", { metaKey: true, altKey: true }))).toEqual({ kind: "keys", keys: "Alt+Super+Space" });
  });

  it("waits on a key the browser cannot name, or a character being composed", () => {
    expect(recorded(press("", { ctrlKey: true }))).toEqual({ kind: "holding", keys: "Control" });
    expect(recorded(press("Unidentified", { ctrlKey: true }))).toEqual({ kind: "holding", keys: "Control" });
    expect(recorded(press("KeyE", { altKey: true, isComposing: true }))).toEqual({ kind: "holding", keys: "Alt" });
  });

  it("sends a key alone: refusing it is the core's rule", () => {
    expect(recorded(press("KeyJ"))).toEqual({ kind: "keys", keys: "KeyJ" });
  });

  it("gives up on Escape alone, and records Escape with a modifier", () => {
    expect(recorded(press("Escape"))).toEqual({ kind: "cancel" });
    expect(recorded(press("Escape", { ctrlKey: true }))).toEqual({ kind: "keys", keys: "Control+Escape" });
  });
});

describe("shortcutOf", () => {
  const statuses: ShortcutStatus[] = [
    { action: "wake", keys: "Control+Space", state: "active" },
    { action: "pause", keys: "Control+Shift+KeyP", state: "refused" },
  ];

  it("shows the core's shortcut, or nothing while it is unknown", () => {
    expect(shortcutOf(statuses, "pause", {})).toEqual(statuses[1]);
    expect(shortcutOf(statuses, "stop", {})).toBeNull();
    expect(shortcutOf(null, "wake", {})).toBeNull();
  });

  it("shows keys the core accepted, active, until it reports them", () => {
    expect(shortcutOf(statuses, "pause", { pause: "Alt+KeyP" })).toEqual({
      action: "pause",
      keys: "Alt+KeyP",
      state: "active",
    });
  });
});

describe("refusals and states", () => {
  it("names each refusal of shortcut.set as the core gives it", () => {
    expect(shortcutRefusal({ code: "shortcut_invalid", keys: "KeyJ" })).toBe("J : ajoute Ctrl, Alt ou Super à une autre touche.");
    expect(shortcutRefusal({ code: "shortcut_in_use", keys: "Control+Space", action: "wake" })).toBe(
      "Ctrl + Espace : ces touches sont déjà celles de « Jarvis ».",
    );
    expect(shortcutRefusal({ code: "shortcut_refused", keys: "Alt+F4" })).toMatch(/^Alt \+ F4 : ces touches sont déjà prises/);
    expect(shortcutRefusal({ code: "shortcuts_unavailable" })).toMatch(/raccourcis globaux/);
    expect(shortcutRefusal({ code: "model_unavailable" })).toBe("Le changement n'a pas pu se faire. Réessaie dans un instant.");
  });

  it("names the Super key as Linux does", () => {
    expect(currentKeySystem()).toBe("linux");
    const message = shortcutRefusal({ code: "shortcut_invalid", keys: "KeyJ" });
    expect(message).toContain("ajoute Ctrl, Alt ou Super à une autre touche");
  });

  it("says nothing of a working shortcut, and why another does not work", () => {
    expect(stateNote("active")).toBeNull();
    expect(stateNote("refused")).toMatch(/déjà prises/);
    expect(stateNote("unavailable")).toBe("Les raccourcis ne marchent pas sur ce système.");
    expect(stateNote("invalid")).toMatch(/pas valables/);
  });
});

describe("automatic pause", () => {
  it("writes a delay in words", () => {
    expect(delayText(10_000)).toBe("10 secondes");
    expect(delayText(30_000)).toBe("30 secondes");
    expect(delayText(60_000)).toBe("1 minute");
    expect(delayText(300_000)).toBe("5 minutes");
    expect(delayText(90_000)).toBe("1 min 30 s");
    expect(delayText(1_000)).toBe("1 seconde");
    expect(delayText(60_400)).toBe("60,4 secondes");
  });

  it("offers the short list, 1 minute among them", () => {
    expect(autoPauseOptions(60_000).map((o) => o.label)).toEqual([
      "10 secondes",
      "15 secondes",
      "30 secondes",
      "1 minute",
      "2 minutes",
      "5 minutes",
      "10 minutes",
    ]);
  });

  it("keeps a value set by hand in its place, never another one", () => {
    expect(autoPauseOptions(90_000).map((o) => o.value)).toEqual(["10000", "15000", "30000", "60000", "90000", "120000", "300000", "600000"]);
  });
});
