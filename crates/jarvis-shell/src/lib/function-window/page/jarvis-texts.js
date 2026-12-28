// A function window's words, read from its plugin's Fluent catalogues
// (ADR-0175), which Jarvis serves as the module `texts.js`.
//
// This is the one source; `.github/scripts/plugins-bundle/window-script.mjs`
// copies it into each plugin's window folder, where git ignores the copy, and
// points its import at the copy of Fluent beside it.

import { FluentBundle, FluentResource } from "@fluent/bundle";

/**
 * What formats the message `id` with `args`, and the language it speaks.
 * @typedef {((id: string, args?: Record<string, string | number>) => string)
 *   & { lang: string }} Translate
 */

/**
 * The words of `catalogues`, one Fluent source per language code, in `lang`:
 * English when the plugin has no catalogue for it, and message by message
 * when one is missing or cannot be formatted.
 * @param {Record<string, string>} catalogues
 * @param {string} lang
 * @returns {Translate}
 */
export function translator(catalogues, lang) {
  const wanted = lang.toLowerCase().slice(0, 2);
  const used = Object.hasOwn(catalogues, wanted) ? wanted : "en";
  const bundles = [...new Set([used, "en"])]
    .filter((code) => Object.hasOwn(catalogues, code))
    .map((code) => {
      const bundle = new FluentBundle(code, { useIsolating: false });
      bundle.addResource(new FluentResource(catalogues[code]));
      return bundle;
    });
  /** @type {Translate} */
  const translate = Object.assign(
    (/** @type {string} */ id, /** @type {Record<string, string | number> | undefined} */ args) => {
      for (const bundle of bundles) {
        const pattern = bundle.getMessage(id)?.value;
        if (pattern === undefined || pattern === null) continue;
        /** @type {Error[]} */
        const errors = [];
        const text = bundle.formatPattern(pattern, args, errors);
        if (errors.length === 0) return text;
      }
      return id;
    },
    { lang: used },
  );
  return translate;
}
