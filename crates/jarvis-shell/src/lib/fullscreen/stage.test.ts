import { describe, expect, it } from "vitest";
import { LAYOUT } from "./links";
import { BOTTOM, CHIPS_FROM_BOTTOM, stageOffset, stageScale } from "./stage";

describe("stageScale", () => {
  it("keeps the mockup's size once the core fits above the chips", () => {
    expect(stageScale(1000)).toBe(1);
    expect(stageScale(1200)).toBe(1);
  });

  it("ends the core above the chips on a lower window", () => {
    for (const height of [900, 800, 720, 600]) {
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

describe("stageOffset", () => {
  it("centres the core between the header and the chips on a high window (JAR-221)", () => {
    for (const height of [1080, 1200, 1440]) {
      const offset = stageOffset(height);
      expect(offset).toBeGreaterThan(0);
      const top = LAYOUT.coreTop + offset;
      const bottom = top + LAYOUT.coreSize;
      const chips = height - CHIPS_FROM_BOTTOM;
      // As far below the mockup's top margin as above the chips, with the gap.
      expect(offset).toBeCloseTo(chips - bottom - 8, 6);
    }
    // 1920×1080: the core moves up 29.5 px from JAR-221's place, to leave
    // the request and the answer their boxes (JAR-237).
    expect(LAYOUT.coreTop + stageOffset(1080)).toBe(144.5);
  });

  it("does not move a core that shrinks, nor before the window has a height", () => {
    for (const height of [900, 720, 0]) expect(stageOffset(height)).toBe(0);
  });
});

describe("the bottom's room (JAR-237)", () => {
  it("keeps whole boxes for the request and the answer, one under the other, above the footer", () => {
    // Two lines of request at 17 px, four of answer at 25 px.
    expect(BOTTOM.request).toBe(51);
    expect(BOTTOM.answer).toBe(140);
    expect(CHIPS_FROM_BOTTOM).toBe(323);
    // From the chips down: the chips, a gap, the request, a gap, the answer;
    // what is left is the footer's 60 px and 12 px above it.
    const answerBottom = CHIPS_FROM_BOTTOM - BOTTOM.chips - BOTTOM.gap - BOTTOM.request - BOTTOM.gap - BOTTOM.answer;
    expect(answerBottom).toBeGreaterThanOrEqual(60 + 12);
  });

  it("leaves the core above the chips at 1920×1080 and 1280×800", () => {
    for (const height of [1080, 800]) {
      const coreBottom = (LAYOUT.coreTop + LAYOUT.coreSize) * stageScale(height) + stageOffset(height);
      expect(coreBottom).toBeLessThan(height - CHIPS_FROM_BOTTOM);
    }
  });
});
