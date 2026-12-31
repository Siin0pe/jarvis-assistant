// Data leaf: the plugins the installers ship (ADR-0077), those offered to
// install afterwards (ADR-0138), why each other folder of `plugins/` is held
// back, and the versions withdrawn. A folder of `plugins/` in none of the
// three lists fails the tests: a new plugin is shipped, offered or held by a
// decision, never by omission.
//
// It imports nothing: the staging and the installer check
// (`../plugins-bundle.mjs`) and the signed list (`../plugins-release.mjs`)
// read it, and a test judges it on its own.

/**
 * The folders of `plugins/` the installers ship, on every system the release
 * builds (Windows NSIS, Linux AppImage). Each manifest says whether it starts
 * on (`defaultEnabled`): `reminders`, `websearch`, `system` and `music` do, the others wait for
 * the user to turn them on in Réglages, « Fonctions ». The installation folder
 * is guarded first (ADR-0077).
 */
export const SHIPPED = ["reminders", "websearch", "files", "mail", "study", "office", "writing", "screen", "system", "mail-templates", "notes", "music", "weather", "outlook", "google"];

/**
 * The folders of `plugins/` the signed list offers without the installers
 * shipping them.
 */
export const OFFERED = [];

/**
 * The versions the signed list withdraws, as `{ id, version }`. A version
 * once withdrawn stays in the list even if removed from here.
 */
export const WITHDRAWN = [];

/**
 * The folders held back, each with its reason: an unfinished plugin stays
 * out until it is decided.
 */
export const HELD = {
  echo: "the test plugin, never shipped (ADR-0060)",
};
