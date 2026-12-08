import { describe, expect, it } from "vitest";
import { WAKE_RIPPLE_MS, rippleLeftMs, wakeRipple } from "./wake";

describe("wakeRipple", () => {
  it("starts at the heart, fully seen, the instant of the wake", () => {
    expect(wakeRipple(1_000, 1_000, false)).toEqual({ spread: 0, opacity: 1 });
  });

  it("spreads and fades while it lasts", () => {
    const half = wakeRipple(1_000 + WAKE_RIPPLE_MS / 2, 1_000, false);
    expect(half?.spread).toBeCloseTo(0.875);
    expect(half?.opacity).toBeCloseTo(0.5);
  });

  it("is gone once it ended, before the wake, and with no wake", () => {
    expect(wakeRipple(1_000 + WAKE_RIPPLE_MS, 1_000, false)).toBeNull();
    expect(wakeRipple(999, 1_000, false)).toBeNull();
    expect(wakeRipple(1_000, null, false)).toBeNull();
  });

  it("stands still at its widest with less motion, for the same time", () => {
    expect(wakeRipple(1_000 + WAKE_RIPPLE_MS / 2, 1_000, true)).toEqual({ spread: 1, opacity: 1 });
    expect(wakeRipple(1_000 + WAKE_RIPPLE_MS, 1_000, true)).toBeNull();
  });

  it("says how long the ring still shows, for a still drawing to remove it", () => {
    expect(rippleLeftMs(1_200, 1_000)).toBe(WAKE_RIPPLE_MS - 200);
    expect(rippleLeftMs(1_000 + WAKE_RIPPLE_MS, 1_000)).toBeNull();
    expect(rippleLeftMs(999, 1_000)).toBeNull();
    expect(rippleLeftMs(1_000, null)).toBeNull();
  });
});
