import { describe, expect, it } from "vitest";
import { AT_REST, ENTER, LEAVE, STAGGER, cubicBezier, frameMotion, rowMotion, rowsSettledAfterMs } from "./motion";

describe("cubicBezier", () => {
  it("is linear for the diagonal curve", () => {
    const linear = cubicBezier(1 / 3, 1 / 3, 2 / 3, 2 / 3);
    for (const t of [0.1, 0.25, 0.5, 0.9]) expect(linear(t)).toBeCloseTo(t, 5);
  });

  it("matches CSS's ease-out curve of the mockups at known points", () => {
    // cubic-bezier(.2,.7,.2,1) reaches x = 0.2 at s ≈ 0.3865, where y ≈ 0.6382
    // (B(s) solved independently with a 1e-9 bisection in Python).
    const ease = cubicBezier(0.2, 0.7, 0.2, 1);
    expect(ease(0.2)).toBeCloseTo(0.6382, 4);
    expect(ease(0)).toBe(0);
    expect(ease(1)).toBe(1);
  });
});

describe("frameMotion", () => {
  it("never shows a popup closed before it opened", () => {
    for (const now of [2800, 2900, 3100]) {
      expect(frameMotion({ openedAtMs: 2800, closedAtMs: 2700 }, now, false).present).toBe(false);
    }
  });

  const open = { openedAtMs: 1_000, closedAtMs: null };
  const closed = { openedAtMs: 1_000, closedAtMs: 5_000 };

  it("is absent before it opens", () => {
    expect(frameMotion(open, 999, false).present).toBe(false);
  });

  it("starts the entry transparent and 14 px low", () => {
    expect(frameMotion(open, 1_000, false)).toEqual({ opacity: 0, offsetPx: ENTER.offsetPx, present: true, moving: true });
  });

  it("is mostly in place by the middle of the entry (ease-out)", () => {
    const motion = frameMotion(open, 1_000 + ENTER.durationMs / 2, false);
    expect(motion.opacity).toBeGreaterThan(0.8);
    expect(motion.opacity).toBeLessThan(1);
    expect(motion.moving).toBe(true);
  });

  it("rests once the entry's 0.7 s are over, and asks for no more frames", () => {
    expect(frameMotion(open, 1_000 + ENTER.durationMs, false)).toEqual({ opacity: 1, offsetPx: 0, present: true, moving: false });
    expect(frameMotion(closed, 4_999, false)).toBe(AT_REST);
  });

  it("leaves in 0.25 s and is then gone", () => {
    const mid = frameMotion(closed, 5_000 + LEAVE.durationMs / 2, false);
    expect(mid.present).toBe(true);
    expect(mid.opacity).toBeGreaterThan(0);
    expect(mid.opacity).toBeLessThan(1);
    expect(mid.offsetPx).toBeGreaterThan(0);
    expect(frameMotion(closed, 5_000 + LEAVE.durationMs, false)).toMatchObject({ present: false, moving: false });
  });

  it("leaves from where the entry had got to when closed during it", () => {
    const entry = frameMotion(open, 1_100, false);
    const leave = frameMotion({ openedAtMs: 1_000, closedAtMs: 1_100 }, 1_100, false);
    expect(leave.opacity).toBeCloseTo(entry.opacity, 10);
    expect(leave.offsetPx).toBeCloseTo(entry.offsetPx, 10);
    expect(leave.opacity).toBeLessThan(1);
  });

  it("does not move with reduced motion", () => {
    expect(frameMotion(open, 1_000, true)).toBe(AT_REST);
    expect(frameMotion(closed, 5_000, true).present).toBe(false);
  });
});

describe("rowMotion", () => {
  it("waits for each row's turn, then plays the entry", () => {
    // `PopupWeb`: the first row at 0.6 s, then every 0.3 s.
    expect(rowMotion(0, STAGGER.firstMs - 1, false)).toMatchObject({ opacity: 0, offsetPx: ENTER.offsetPx, moving: true });
    expect(rowMotion(1, 900, false).opacity).toBe(0);
    expect(rowMotion(1, 900 + ENTER.durationMs / 2, false).opacity).toBeGreaterThan(0);
    expect(rowMotion(3, 1_500 + ENTER.durationMs, false)).toBe(AT_REST);
  });

  it("is at rest at once with reduced motion", () => {
    expect(rowMotion(3, 0, true)).toBe(AT_REST);
  });

  it("says when the whole list is in", () => {
    expect(rowsSettledAfterMs(0, false)).toBe(0);
    expect(rowsSettledAfterMs(4, false)).toBe(2_200);
    expect(rowsSettledAfterMs(4, true)).toBe(0);
    expect(rowMotion(3, rowsSettledAfterMs(4, false), false)).toBe(AT_REST);
    expect(rowMotion(3, rowsSettledAfterMs(4, false) - 1, false).moving).toBe(true);
  });
});
