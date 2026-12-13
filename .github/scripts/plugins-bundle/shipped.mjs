// Data leaf: the plugins the installers ship (ADR-0077), and why
// each other folder of `plugins/` is held back. A folder of `plugins/` that
// is in neither list fails the tests: a new plugin is shipped or held by a
// decision, never by omission.
//
// It imports nothing: the staging and the installer check
// (`../plugins-bundle.mjs`) read it, and a test judges it on its own.

/**
 * The folders of `plugins/` the installers ship, on every system the release
 * builds (Windows NSIS, Linux AppImage), from JAR-296: the two plugins on by
 * default, and `files`, off by default, which the recipe on a clean machine
 * turns on in Réglages, « Fonctions ». The installation folder is guarded
 * first (ADR-0077).
 */
export const SHIPPED = ["reminders", "websearch", "files"];

/**
 * The folders held back, each with its reason (JAR-296): an unfinished
 * plugin stays out until it is decided.
 */
export const HELD = {
  agenda: "to decide: not yet tried on an installed build against a real CalDAV server",
  echo: "the test plugin, never shipped (ADR-0060)",
  mail: "to decide: its account is entered in the plugin's settings, and it is not yet tried on an installed build",
  office: "to decide: its HUD surface is a follow-up, and it drives Office through COM, on Windows only",
  screen: "to decide: the model chooses the zone and a look asks no card",
  study: "to decide: not yet tried on an installed build",
  writing: "to decide: it reads the clipboard and types into the focused application",
};
