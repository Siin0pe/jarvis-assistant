// The update waiting for a restart: which version the HUD points at, and
// the closed version kept by the webview.
import { describe, expect, it, vi } from "vitest";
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
  it("keeps the closed version under its key", () => {
    const setItem = vi.fn();
    vi.stubGlobal("localStorage", { setItem });
    storedClosedVersion.write("0.2.0");
    vi.unstubAllGlobals();
    expect(setItem).toHaveBeenCalledWith(CLOSED_KEY, "0.2.0");
  });
});
