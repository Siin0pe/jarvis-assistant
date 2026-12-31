import { describe, expect, it } from "vitest";
import { LAYOUT } from "./links";
import { NARROW_PANELS, PANEL_MIN_TOP, chipsFromBottom, narrowCore, panelMaxHeight, panelsOverCore, panelTop, stageOffset, stageScale } from "./stage";

describe("stageScale", () => {
  it("keeps the mockup's size once the core fits above the chips", () => {
    expect(stageScale(1005)).toBe(1);
    expect(stageScale(1200)).toBe(1);
  });

  it("ends the core above the chips on a lower window", () => {
    for (const height of [900, 800, 720, 600]) {
      const scale = stageScale(height);
      expect(scale).toBeLessThan(1);
      const coreBottom = (LAYOUT.coreTop + LAYOUT.coreSize) * scale;
      expect(coreBottom).toBeLessThan(height - chipsFromBottom(height));
    }
  });

  it("does not shrink before the window has a height", () => {
    expect(stageScale(0)).toBe(1);
  });
});

describe("stageOffset", () => {
  it("centres the core between the header and the chips on a high window", () => {
    for (const height of [1080, 1200, 1440]) {
      const offset = stageOffset(height);
      expect(offset).toBeGreaterThan(0);
      const top = LAYOUT.coreTop + offset;
      const bottom = top + LAYOUT.coreSize;
      const chips = height - chipsFromBottom(height);
      // As far below the mockup's top margin as above the chips, with the gap.
      expect(offset).toBeCloseTo(chips - bottom - 8, 6);
    }
    // 1920×1080: the core's top sits at 142.5 px, leaving the request and
    // the answer their boxes.
    expect(LAYOUT.coreTop + stageOffset(1080)).toBe(142.5);
  });

  it("does not move a core that shrinks, nor before the window has a height", () => {
    for (const height of [900, 720, 0]) expect(stageOffset(height)).toBe(0);
  });
});

describe("the bottom's room", () => {
  it("leaves the core above the chips at 1920×1080 and 1280×800", () => {
    for (const height of [1080, 800]) {
      const coreBottom = (LAYOUT.coreTop + LAYOUT.coreSize) * stageScale(height) + stageOffset(height);
      expect(coreBottom).toBeLessThan(height - chipsFromBottom(height));
    }
  });
});

describe("the unit", () => {
  it("sizes the bottom's boxes with the text they hold", () => {
    expect(chipsFromBottom(900)).toBe(284);
    // 960×600: two lines of the answer, each size at its own floor.
    expect(chipsFromBottom(600, 5 / 6)).toBe(196);
  });
});

describe("panelTop and panelMaxHeight", () => {
  it("keep Sources and Activity at 181 px on screen at 960×600, 1280×800 and 1440×900", () => {
    for (const height of [600, 800, 900]) {
      const scale = stageScale(height);
      const offset = stageOffset(height);
      const top = panelTop(height);
      const max = panelMaxHeight(height);
      expect(top).toBeGreaterThan(LAYOUT.panelTop);
      expect(top * scale + offset).toBeCloseTo(PANEL_MIN_TOP, 6);
      expect(max).not.toBeNull();
      expect((top + max!) * scale + offset).toBeCloseTo(height - chipsFromBottom(height), 6);
    }
    // At 960×600, the answer holds two lines: 404 px above, 223 px under 181 px.
    expect(panelMaxHeight(600, 5 / 6)! * stageScale(600, 5 / 6)).toBeCloseTo(223, 6);
  });

  it("leave the panels at the mockup's top from 1005 px high and above", () => {
    for (const height of [1005, 1080, 1440]) {
      const top = panelTop(height);
      const max = panelMaxHeight(height);
      expect(top).toBe(LAYOUT.panelTop);
      expect(top * stageScale(height) + stageOffset(height)).toBeGreaterThanOrEqual(PANEL_MIN_TOP);
      expect(max).not.toBeNull();
      expect((top + max!) * stageScale(height) + stageOffset(height)).toBeCloseTo(height - chipsFromBottom(height), 6);
    }
  });

  it("keep the mockup's top and no height cap before the window has a height", () => {
    expect(panelTop(0)).toBe(LAYOUT.panelTop);
    expect(panelMaxHeight(0)).toBeNull();
  });
});

describe("narrowCore", () => {
  it("fits the core between the panels and above the chips", () => {
    for (const [width, height] of [
      [960, 600],
      [1000, 800],
      [1100, 1080],
    ] as const) {
      const core = narrowCore(width, height)!;
      const side = LAYOUT.coreSize * core.scale;
      expect(side).toBeLessThanOrEqual(width - 2 * (NARROW_PANELS.margin + NARROW_PANELS.width) + 1e-6);
      expect(core.top + side).toBeLessThan(height - chipsFromBottom(height));
    }
  });

  it("is not placed before the window has a height", () => {
    expect(narrowCore(960, 0)).toBeNull();
  });
});

describe("panels over the core", () => {
  it("are opaque only where the rings reach behind them", () => {
    // The mockup's windows: the panels clear the rings.
    for (const width of [1280, 1440, 1920]) expect(panelsOverCore(width, null)).toBe(false);
    expect(panelsOverCore(1200, null)).toBe(true);
    // A core shrunk for a narrow window fits between them.
    expect(panelsOverCore(960, { top: 0, scale: 0.4 })).toBe(false);
  });
});
