// A text the core or a manifest gives in each language (`Localized`,
// ADR-0248): the HUD only picks the language, English when it is absent.

import type { Lang } from "./protocol/Lang";
import type { Localized } from "./protocol/Localized";

/** A text and the language it is written in, which its element declares (WCAG 3.1.2). */
export interface LocalizedText {
  text: string;
  lang: Lang;
}

/** `text` in `language`, with the language of what was found. */
export function localizedIn(text: Localized, language: string | null | undefined): LocalizedText {
  const lang = (language ?? "en") as Lang;
  const found = text[lang];
  return found === undefined ? { text: text.en, lang: "en" } : { text: found, lang };
}

/** `text` in `language`. */
export function localized(text: Localized, language: string | null | undefined): string {
  return localizedIn(text, language).text;
}
