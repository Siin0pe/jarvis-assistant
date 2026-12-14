// Data leaf: the plugins the installers ship (ADR-0077), and why
// each other folder of `plugins/` is held back. A folder of `plugins/` that
// is in neither list fails the tests: a new plugin is shipped or held by a
// decision, never by omission.
//
// It imports nothing: the staging and the installer check
// (`../plugins-bundle.mjs`) read it, and a test judges it on its own.

/**
 * The folders of `plugins/` the installers ship, on every system the release
 * builds (Windows NSIS, Linux AppImage). Each manifest says whether it starts
 * on (`defaultEnabled`): `reminders`, `websearch` and `system` do, the others wait for
 * the user to turn them on in Réglages, « Fonctions ». The installation folder
 * is guarded first (ADR-0077).
 */
export const SHIPPED = ["reminders", "websearch", "files", "study", "office", "writing", "screen", "system", "mail-templates"];

/**
 * The folders held back, each with its reason: an unfinished plugin stays
 * out until it is decided.
 */
export const HELD = {
  echo: "the test plugin, never shipped (ADR-0060)",
};
