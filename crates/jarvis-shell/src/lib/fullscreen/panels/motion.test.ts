import { describe, expect, it } from "vitest";
import { ENTER, LEAVE } from "../../popups/motion";
import type { ActivityRow, ActivityRows } from "./activity";
import { STATUS_FADE_MS, activityMoves, lineMotion, panelMotion, statusOpacity } from "./motion";

describe("a line's entrance", () => {
  it("grows from nothing to its place over the popups' entry", () => {
    expect(lineMotion(1_000, 1_000, false)).toMatchObject({ opacity: 0, offsetPx: ENTER.offsetPx, moving: true });
    const half = lineMotion(1_000, 1_000 + ENTER.durationMs / 2, false);
    expect(half.opacity).toBeGreaterThan(0.5);
    expect(half.opacity).toBeLessThan(1);
    expect(lineMotion(1_000, 1_000 + ENTER.durationMs, false)).toMatchObject({ opacity: 1, offsetPx: 0, moving: false });
  });

  it("is at rest for a line drawn in place, and with reduced motion", () => {
    expect(lineMotion(null, 0, false)).toMatchObject({ opacity: 1, moving: false });
    expect(lineMotion(1_000, 1_000, true)).toMatchObject({ opacity: 1, moving: false });
  });
});

describe("a line's right column", () => {
  it("fades in when it changes", () => {
    expect(statusOpacity(1_000, 1_000, false)).toBe(0);
    expect(statusOpacity(1_000, 1_000 + STATUS_FADE_MS, false)).toBe(1);
    expect(statusOpacity(null, 0, false)).toBe(1);
    expect(statusOpacity(1_000, 1_000, true)).toBe(1);
  });
});

describe("a panel's motion", () => {
  it("comes in with its first line and leaves when it went empty", () => {
    expect(panelMotion(1_000, null, 1_000, false).opacity).toBe(0);
    expect(panelMotion(1_000, null, 5_000, false)).toMatchObject({ opacity: 1, present: true, moving: false });
    const leaving = panelMotion(1_000, 5_000, 5_000 + LEAVE.durationMs / 2, false);
    expect(leaving.present).toBe(true);
    expect(leaving.opacity).toBeLessThan(1);
    expect(panelMotion(1_000, 5_000, 5_000 + LEAVE.durationMs, false).present).toBe(false);
  });

  it("goes at once with reduced motion", () => {
    expect(panelMotion(1_000, 5_000, 5_000, true).present).toBe(false);
  });
});

describe("activityMoves", () => {
  const row = (shownAtMs: number | null, changedAtMs: number | null, steps: ActivityRow["steps"] = []): ActivityRow => ({
    id: "a",
    label: "a",
    lang: "fr",
    state: "done",
    durationMs: null,
    progress: null,
    shownAtMs,
    changedAtMs,
    steps,
    earlier: 0,
  });
  const of = (...rows: ActivityRow[]): ActivityRows => ({ rows, earlier: 0, shownAtMs: null });

  it("holds while a line comes in or its right column fades, a box's calls included", () => {
    expect(activityMoves(of(row(1_000, 1_000)), 1_000 + ENTER.durationMs - 1)).toBe(true);
    expect(activityMoves(of(row(0, 5_000)), 5_000 + STATUS_FADE_MS - 1)).toBe(true);
    expect(activityMoves(of(row(0, 0, [row(5_000, 5_000)])), 5_100)).toBe(true);
    expect(activityMoves(of(row(1_000, 1_000)), 1_000 + ENTER.durationMs)).toBe(false);
    expect(activityMoves(of(row(null, null)), 0)).toBe(false);
  });
});

describe("a panel closed as soon as it opened", () => {
  it("leaves from where it had got to, without a jump, and is gone after the leave", () => {
    const entering = panelMotion(1_000, null, 1_050, false);
    const leaving = panelMotion(1_000, 1_050, 1_050, false);
    expect(leaving.opacity).toBeCloseTo(entering.opacity, 10);
    expect(leaving.offsetPx).toBeCloseTo(entering.offsetPx, 10);
    expect(panelMotion(1_000, 1_050, 1_050 + LEAVE.durationMs, false)).toMatchObject({ present: false, moving: false });
  });
});
