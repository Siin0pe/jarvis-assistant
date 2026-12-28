// A screen reader picks its voice from the page's `lang` (WCAG 3.1.1): it
// is the language of the HUD's texts, on the one page every window loads.
import { describe, expect, it } from "vitest";
import common from "../../src-tauri/tauri.conf.json";
import macos from "../../src-tauri/tauri.macos.conf.json";
import page from "../../index.html?raw";
import { LOCALE } from "./texts";

describe("the HUD's document", () => {
  it("declares the language of its texts", () => {
    expect(page).toContain(`<html lang="${new Intl.Locale(LOCALE).language}">`);
  });

  it("is the page of both windows", () => {
    for (const { app } of [common, macos]) {
      expect(app.windows.map((window) => window.label)).toEqual(["main", "orb"]);
      for (const opened of app.windows) expect(opened).not.toHaveProperty("url");
    }
  });
});
