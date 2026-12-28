// The HUD's Fluent catalogues: format messages and arguments, fall back to
// English, and refuse a missing or oversized catalogue.
import { describe, expect, it } from "vitest";
import { CATALOGUE_MAX_BYTES, LANGUAGES, loadCatalogues } from "./i18n";

describe("the HUD's catalogues", () => {
  it("takes the language list from the protocol's declaration", () => {
    expect(LANGUAGES).toEqual(["fr", "en"]);
  });

  it("formats messages, arguments and plurals", () => {
    const catalogues = loadCatalogues({
      en: "greeting = Hello, { $name }! { $count ->\n    [one] One message.\n   *[other] { $count } messages.\n}",
      fr: "greeting = Bonjour, { $name } ! { $count ->\n    [one] Un message.\n   *[other] { $count } messages.\n}",
    });
    expect(catalogues.format("fr", "greeting", { name: "Ada", count: 2 })).toBe("Bonjour, Ada ! 2 messages.");
    expect(catalogues.format("en", "greeting", { name: "Ada", count: 1 })).toBe("Hello, Ada! One message.");
    expect(catalogues.has("fr", "greeting")).toBe(true);
    expect(catalogues.languages).toEqual(["en", "fr"]);
  });

  it("falls back to English when a language lacks the message", () => {
    const catalogues = loadCatalogues({
      en: "hello = Hello\nsame = Yes",
      fr: "same = Oui",
    });
    expect(catalogues.format("fr", "hello")).toBe("Hello");
    expect(catalogues.format("fr", "same")).toBe("Oui");
    expect(catalogues.has("fr", "hello")).toBe(true);
    expect(catalogues.has("fr", "absent")).toBe(false);
    expect(() => catalogues.format("fr", "absent")).toThrow("missing message absent");
  });

  it("falls back to English when a translation cannot be formatted", () => {
    const catalogues = loadCatalogues({
      en: "hi = Hello { $name }",
      fr: "hi = Bonjour { $name } { $other }",
    });
    expect(catalogues.format("fr", "hi", { name: "Ada" })).toBe("Hello Ada");
  });

  it("treats a malformed message as missing and falls back to English", () => {
    const catalogues = loadCatalogues({
      en: "hi = Hello",
      fr: "hi = Bonjour { $name",
    });
    expect(catalogues.format("fr", "hi")).toBe("Hello");
  });

  it("refuses a catalogue set without English, a repeated message or an oversized source", () => {
    expect(() => loadCatalogues({ fr: "hi = Bonjour" })).toThrow("catalogue en is required");
    expect(() => loadCatalogues({ en: "hi = Hello\nhi = Hi" })).toThrow("repeats a message");
    expect(() => loadCatalogues({ en: "hi = " + "a".repeat(CATALOGUE_MAX_BYTES) })).toThrow("over");
  });
});
