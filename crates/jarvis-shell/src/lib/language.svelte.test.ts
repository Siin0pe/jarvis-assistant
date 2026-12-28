// @vitest-environment happy-dom
// The HUD's language is the settings' one: texts, numbers, dates, key names
// and the page's `lang` follow it, without a restart.
import { flushSync } from "svelte";
import { afterEach, describe, expect, it } from "vitest";
import { timeLabel } from "./history/days";
import { keyLabels } from "./keys";
import { setLanguage } from "./language.svelte";
import { volumeText } from "./screens/volume";
import { texts } from "./texts";

afterEach(() => setLanguage(null));

describe("the HUD's language", () => {
  it("changes every text, number, time and key name at once", () => {
    const shown = () => [
      texts.nav.back,
      texts.quoted("a"),
      texts.notices.dismiss("b"),
      texts.updates.currentVersion("1.0"),
      volumeText(8_100_000_000),
      timeLabel(new Date(2026, 11, 7, 9, 42).getTime()),
      ...keyLabels("Control+Shift+Space", "windows"),
      document.documentElement.lang,
    ];
    setLanguage("fr");
    expect(shown()).toEqual(["Revenir à Jarvis", "« a »", "Fermer : b", "Version 1.0", "8,1 Go", "9 h 42", "Ctrl", "Maj", "Espace", "fr"]);
    setLanguage("en");
    expect(shown()).toEqual(["Back to Jarvis", "“a”", "Close: b", "Version 1.0", "8.1 GB", "9:42", "Ctrl", "Shift", "Space", "en"]);
  });

  it("redraws what read a text when it changes", () => {
    const seen: string[] = [];
    const stop = $effect.root(() => {
      $effect(() => {
        seen.push(texts.nav.help);
      });
    });
    flushSync();
    setLanguage("en");
    flushSync();
    stop();
    expect(seen).toEqual(["Aide", "Help"]);
  });
});
