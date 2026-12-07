import { describe, expect, it } from "vitest";
import { LAYOUT } from "./links";
import { CHIPS_FROM_BOTTOM, stageScale } from "./stage";

describe("stageScale", () => {
  it("keeps the mockup's size at 900 px and above", () => {
    expect(stageScale(900)).toBe(1);
    expect(stageScale(1200)).toBe(1);
  });

  it("ends the core above the chips on a lower window", () => {
    for (const height of [800, 720, 600]) {
      const scale = stageScale(height);
      expect(scale).toBeLessThan(1);
      const coreBottom = (LAYOUT.coreTop + LAYOUT.coreSize) * scale;
      expect(coreBottom).toBeLessThan(height - CHIPS_FROM_BOTTOM);
    }
  });

  it("does not shrink before the window has a height", () => {
    expect(stageScale(0)).toBe(1);
  });
});
