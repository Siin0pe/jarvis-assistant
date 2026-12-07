import { describe, expect, it } from "vitest";
import { keyHints, keyLabel } from "./keys";

describe("the footer names only keys that work", () => {
  it("writes keys as a French keyboard shows them", () => {
    expect(keyLabel("Control+Space")).toBe("Ctrl+Espace");
    expect(keyLabel("Control+Shift+KeyP")).toBe("Ctrl+Maj+P");
    expect(keyLabel("Alt+Digit1")).toBe("Alt+1");
    expect(keyLabel("F5")).toBe("F5");
  });

  it("names the active global shortcuts, then the window's keys", () => {
    expect(
      keyHints([
        { action: "wake", keys: "Control+Space", state: "active" },
        { action: "pause", keys: "Control+Shift+KeyP", state: "refused" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "unavailable" },
      ]),
    ).toEqual(["Ctrl+Espace pour m'appeler", "Tape pour écrire", "Échap pour réduire"]);
  });

  it("never offers push to talk, which the core does not handle", () => {
    expect(keyHints(null).join(" ")).not.toMatch(/Espace|parler/);
  });
});
