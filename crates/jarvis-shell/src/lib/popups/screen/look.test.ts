import { describe, expect, it } from "vitest";
import { ANTS, SCAN, antsOffsetPx, scanLine } from "./look";

describe("antsOffsetPx", () => {
  it("moves the dashes 24 px each 1.2 s, linearly, then starts again", () => {
    expect(antsOffsetPx(0, false)).toBe(0);
    expect(antsOffsetPx(300, false)).toBeCloseTo(6, 6);
    expect(antsOffsetPx(600, false)).toBeCloseTo(12, 6);
    expect(antsOffsetPx(ANTS.periodMs, false)).toBe(0);
    expect(antsOffsetPx(ANTS.periodMs + 300, false)).toBeCloseTo(6, 6);
  });

  it("stays still with reduced motion", () => {
    expect(antsOffsetPx(600, true)).toBe(0);
  });
});

describe("scanLine", () => {
  const height = 340;

  it("is absent before the look starts and with reduced motion", () => {
    expect(scanLine(-1, height, false)).toBeNull();
    expect(scanLine(1_200, height, true)).toBeNull();
  });

  it("starts at the top, transparent, and fades in over its first tenth", () => {
    expect(scanLine(0, height, false)).toEqual({ offsetPx: 0, opacity: 0 });
    // Halfway through the fade, on a curve symmetric about its middle.
    expect(scanLine(SCAN.periodMs * 0.05, height, false)?.opacity).toBeCloseTo(0.5, 4);
    expect(scanLine(SCAN.periodMs * 0.1, height, false)?.opacity).toBe(1);
  });

  it("reaches the middle at half its sweep, and the bottom, fading out, at its end", () => {
    const middle = scanLine(SCAN.periodMs / 2, height, false);
    expect(middle?.offsetPx).toBeCloseTo((height - SCAN.lineHeightPx) / 2, 4);
    expect(middle?.opacity).toBe(1);
    const end = scanLine(SCAN.periodMs - 1, height, false);
    expect(end?.offsetPx).toBeGreaterThan(height - SCAN.lineHeightPx - 0.1);
    expect(end?.opacity).toBeLessThan(0.01);
  });

  it("sweeps again after 2.4 s", () => {
    expect(scanLine(SCAN.periodMs + 600, height, false)).toEqual(scanLine(600, height, false));
  });
});
