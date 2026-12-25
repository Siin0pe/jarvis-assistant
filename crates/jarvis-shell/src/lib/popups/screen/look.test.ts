import { describe, expect, it } from "vitest";
import { ANTS, antsOffsetPx } from "./look";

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
