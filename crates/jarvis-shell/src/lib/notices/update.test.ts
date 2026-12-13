// The update waiting for a restart: which version the HUD points at, and
// the closed version kept by the webview.
import { afterEach, describe, expect, it, vi } from "vitest";
import type { UpdateState } from "../protocol/UpdateState";
import { CLOSED_KEY, noticeVersion, readyVersion, storedClosedVersion } from "./update";

const ready: UpdateState = { phase: "ready", version: "0.2.0", notes: "", sizeBytes: null };

describe("readyVersion", () => {
  it("is the version of a downloaded update only", () => {
    expect(readyVersion(ready)).toBe("0.2.0");
    expect(readyVersion(null)).toBeNull();
    expect(readyVersion({ phase: "downloading", version: "0.2.0", doneBytes: 1, totalBytes: 2 })).toBeNull();
    expect(readyVersion({ phase: "installed", version: "0.2.0", notes: "" })).toBeNull();
  });
});

describe("noticeVersion", () => {
  it("hides the version the user closed, and shows the next one", () => {
    expect(noticeVersion(ready, null)).toBe("0.2.0");
    expect(noticeVersion(ready, "0.2.0")).toBeNull();
    expect(noticeVersion(ready, "0.1.9")).toBe("0.2.0");
  });
});

describe("storedClosedVersion", () => {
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

  it("keeps the closed version under its key", () => {
    const storage = memoryStorage();
    vi.stubGlobal("localStorage", storage);
    storedClosedVersion.write("0.2.0");
    expect(storage.getItem(CLOSED_KEY)).toBe("0.2.0");
    expect(storedClosedVersion.read()).toBe("0.2.0");
  });

  it("reads nothing from a storage that refuses, so the notice comes back", () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("refused");
      },
      setItem: () => {
        throw new Error("refused");
      },
    } as unknown as Storage);
    expect(() => storedClosedVersion.write("0.2.0")).not.toThrow();
    expect(storedClosedVersion.read()).toBeNull();
  });
});
