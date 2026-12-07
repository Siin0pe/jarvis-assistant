// The side menu's keys (JAR-150).
import { describe, expect, it } from "vitest";
import { menuTarget } from "./menu";

describe("menuTarget", () => {
  it("moves down and up, wrapping at both ends", () => {
    expect([menuTarget("ArrowDown", 0, 7), menuTarget("ArrowDown", 6, 7)]).toEqual([1, 0]);
    expect([menuTarget("ArrowUp", 3, 7), menuTarget("ArrowUp", 0, 7)]).toEqual([2, 6]);
  });

  it("goes to the ends with Home and End, from anywhere", () => {
    expect([menuTarget("Home", 4, 7), menuTarget("End", 1, 7)]).toEqual([0, 6]);
    // Focus outside the entries (-1): Down starts at the first.
    expect(menuTarget("ArrowDown", -1, 7)).toBe(0);
  });

  it("leaves the other keys, and an empty menu, alone", () => {
    expect([menuTarget("Enter", 2, 7), menuTarget("ArrowRight", 2, 7), menuTarget("ArrowDown", 0, 0)]).toEqual([null, null, null]);
  });
});
