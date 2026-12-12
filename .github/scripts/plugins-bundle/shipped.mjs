// Data leaf: the plugins the installers ship (JAR-296, ADR-0077), and why
// each other folder of `plugins/` is held back. A folder of `plugins/` that
// is in neither list fails the tests: a new plugin is shipped or held by a
// decision, never by omission.
//
// It imports nothing: the staging and the installer check
// (`../plugins-bundle.mjs`) read it, and a test judges it on its own
// (JAR-288, the `squares` model).

/**
 * The folders of `plugins/` the installers ship, on every system the release
 * builds (Windows NSIS, Linux AppImage). PROPOSED in JAR-296, to be confirmed
 * by the human: the two plugins on by default, and `files`, off by default,
 * which the recipe on a clean machine (JAR-270) turns on in Réglages,
 * « Fonctions ». The installation folder is guarded first (ADR-0077).
 */
export const SHIPPED = ["reminders", "websearch", "files"];

/**
 * The folders held back, each with its reason. PROPOSED in JAR-296: the
 * ticket leaves the unfinished plugins to the human's decision.
 */
export const HELD = {
  echo: "the test plugin, never shipped (ADR-0060)",
  office: "to decide (JAR-296): its HUD surface is a follow-up, and it drives Office through COM, on Windows only",
  screen: "to decide (JAR-296): the model chooses the zone today and a look asks no card (JAR-25)",
  study: "to decide (JAR-296): not yet tried on an installed build",
  writing: "to decide (JAR-296): it reads the clipboard and types into the focused application",
};
