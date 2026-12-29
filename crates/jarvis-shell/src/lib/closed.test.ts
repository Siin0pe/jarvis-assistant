// What the user closed, kept by the webview under its own key.
import { afterEach, describe, expect, it, vi } from "vitest";
import { storedClosed } from "./closed";

describe("storedClosed", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  function memoryStorage(): Storage {
    const kept = new Map<string, string>();
    return {
      getItem: (key) => kept.get(key) ?? null,
      setItem: (key, value) => void kept.set(key, value),
    } as Storage;
  }

  it("keeps the id closed last under its own key", () => {
    vi.stubGlobal("localStorage", memoryStorage());
    storedClosed("a").write("0.2.0");
    expect(storedClosed("a").read()).toBe("0.2.0");
    expect(storedClosed("b").read()).toBeNull();
  });

  it("reads nothing from a storage that refuses, so what was closed comes back", () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("refused");
      },
      setItem: () => {
        throw new Error("refused");
      },
    } as unknown as Storage);
    expect(() => storedClosed("a").write("0.2.0")).not.toThrow();
    expect(storedClosed("a").read()).toBeNull();
  });
});
