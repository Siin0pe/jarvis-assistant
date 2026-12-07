import { describe, expect, it } from "vitest";
import { linkPoints } from "./links";

describe("the links to the panels", () => {
  it("are the mockup's at 1440 px", () => {
    // `Main.dc.html`: `512,300 452,300 412,260 376,260` and its mirror.
    expect(linkPoints("left", 1440)).toEqual({ points: "512,300 452,300 412,260 376,260", dot: { x: 512, y: 300 } });
    expect(linkPoints("right", 1440)).toEqual({
      points: "928,300 988,300 1028,260 1064,260",
      dot: { x: 928, y: 300 },
    });
  });

  it("follow the core to the centre and the panels to the sides on a wider window", () => {
    const left = linkPoints("left", 1920);
    expect(left.dot.x).toBe(960 - 208);
    expect(left.points.endsWith(" 376,260")).toBe(true);
    expect(linkPoints("right", 1920).points.endsWith(` ${1920 - 376},260`)).toBe(true);
  });
});
