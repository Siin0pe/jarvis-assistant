import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ENTER_MS, LEAVE_MS } from "../approval/card";
import { ENTER, LEAVE } from "../popups/motion";
import { ENTERED, ENTRY, ENTRY_MS, EASE_OUT, UP, ease, entryAt } from "./entry";

describe("ease", () => {
  it("starts at 0, ends at 1, and clamps outside", () => {
    expect(ease(UP, -1)).toBe(0);
    expect(ease(UP, 0)).toBe(0);
    expect(ease(UP, 1)).toBe(1);
    expect(ease(UP, 2)).toBe(1);
  });

  it("follows the curve, as a browser computes it", () => {
    // A straight curve is the identity.
    expect(ease([0.25, 0.25, 0.75, 0.75], 0.3)).toBeCloseTo(0.3, 6);
    // CSS's ease-out at half time: 0.6847 (WebKit's UnitBezier gives the same).
    expect(ease(EASE_OUT, 0.5)).toBeCloseTo(0.6847, 3);
    // The `up` curve is fast first: most of the way in the first third.
    expect(ease(UP, 1 / 3)).toBeGreaterThan(0.75);
  });
});

describe("the entry", () => {
  it("plays the core, then the links, then the panels, as the mockup", () => {
    const start = entryAt(0);
    expect(start).toEqual({ core: 0, links: 0, left: 0, right: 0 });
    // The core boots alone at first.
    const boot = entryAt(600);
    expect(boot.core).toBeGreaterThan(0);
    expect(boot.links).toBe(0);
    expect(boot.left).toBe(0);
    // The links draw before any panel moves.
    const links = entryAt(1_100);
    expect(links.links).toBeGreaterThan(0);
    expect(links.left).toBe(0);
    // The left panel before the right one.
    const panels = entryAt(1_300);
    expect(panels.left).toBeGreaterThan(0);
    expect(panels.right).toBe(0);
  });

  it("ends at the last part's end, all at 1, and stays there", () => {
    expect(ENTRY_MS).toBe(ENTRY.right.delayMs + ENTRY.right.durationMs);
    expect(ENTERED).toEqual({ core: 1, links: 1, left: 1, right: 1 });
    expect(entryAt(ENTRY_MS + 60_000)).toEqual(ENTERED);
    expect(entryAt(ENTRY_MS - 50).right).toBeLessThan(1);
  });
});

describe("the entry's timings", () => {
  // The design tokens the CSS animations use: the entry runs in script on
  // the store's clock, so it states them again, and must agree.
  const tokens = readFileSync(new URL("../design/tokens.css", import.meta.url), "utf8");
  const token = (name: string) => new RegExp(`--${name}:\\s*([^;]+);`).exec(tokens)?.[1].trim();
  const ms = (value: string | undefined) => (value === undefined ? NaN : parseFloat(value) * 1_000);

  it("match the motion tokens", () => {
    expect(token("ease-out")).toBe(`cubic-bezier(${UP.join(", ")})`);
    expect(ms(token("duration-boot"))).toBe(ENTRY.core.durationMs);
    expect(ms(token("duration-draw"))).toBe(ENTRY.links.durationMs);
    expect(ms(token("duration-enter"))).toBe(ENTRY.left.durationMs);
    expect(ms(token("duration-enter"))).toBe(ENTRY.right.durationMs);
    expect(ms(token("duration-enter"))).toBe(ENTER.durationMs);
    expect(ms(token("duration-enter"))).toBe(ENTER_MS);
    expect(ms(token("duration-word"))).toBe(LEAVE.durationMs);
    expect(ms(token("duration-word"))).toBe(LEAVE_MS);
  });

  it("keep every arrival and leave between 0.2 and 0.5 s", () => {
    for (const name of ["duration-enter", "duration-word"]) {
      expect(ms(token(name)), name).toBeGreaterThanOrEqual(200);
      expect(ms(token(name)), name).toBeLessThanOrEqual(500);
    }
  });
});
