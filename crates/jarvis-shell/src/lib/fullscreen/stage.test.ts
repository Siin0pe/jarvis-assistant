import { describe, expect, it } from "vitest";
import { LAYOUT, linkPoints } from "./links";
import { NARROW_PANELS, NOTICES, PANEL_MIN_TOP, cardPlace, chipsFromBottom, narrowCore, noticesWidth, panelMaxHeight, panelTop, stageOffset, stageScale } from "./stage";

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
    // 1920×1080: the core's top sits at 137.5 px, leaving the request and
    // the answer their boxes.
    expect(LAYOUT.coreTop + stageOffset(1080)).toBe(137.5);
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
    // At 960×600, the answer holds two lines: 341 px above, 160 px under 181 px.
    expect(panelMaxHeight(600)! * stageScale(600)).toBeCloseTo(160, 6);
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

describe("cardPlace", () => {
  /** The core as `Fullscreen.svelte` draws it: shrunk alone where the panels are too near to be linked. */
  const small = (width: number, height: number) =>
    linkPoints("right", width) === null && stageScale(height) < 1 ? narrowCore(width, height) : null;

  it("keeps the card between the panels, under the bar across the top and above the chips", () => {
    for (const [width, height] of [
      [960, 600],
      [1100, 700],
      [1152, 640],
      [1280, 720],
      [1280, 800],
      [1440, 900],
      [1920, 1080],
    ] as const) {
      const core = small(width, height);
      const place = cardPlace(width, height, core)!;
      const panels =
        core === null
          ? width / 2 - (width / 2 - LAYOUT.panelMargin - LAYOUT.panelWidth) * stageScale(height)
          : NARROW_PANELS.margin + NARROW_PANELS.width;
      expect(width / 2 - place.width / 2, `${width}×${height}`).toBeGreaterThanOrEqual(panels + 8 - 1e-6);
      expect(place.centreY - place.maxHeight / 2).toBeGreaterThanOrEqual(72 - 1e-6);
      expect(place.centreY + place.maxHeight / 2).toBeLessThanOrEqual(height - chipsFromBottom(height) - 8 + 1e-6);
      // Room for two lines of its name and of its receipt, as measured in the browser.
      expect(place.maxHeight).toBeGreaterThanOrEqual(216);
    }
  });

  it("sits on the core's centre, 480 px wide where the room allows", () => {
    expect(cardPlace(1920, 1080, null)).toMatchObject({ centreY: 137.5 + LAYOUT.coreSize / 2, width: 480, compact: false });
    const core = small(960, 600)!;
    expect(cardPlace(960, 600, core)).toMatchObject({
      centreY: core.top + (LAYOUT.coreSize / 2) * core.scale,
      width: 240,
      compact: true,
    });
  });

  it("takes the small layout as soon as one side is short of the large one's room", () => {
    // 431 px wide but 215 px high, then 346 px high, which holds the large one.
    expect(cardPlace(1151, 640, small(1151, 640))).toMatchObject({ compact: true });
    expect(cardPlace(1366, 768, small(1366, 768))).toMatchObject({ compact: false });
  });

  it("is never under the notices, which keep their own width where there is room", () => {
    for (const width of [960, 1000, 1100, 1151, 1152, 1200, 1255, 1280, 1920]) {
      for (const height of [600, 800, 1200]) {
        const place = cardPlace(width, height, small(width, height));
        const notices = noticesWidth(width, place);
        const left = width - NOTICES.margin - notices;
        expect(left, `${width}×${height}`).toBeGreaterThanOrEqual(width / 2 + place!.width / 2 + 8);
        expect(notices).toBeGreaterThanOrEqual(260);
      }
    }
    expect(noticesWidth(960, cardPlace(960, 600, small(960, 600)))).toBe(304);
    expect(noticesWidth(1920, cardPlace(1920, 1080, null))).toBe(NOTICES.width);
    expect(noticesWidth(0, null)).toBe(NOTICES.width);
  });

  it("is not placed before the window has a size", () => {
    expect(cardPlace(960, 0, null)).toBeNull();
    expect(cardPlace(0, 600, null)).toBeNull();
  });
});
