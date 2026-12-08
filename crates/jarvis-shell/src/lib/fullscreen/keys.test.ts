import { describe, expect, it } from "vitest";
import { currentKeySystem, keyHints, keyLabel } from "./keys";

describe("the footer names only keys that work", () => {
  it("writes keys as a French keyboard shows them", () => {
    expect(keyLabel("Control+Space", "windows")).toBe("Ctrl+Espace");
    expect(keyLabel("Control+Shift+KeyP", "windows")).toBe("Ctrl+Maj+P");
    expect(keyLabel("Alt+Digit1", "windows")).toBe("Alt+1");
    expect(keyLabel("F5", "windows")).toBe("F5");
  });

  it("names the Super key as each system does", () => {
    expect(keyLabel("Super+Space", "windows")).toBe("Win+Espace");
    expect(keyLabel("Super+Space", "macos")).toBe("Cmd+Espace");
    expect(keyLabel("Meta+KeyJ", "linux")).toBe("Super+J");
    expect(currentKeySystem("Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)")).toBe("macos");
    expect(currentKeySystem("Mozilla/5.0 (Windows NT 10.0; Win64; x64)")).toBe("windows");
    expect(currentKeySystem("Mozilla/5.0 (X11; Linux x86_64)")).toBe("linux");
  });

  it("names the active global shortcuts and push to talk, not typing nor Escape (JAR-221)", () => {
    expect(
      keyHints([
        { action: "wake", keys: "Control+Space", state: "active" },
        { action: "pause", keys: "Control+Shift+KeyP", state: "refused" },
        { action: "stop", keys: "Control+Shift+KeyS", state: "unavailable" },
      ], "windows"),
    ).toEqual(["Ctrl+Espace pour m'appeler", "Maintiens Espace pour parler"]);
    // Typing and Escape work without being written (JAR-221).
    expect(keyHints(null, "windows")).toEqual(["Maintiens Espace pour parler"]);
  });

  it("offers push to talk, held with Space in the window", () => {
    expect(keyHints(null, "linux")).toContain("Maintiens Espace pour parler");
  });
});
