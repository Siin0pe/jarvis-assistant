import { describe, expect, it } from "vitest";
import { FLASH, UNDO_MS, lineFlash, lineNumber, linesSettledAfterMs, sinceChangesInMs, sinceText, undoProgress } from "./change";

describe("lineFlash", () => {
  it("keeps each line transparent and bright until its turn, 0.25 s after the one before", () => {
    expect(lineFlash(0, FLASH.firstMs - 1, false)).toEqual({ opacity: 0, brightness: FLASH.brightness });
    expect(lineFlash(1, FLASH.firstMs + FLASH.stepMs - 1, false).opacity).toBe(0);
    expect(lineFlash(1, FLASH.firstMs + FLASH.stepMs + 50, false).opacity).toBeGreaterThan(0);
  });

  it("is opaque at 40 % of its flash, still brighter, and at rest after 0.5 s", () => {
    const at40 = lineFlash(0, FLASH.firstMs + FLASH.durationMs * 0.4, false);
    expect(at40.opacity).toBe(1);
    expect(at40.brightness).toBeGreaterThan(1);
    expect(at40.brightness).toBeLessThan(FLASH.brightness);
    expect(lineFlash(0, FLASH.firstMs + FLASH.durationMs, false)).toEqual({ opacity: 1, brightness: 1 });
  });

  it("is at rest at once with reduced motion", () => {
    expect(lineFlash(3, 0, true)).toEqual({ opacity: 1, brightness: 1 });
  });
});

describe("linesSettledAfterMs", () => {
  it("is the last line's end of flash, or nothing to wait for", () => {
    expect(linesSettledAfterMs(4, false)).toBe(FLASH.firstMs + 3 * FLASH.stepMs + FLASH.durationMs);
    expect(linesSettledAfterMs(4, true)).toBe(0);
    expect(linesSettledAfterMs(0, false)).toBe(0);
  });
});

describe("undoProgress", () => {
  it("is 0 until the change is undone, then reaches 1 in 0.5 s", () => {
    expect(undoProgress({ kind: "applied" }, 5_000, false)).toBe(0);
    expect(undoProgress({ kind: "undoing" }, 5_000, false)).toBe(0);
    const undone = { kind: "undone", atMs: 1_000 } as const;
    expect(undoProgress(undone, 1_000, false)).toBe(0);
    const halfway = undoProgress(undone, 1_000 + UNDO_MS / 2, false);
    expect(halfway).toBeGreaterThan(0.5);
    expect(halfway).toBeLessThan(1);
    expect(undoProgress(undone, 1_000 + UNDO_MS, false)).toBe(1);
  });

  it("is 1 at once with reduced motion", () => {
    expect(undoProgress({ kind: "undone", atMs: 1_000 }, 1_000, true)).toBe(1);
  });
});

describe("sinceChangesInMs", () => {
  it("waits for the next whole minute since the change", () => {
    expect(sinceChangesInMs(1_000, 1_000)).toBe(60_000);
    expect(sinceChangesInMs(0, 59_999)).toBe(1);
    expect(sinceChangesInMs(0, 90_000)).toBe(30_000);
  });

  it("never waits more than a minute for a change dated ahead of the calendar", () => {
    expect(sinceChangesInMs(10_000_000_000, 0)).toBe(60_000);
  });
});

describe("sinceText", () => {
  it("says seconds, then minutes, then hours", () => {
    expect(sinceText(0, 59_999)).toBe("il y a quelques secondes");
    expect(sinceText(0, 60_000)).toBe("il y a une minute");
    expect(sinceText(0, 5 * 60_000)).toBe("il y a 5 minutes");
    expect(sinceText(0, 60 * 60_000)).toBe("il y a une heure");
    expect(sinceText(0, 3 * 60 * 60_000)).toBe("il y a 3 heures");
  });

  it("never says a time to come, when the clocks differ a little", () => {
    expect(sinceText(1_000, 0)).toBe("il y a quelques secondes");
  });
});

describe("lineNumber", () => {
  it("numbers a kept line in the changed file, and in the file as it was once undone", () => {
    // One line removed, two added: the old line 15 is now line 16.
    const kept = { kind: "kept", oldNumber: 15, newNumber: 16, text: "x" } as const;
    expect(lineNumber(kept, false)).toBe(16);
    expect(lineNumber(kept, true)).toBe(15);
  });

  it("keeps a removed line's old number and an added line's new one", () => {
    expect(lineNumber({ kind: "removed", oldNumber: 14, text: "x" }, false)).toBe(14);
    expect(lineNumber({ kind: "removed", oldNumber: 14, text: "x" }, true)).toBe(14);
    expect(lineNumber({ kind: "added", newNumber: 15, text: "x" }, false)).toBe(15);
  });
});
