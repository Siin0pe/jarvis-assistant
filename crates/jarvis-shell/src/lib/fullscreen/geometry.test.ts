import { describe, expect, it } from "vitest";
import { type Around, places } from "./geometry";

/** The mockup's four window sizes. */
const SIZES = [
  [1440, 900],
  [1920, 1080],
  [1280, 800],
  [960, 600],
] as const;

function around(width: number, height: number, with_: Partial<Around> = {}): Around {
  return {
    width,
    height,
    minimal: false,
    bar: "left",
    card: false,
    notices: false,
    window: "none",
    activity: false,
    startHeight: 0,
    cornerHeight: 0,
    noticesHeight: 0,
    cardHeight: 0,
    raised: 0,
    ...with_,
  };
}

/** The core's box on screen: left, top, side. */
function core(at: ReturnType<typeof places>): [number, number, number] {
  const side = 560 * at.core.scale;
  return [at.core.x - side / 2, at.core.top, side];
}

describe("the core at rest", () => {
  it.each([
    [1440, 900, 478, 86, 484],
    [1920, 1080, 658, 115, 605],
    [1280, 800, 433, 74, 415],
    [960, 600, 333, 52, 293],
  ])("sits where the mockup puts it at %i × %i", (width, height, left, top, side) => {
    const [x, y, size] = core(places(around(width, height)));
    expect(Math.abs(x - left)).toBeLessThanOrEqual(1);
    expect(Math.abs(y - top)).toBeLessThanOrEqual(1);
    expect(Math.abs(size - side)).toBeLessThanOrEqual(1);
  });
});

describe("the top right column", () => {
  it.each(SIZES)("stays clear of the core at %i × %i", (width, height) => {
    const at = places(around(width, height));
    const [left, , side] = core(at);
    expect(at.info).toBeGreaterThanOrEqual(150);
    expect(at.info).toBeLessThanOrEqual(270 * at.unit);
    expect(width - 56 * at.unit - at.info).toBeGreaterThan(left + side / 2 + 0.78 * (side / 2));
  });
});

describe("the top right column beside a bar on the right", () => {
  it.each(SIZES)("ends before the bar at %i × %i", (width, height) => {
    const at = places(around(width, height, { bar: "right" }));
    expect(at.infoInset).toBe(at.side - 56 * at.unit);
    expect(at.infoInset).toBeGreaterThan(0);
    expect(places(around(width, height)).infoInset).toBe(0);
  });
});

describe("nothing covers anything", () => {
  const cases: [string, Partial<Around>][] = [
    ["a card", { card: true, activity: true }],
    ["messages", { notices: true, noticesHeight: 200, activity: true }],
    ["a window beside the bar", { window: "placed", activity: true }],
    ["a window and messages", { window: "placed", notices: true, noticesHeight: 90 }],
    ["a window with the bar on the right", { window: "placed", bar: "right" }],
    ["a window with the bar on top", { window: "placed", bar: "top" }],
    ["the minimal view with a card", { minimal: true, card: true }],
  ];

  it.each(cases)("with %s, from 960 × 600 to 1920 × 1080", (_name, open) => {
    for (const [width, height] of SIZES) {
      const at = places(around(width, height, open));
      const [left, , size] = core(at);
      const right = left + size;
      if (open.card) expect(right).toBeLessThanOrEqual(width - at.side - at.card.width);
      if (open.notices && at.notices.shown) expect(right).toBeLessThanOrEqual(width - at.side - at.notices.width);
      if (open.window === "placed" && !open.card) {
        const window = at.window.at.x;
        const clear = window > at.core.x ? right <= window : left >= window + at.window.size.width;
        expect(clear).toBe(true);
      }
      if (at.activity.shown) expect(right).toBeLessThanOrEqual(width - at.side - at.activity.width);
      if (at.sources.shown) expect(left).toBeGreaterThanOrEqual(at.side + at.sources.width);
      // The request and the answer stay between the same neighbours.
      if (open.card) expect(at.talk.left + at.talk.width).toBeLessThanOrEqual(width - at.side - at.card.width);
    }
  });

  it("ends the answer above what shows over the entry", () => {
    for (const [width, height] of SIZES) {
      const { talk } = places(around(width, height));
      // One line of the entry already has its place under the answer.
      expect(places(around(width, height, { raised: 20 })).talk.bottom).toBe(talk.bottom);
      // One line as the page measures it: rounded to a whole px.
      const line = Math.round(Math.max(34, 40 * places(around(width, height)).unit));
      expect(places(around(width, height, { raised: line })).talk.bottom).toBe(talk.bottom);
      const over = places(around(width, height, { raised: 200 }));
      expect(over.talk.bottom).toBeGreaterThan(talk.bottom + 150);
      // The bar itself, which the windows stop at, does not move.
      expect(over.foot).toBe(talk.bottom);
    }
  });

  it("ends the columns above the request and the answer", () => {
    for (const [width, height] of SIZES) {
      const at = places(around(width, height, { activity: true }));
      expect(at.sources.top + at.sources.maxHeight).toBeLessThan(at.talk.top);
      expect(at.activity.top + at.activity.maxHeight).toBeLessThan(at.talk.top);
    }
  });

  it("starts the left column and a window under what the top left corner holds", () => {
    const at = places(around(960, 600, { window: "placed", startHeight: 140 }));
    expect(at.sources.top).toBeGreaterThan(140);
    expect(at.window.at.y).toBeGreaterThan(140);
  });

  it("shows Activity beside a window the user moved", () => {
    for (const [width, height] of SIZES) {
      expect(places(around(width, height, { window: "moved", bar: "right", activity: true })).activity.shown).toBe(true);
    }
  });

  it("leaves a window under long messages half of their column, and one the user moved all its height", () => {
    for (const [width, height] of SIZES) {
      const open = { window: "placed", bar: "right", notices: true } as const;
      const long = places(around(width, height, { ...open, noticesHeight: 2000 }));
      expect(long.notices.room).toBe(1);
      expect(long.window.size.height).toBeGreaterThanOrEqual(long.notices.maxHeight - 8 * long.unit - 1);
      expect(long.window.movedSize).toEqual(places(around(width, height, open)).window.movedSize);
    }
  });

  it("keeps room for Activity under long messages", () => {
    for (const [width, height] of SIZES) {
      const at = places(around(width, height, { notices: true, noticesHeight: 2000, activity: true }));
      if (at.activity.shown) expect(at.activity.maxHeight).toBeGreaterThanOrEqual(at.notices.maxHeight - 8 * at.unit - 1);
    }
  });

  it("gives a moved window the same size whatever the lines under the clock", () => {
    const open = { window: "moved", bar: "right" } as const;
    const lines = places(around(960, 600, { ...open, startHeight: 200 }));
    expect(lines.window.movedSize).toEqual(places(around(960, 600, open)).window.movedSize);
  });

  it("leaves the core where it is for a window the user moved", () => {
    for (const [width, height] of SIZES) {
      expect(places(around(width, height, { window: "moved" })).core).toEqual(places(around(width, height)).core);
    }
  });

  it("gives the same core with the bar on the left, on top or on the right", () => {
    for (const [width, height] of SIZES) {
      const rest = places(around(width, height)).core;
      for (const bar of ["top", "right"] as const) expect(places(around(width, height, { bar })).core).toEqual(rest);
    }
  });

  it("keeps the core alone in the middle in the minimal view", () => {
    for (const [width, height] of SIZES) {
      const at = places(around(width, height, { minimal: true, activity: true }));
      expect(at.core.x).toBe(width / 2);
      expect([at.sources.shown, at.activity.shown]).toEqual([false, false]);
    }
  });
});

describe("the columns", () => {
  it("put a window beside the bar at the mockup's place", () => {
    const at = places(around(1440, 900, { window: "placed" }));
    expect(Math.round(at.window.at.x)).toBe(101);
    expect(Math.round(at.window.at.y)).toBe(169);
    expect(at.window.size.width).toBe(400);
  });

  it("make the messages wait for the card on a window under 880 px high", () => {
    expect(places(around(1280, 800, { card: true, notices: true })).notices.shown).toBe(false);
    expect(places(around(1440, 900, { card: true, notices: true })).notices).toMatchObject({ shown: true, room: 1 });
  });

  it("start Activity under the messages", () => {
    const at = places(around(1440, 900, { notices: true, noticesHeight: 100, activity: true }));
    expect(at.activity.top).toBe(at.notices.top + 108);
  });
});
