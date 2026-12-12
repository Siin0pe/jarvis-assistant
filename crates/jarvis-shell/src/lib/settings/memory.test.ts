// The memory section's texts (JAR-153): the date of an item as the mockup
// writes it (« Retenu le 28 novembre »), and the page's count against the
// core's total (« 5 souvenirs affichés sur 38 »).
import { describe, expect, it } from "vitest";
import { countLabel, MEMORY_PAGE_SIZE, rememberedLabel } from "./memory";

/** A local noon, as the machine's calendar reads it. */
const at = (year: number, month: number, day: number) => new Date(year, month - 1, day, 12).getTime();

const NOW = at(2026, 12, 8);

describe("rememberedLabel", () => {
  it("writes the day and the month as the mockup does", () => {
    expect(rememberedLabel(at(2026, 11, 28), NOW)).toBe("Retenu le 28 novembre");
  });

  it("writes the first of the month « 1er », as French does", () => {
    expect(rememberedLabel(at(2026, 11, 1), NOW)).toBe("Retenu le 1er novembre");
  });

  it("names the year only when it is not the current one", () => {
    expect(rememberedLabel(at(2025, 11, 28), NOW)).toBe("Retenu le 28 novembre 2025");
  });
});

describe("countLabel", () => {
  it("writes both numbers, the core's total and the items shown", () => {
    expect(countLabel(5, 38)).toBe("5 souvenirs affichés sur 38");
  });

  it("writes none and one in the singular", () => {
    expect(countLabel(1, 1)).toBe("1 souvenir affiché sur 1");
    expect(countLabel(0, 0)).toBe("0 souvenir affiché sur 0");
  });
});

describe("MEMORY_PAGE_SIZE", () => {
  it("asks for a page the core accepts (1 to 100)", () => {
    expect(MEMORY_PAGE_SIZE).toBeGreaterThanOrEqual(1);
    expect(MEMORY_PAGE_SIZE).toBeLessThanOrEqual(100);
  });
});
