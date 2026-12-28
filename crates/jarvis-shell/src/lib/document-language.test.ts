// A screen reader picks its voice from the page's `lang` (WCAG 3.1.1): it
// is the language of the HUD's own texts, on the one page every window loads.
import { describe, expect, it } from "vitest";
import page from "../../index.html?raw";
import { LOCALE } from "./texts";

// Every system's configuration, so a new one is checked too: a platform's
// `windows` array replaces the common one whole.
const configs = import.meta.glob<{ app?: { windows?: { label: string; url?: string }[] } }>(
  "../../src-tauri/tauri*.conf.json",
  { import: "default", eager: true },
);

describe("the HUD's document", () => {
  it("declares the language of its texts", () => {
    expect(page).toContain(`<html lang="${new Intl.Locale(LOCALE).language}">`);
  });

  it("is the page of both windows", () => {
    const declared = Object.values(configs).flatMap((config) => (config.app?.windows ? [config.app.windows] : []));
    // The common configuration and macOS's, at least.
    expect(declared.length).toBeGreaterThanOrEqual(2);
    for (const windows of declared) {
      expect(windows.map((window) => window.label)).toEqual(["main", "orb"]);
      for (const opened of windows) expect(opened).not.toHaveProperty("url");
    }
  });
});
