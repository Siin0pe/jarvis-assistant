import { describe, expect, it } from "vitest";
import { LAYOUT, LINK_DROP, linkPoints } from "./links";
import { panelTop } from "./stage";

function parse(points: string): [number, number][] {
  return points.split(" ").map((pair) => {
    const [x, y] = pair.split(",").map(Number);
    return [x, y];
  });
}

describe("the links to the panels", () => {
  it("are the mockup's at 1440 px", () => {
    // `Main.dc.html`'s shape, the panels 48 px from the sides, and its mirror.
    expect(linkPoints("left", 1440)).toEqual({ points: "512,300 452,300 412,260 368,260", dot: { x: 512, y: 300 } });
    expect(linkPoints("right", 1440)).toEqual({
      points: "928,300 988,300 1028,260 1072,260",
      dot: { x: 928, y: 300 },
    });
  });

  it("follow the core to the centre and the panels to the sides on a wider window", () => {
    const left = linkPoints("left", 1920);
    const right = linkPoints("right", 1920);
    expect(left).not.toBeNull();
    expect(right).not.toBeNull();
    expect(left!.dot.x).toBe(960 - 208);
    expect(left!.points.endsWith(" 368,260")).toBe(true);
    expect(right!.points.endsWith(` ${1920 - 368},260`)).toBe(true);
  });

  it("follow the panels' effective top at 1440×900 and 1280×800 without doubling back", () => {
    const edge = LAYOUT.panelMargin + LAYOUT.panelWidth;
    for (const [width, height] of [
      [1440, 900],
      [1280, 800],
    ] as const) {
      const top = panelTop(height);
      const expectedY = top + LINK_DROP;

      const left = linkPoints("left", width, top);
      expect(left).not.toBeNull();
      const l = parse(left!.points);
      expect(l[0]).toEqual([width / 2 - 208, 300]);
      expect(l[3]).toEqual([edge, expectedY]);
      // Monotonic leftward from the dot to the panel's edge, 45° diagonal.
      expect(l[0][0]).toBeGreaterThanOrEqual(l[1][0]);
      expect(l[1][0]).toBeGreaterThanOrEqual(l[2][0]);
      expect(l[2][0]).toBeGreaterThanOrEqual(l[3][0]);
      expect(Math.abs(l[2][0] - l[1][0])).toBeCloseTo(Math.abs(l[2][1] - l[1][1]), 6);

      const right = linkPoints("right", width, top);
      expect(right).not.toBeNull();
      const r = parse(right!.points);
      expect(r[0]).toEqual([width / 2 + 208, 300]);
      expect(r[3]).toEqual([width - edge, expectedY]);
      // Monotonic rightward from the dot to the panel's edge, 45° diagonal.
      expect(r[0][0]).toBeLessThanOrEqual(r[1][0]);
      expect(r[1][0]).toBeLessThanOrEqual(r[2][0]);
      expect(r[2][0]).toBeLessThanOrEqual(r[3][0]);
      expect(Math.abs(r[2][0] - r[1][0])).toBeCloseTo(Math.abs(r[2][1] - r[1][1]), 6);
    }
  });

  it("omit the link only when the panel's edge reaches past the dot (960×600 and under 1152 px)", () => {
    expect(linkPoints("left", 960, panelTop(600))).toBeNull();
    expect(linkPoints("right", 960, panelTop(600))).toBeNull();
    expect(linkPoints("left", 1151, panelTop(800))).toBeNull();
    expect(linkPoints("left", 1152, panelTop(800))).not.toBeNull();
  });
});
