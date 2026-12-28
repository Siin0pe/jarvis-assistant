// A text the core or a manifest gives in each language (`Localized`,
// ADR-0175): the HUD only picks the language, English when it is absent.

import type { Lang } from "./protocol/Lang";
import type { Localized } from "./protocol/Localized";

/** `text` in `language`. */
export function localized(text: Localized, language: string | null | undefined): string {
  return text[(language ?? "en") as Lang] ?? text.en;
}
