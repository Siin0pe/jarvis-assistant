import { describe, expect, it } from "vitest";
import { localized } from "./localized";

describe("localized", () => {
  const name = { en: "Reminders", fr: "Rappels" };

  it("picks the language asked for", () => {
    expect(localized(name, "fr")).toBe("Rappels");
  });

  it("falls back to English for a language the text lacks, or none", () => {
    expect(localized({ en: "Reminders" }, "fr")).toBe("Reminders");
    expect(localized(name, undefined)).toBe("Reminders");
  });
});
