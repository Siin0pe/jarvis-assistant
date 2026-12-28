// The HUD's Fluent catalogues and language list (ADR-0175). One catalogue
// per language and per domain, `texts/<domain>/texts/<lang>.ftl`, parsed by
// `@fluent/bundle`; English is required and is the fallback when a message is
// missing or cannot be formatted.

import { FluentBundle, FluentResource } from "@fluent/bundle";
import type { Lang } from "./protocol/Lang";
import languages from "./protocol/fixtures/languages.json";

/** The languages Jarvis offers, from the protocol's single declaration (`Lang`). */
export const LANGUAGES: readonly Lang[] = languages as Lang[];

/** The longest catalogue file accepted, in bytes (ADR-0175). */
export const CATALOGUE_MAX_BYTES = 32 * 1024;

/** The language every catalogue set has, and the fallback of a missing message. */
export const FALLBACK_LANGUAGE: Lang = "en";

/** Values a catalogue message receives. */
export type MessageArgs = Record<string, string | number>;

/** One component's catalogues in each language. */
export interface Catalogues {
  /** Formats `key` in `language`, falling back to English. */
  format(language: Lang, key: string, args?: MessageArgs): string;
  /** Whether `key` exists in `language` or in the English fallback. */
  has(language: Lang, key: string): boolean;
  /** The languages that have a catalogue. */
  readonly languages: readonly Lang[];
}

function parseBundle(code: string, sources: readonly string[]): FluentBundle {
  if (!/^[a-z]{2}$/.test(code)) {
    throw new Error(`catalogue language ${JSON.stringify(code)} is not a two-letter code`);
  }
  const bundle = new FluentBundle([code], { useIsolating: false });
  for (const source of sources) {
    if (new TextEncoder().encode(source).length > CATALOGUE_MAX_BYTES) {
      throw new Error(`catalogue ${code} is over ${CATALOGUE_MAX_BYTES} bytes`);
    }
    // `@fluent/bundle` skips a malformed message silently when it parses the
    // resource; the CI check (`check-i18n.mjs`) refuses it, and at runtime the
    // message is missing, so the English fallback serves it.
    const errors = bundle.addResource(new FluentResource(source));
    if (errors.length > 0) {
      throw new Error(`catalogue ${code} repeats a message`);
    }
  }
  return bundle;
}

/** Loads a component's catalogues from its Fluent sources, one or several files by language code. */
export function loadCatalogues(sources: Readonly<Record<string, string | readonly string[]>>): Catalogues {
  if (!Object.hasOwn(sources, FALLBACK_LANGUAGE)) {
    throw new Error(`catalogue ${FALLBACK_LANGUAGE} is required`);
  }
  const bundles = new Map<string, FluentBundle>();
  for (const [code, source] of Object.entries(sources)) {
    bundles.set(code, parseBundle(code, typeof source === "string" ? [source] : source));
  }
  const candidates = (language: Lang): readonly Lang[] =>
    language === FALLBACK_LANGUAGE ? [language] : [language, FALLBACK_LANGUAGE];
  return {
    languages: Object.freeze([...bundles.keys()] as Lang[]),
    has(language, key) {
      return candidates(language).some((code) => bundles.get(code)?.getMessage(key)?.value != null);
    },
    format(language, key, args) {
      let found = false;
      for (const code of candidates(language)) {
        const bundle = bundles.get(code);
        if (bundle === undefined) continue;
        const message = bundle.getMessage(key);
        const pattern = message?.value;
        if (pattern == null) continue;
        found = true;
        const errors: Error[] = [];
        const text = bundle.formatPattern(pattern, args ?? null, errors);
        if (errors.length === 0) return text;
      }
      throw new Error(found ? `message ${key} cannot be formatted` : `missing message ${key}`);
    },
  };
}

const catalogueFiles = import.meta.glob<string>("./texts/*/texts/*.ftl", {
  query: "?raw",
  import: "default",
  eager: true,
});

/** The files of each language, by the code in their name. */
function byLanguage(files: Readonly<Record<string, string>>): Record<string, string[]> {
  const found: Record<string, string[]> = {};
  for (const [path, source] of Object.entries(files)) {
    const code = path.slice(path.lastIndexOf("/") + 1, -".ftl".length);
    (found[code] ??= []).push(source);
  }
  return found;
}

/** The HUD's catalogues, read from `texts/<domain>/texts/<lang>.ftl`. */
export const hudCatalogues: Catalogues = loadCatalogues(byLanguage(catalogueFiles));
