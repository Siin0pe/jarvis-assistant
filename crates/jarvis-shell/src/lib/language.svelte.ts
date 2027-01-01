// The language of every HUD text (ADR-0248): the one the settings name. It is
// a rune, so what reads a text or a formatter redraws when it changes.

import { hudCatalogues, type MessageArgs } from "./i18n";
import type { Lang } from "./protocol/Lang";

/** The language before the first snapshot: the settings' default. */
const DEFAULT_LANGUAGE: Lang = "fr";

let current = $state<Lang>(DEFAULT_LANGUAGE);

/** Shows the HUD, and declares its page (WCAG 3.1.1), in `language`. */
export function setLanguage(language: Lang | null | undefined): void {
  current = language ?? DEFAULT_LANGUAGE;
  document.documentElement.lang = current;
}

/** The language the HUD shows. */
export function language(): Lang {
  return current;
}

/** The message `id` of the catalogues, in the current language. */
export function msg(id: string, args?: MessageArgs): string {
  return hudCatalogues.format(current, id, args);
}

/** The locale dates and numbers are written in (`Intl`), as the catalogue names it. */
export function locale(): string {
  return msg("locale");
}

/** `create` once per locale: an `Intl` formatter is kept, and follows the language. */
function perLocale<T>(create: (tag: string) => T): () => T {
  const made = new Map<string, T>();
  return () => {
    const tag = locale();
    let found = made.get(tag);
    if (found === undefined) {
      found = create(tag);
      made.set(tag, found);
    }
    return found;
  };
}

/** A number formatter of `options` in the current language. */
export function numberFormat(options: Intl.NumberFormatOptions): () => Intl.NumberFormat {
  return perLocale((tag) => new Intl.NumberFormat(tag, options));
}

/** A date formatter of `options` in the current language. */
export function dateFormat(options: Intl.DateTimeFormatOptions): () => Intl.DateTimeFormat {
  return perLocale((tag) => new Intl.DateTimeFormat(tag, options));
}
