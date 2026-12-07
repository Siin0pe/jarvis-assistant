// The history's days and times: calendar days on the machine's clock.
import { describe, expect, it } from "vitest";
import { dayLabel, groupByDay, timeLabel, whenLabel } from "./days";

/** A local time, as the machine's calendar reads it. */
const at = (year: number, month: number, day: number, hour = 12, minute = 0) =>
  new Date(year, month - 1, day, hour, minute).getTime();

const NOW = at(2026, 12, 7, 10, 15);

describe("dayLabel", () => {
  it("names today and yesterday by calendar day, not by 24-hour span", () => {
    expect(dayLabel(at(2026, 12, 7, 0, 5), NOW)).toBe("Aujourd'hui");
    expect(dayLabel(at(2026, 12, 6, 23, 50), at(2026, 12, 7, 0, 10))).toBe("Hier");
    expect(dayLabel(at(2026, 12, 6, 0, 1), NOW)).toBe("Hier");
  });

  it("writes an older day with Intl, capitalized, and the year only when it is another", () => {
    expect(dayLabel(at(2026, 12, 5), NOW)).toBe("Samedi 5 décembre");
    expect(dayLabel(at(2025, 12, 31), NOW)).toBe("Mercredi 31 décembre 2025");
  });

  it("writes the first of the month « 1er », as French does", () => {
    expect(dayLabel(at(2026, 12, 1), NOW)).toBe("Mardi 1er décembre");
  });

  it("finds yesterday across a month's start", () => {
    expect(dayLabel(at(2026, 11, 30, 22), at(2026, 12, 1, 8))).toBe("Hier");
  });
});

describe("timeLabel", () => {
  it("writes the time as the mockup does, without a leading zero", () => {
    expect(timeLabel(at(2026, 12, 7, 9, 42))).toBe("9 h 42");
    expect(timeLabel(at(2026, 12, 7, 17, 5))).toBe("17 h 05");
    expect(timeLabel(at(2026, 12, 7, 0, 0))).toBe("0 h 00");
  });

  it("joins the day and the time", () => {
    expect(whenLabel(at(2026, 12, 7, 9, 42), NOW)).toBe("Aujourd'hui à 9 h 42");
  });
});

describe("groupByDay", () => {
  it("groups items by day, newest day first, each keeping its order", () => {
    const items = [
      { id: "a", ms: at(2026, 12, 7, 9, 42) },
      { id: "b", ms: at(2026, 12, 7, 8, 57) },
      { id: "c", ms: at(2026, 12, 6, 17, 20) },
      { id: "d", ms: at(2026, 12, 6, 11, 3) },
      { id: "e", ms: at(2026, 12, 2, 10, 0) },
    ];
    const groups = groupByDay(items, (i) => i.ms, NOW);
    expect(groups.map((g) => [g.label, g.items.map((i) => i.id)])).toEqual([
      ["Aujourd'hui", ["a", "b"]],
      ["Hier", ["c", "d"]],
      ["Mercredi 2 décembre", ["e"]],
    ]);
    expect(groups.map((g) => g.key)).toEqual(["2026-12-07", "2026-12-06", "2026-12-02"]);
  });

  it("gives no group for no item", () => {
    expect(groupByDay([], () => 0, NOW)).toEqual([]);
  });
});
