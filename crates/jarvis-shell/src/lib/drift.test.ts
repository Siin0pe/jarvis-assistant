import { describe, expect, it } from "vitest";
import { MAX_DEPTH, noise, outline, staggerMs, styleAt } from "./drift";

const MINUTE = 60_000;
const FRAME = 1_000 / 30;

/** The largest gap between two outlines. */
const gap = (a: number[], b: number[]) => Math.max(...a.map((x, i) => Math.abs(x - b[i])));

describe("noise", () => {
  it("stays within -1 and 1, and is the same at every run", () => {
    for (let x = -50; x < 50; x += 0.37) {
      expect(Math.abs(noise(x))).toBeLessThanOrEqual(1);
      expect(noise(x)).toBe(noise(x));
    }
  });

  it("has no corner: a small step moves it a little", () => {
    for (let x = 0; x < 20; x += 0.01) expect(Math.abs(noise(x + 0.001) - noise(x))).toBeLessThan(0.01);
  });
});

describe("the style's drift", () => {
  it("is the same at the same instant: a capture at &t= is repeatable", () => {
    expect(styleAt(123_456)).toEqual(styleAt(123_456));
  });

  it("bends each line within its bounds, and not at all at no strength", () => {
    for (let ms = 0; ms < 60 * MINUTE; ms += 17_000) {
      const style = styleAt(ms);
      expect(style.weights.reduce((a, b) => a + b, 0)).toBeCloseTo(1, 9);
      for (const r of outline(style, 72, 1)) {
        expect(r).toBeGreaterThanOrEqual(1 - MAX_DEPTH);
        expect(r).toBeLessThanOrEqual(1 + MAX_DEPTH);
      }
      expect(outline(style, 24, 0).every((r) => r === 1)).toBe(true);
      expect(staggerMs(style, 110, 0)).toBe(110);
      expect(staggerMs(style, 110, 1)).toBeGreaterThan(0);
    }
  });

  it("changes from one frame to the next by far less than a pixel", () => {
    let before = outline(styleAt(0), 72, 1);
    for (let ms = FRAME; ms < 5 * MINUTE; ms += FRAME) {
      const now = outline(styleAt(ms), 72, 1);
      // A bar is 30 px at most: 0.002 of it is 0.06 px.
      expect(gap(before, now)).toBeLessThan(0.002);
      before = now;
    }
  });

  it("takes another shape over minutes, and never settles into one loop", () => {
    const shapes = Array.from({ length: 120 }, (_, i) => outline(styleAt(i * 30_000), 72, 1));
    // Every shape of an hour differs from the one five minutes before it.
    for (let i = 10; i < shapes.length; i++) expect(gap(shapes[i], shapes[i - 10])).toBeGreaterThan(0.03);
    // The lobe count that leads changes over the hour.
    const leaders = new Set(
      Array.from({ length: 120 }, (_, i) => {
        const w = styleAt(i * 30_000).weights;
        return w.indexOf(Math.max(...w));
      }),
    );
    expect(leaders.size).toBeGreaterThan(1);
    // So does the pulse's spread, both slower and faster than the state's own.
    const staggers = Array.from({ length: 120 }, (_, i) => styleAt(i * 30_000).stagger);
    expect(Math.min(...staggers)).toBeLessThan(0.8);
    expect(Math.max(...staggers)).toBeGreaterThan(1.2);
  });
});
