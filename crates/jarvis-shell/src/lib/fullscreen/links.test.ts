import { describe, expect, it } from "vitest";
import { type LinkPlace, linkLine } from "./links";

const PLACE: LinkPlace = {
  core: { x: 720, top: 100, scale: 1 },
  width: 1440,
  side: 101,
  sideWidth: 276,
  top: 196,
  unit: 1,
};

function parse(points: string): [number, number][] {
  return points.split(" ").map((pair) => {
    const [x, y] = pair.split(",").map(Number);
    return [x, y];
  });
}

describe("the links to the panels", () => {
  it("leave the core's dot level, slope at 45° and reach the panel level", () => {
    expect(linkLine("left", PLACE)).toEqual({ points: "512,300 457,300 377,220 377,220", dot: { x: 512, y: 300 } });
  });

  it("mirror each other", () => {
    const left = parse(linkLine("left", PLACE)!.points);
    const right = parse(linkLine("right", PLACE)!.points);
    expect(right).toEqual(left.map(([x, y]) => [1440 - x, y]));
  });

  it("is not drawn once the panel reaches the core", () => {
    expect(linkLine("left", { ...PLACE, core: { x: 480, top: 100, scale: 1 } })).toBeNull();
  });
});
