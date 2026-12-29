// The main window's screens and how the user and the core move between them.
// Pure: `Navigator` applies these moves, the windows carry them.

import type { HudView } from "../protocol/HudView";
import type { PluginId } from "../protocol/PluginId";

/** The settings' sections, in the mockup's order. */
export const SETTINGS_SECTIONS = [
  "functions",
  "general",
  "display",
  "model",
  "listening",
  "updates",
  "privacy",
] as const;

/** One section of the settings; also the `page` of `ui.show`. */
export type SettingsSection = (typeof SETTINGS_SECTIONS)[number];

/** The `page` of `ui.show` that opens « Confidentialité » on the folders Jarvis
 * may reach, where the switch of a folder's deletion is: the core asks for it
 * when that switch refuses a deletion (`FOLDERS_PAGE` of the core, ADR-0130). */
export const FOLDERS_PAGE = "folders";

/** The section opened when none, or an unknown one, is asked for: the mockup's. */
export const DEFAULT_SECTION: SettingsSection = "model";

/** A screen of the main window. */
export type Screen =
  | { name: "fullscreen" }
  /** `plugin`: the function whose page « Fonctions » opens on; `folders`:
   * « Confidentialité » opens on the folders Jarvis may reach. */
  | { name: "settings"; section: SettingsSection; plugin?: PluginId; folders?: boolean }
  | { name: "history" }
  | { name: "onboarding" };

/** What a request asks of the windows. */
export type Move =
  /** Show this screen in the main window, and the main window. */
  | { kind: "show"; screen: Screen }
  /** Hide the main window and show the orb. */
  | { kind: "reduce" }
  /**
   * Close the settings or the history: back to the full screen or the orb,
   * the one they were opened from.
   */
  | { kind: "back" }
  /** Nothing to do. */
  | { kind: "stay" };

/** The full screen. */
export const FULLSCREEN: Screen = { name: "fullscreen" };

/** The section a `ui.show` page names, or the default one. */
export function section(page: string | null): SettingsSection {
  return SETTINGS_SECTIONS.find((s) => s === page) ?? DEFAULT_SECTION;
}

/**
 * The move a `ui.show` of the core asks for on `screen`. The journey is not
 * left for it: the core ends it through `onboarding.state` (ADR-0072). The
 * full screen asked then (« Ouvrir Jarvis » in the tray) still
 * brings the main window back, on the journey.
 */
export function fromView(screen: Screen, view: HudView): Move {
  if (screen.name === "onboarding") {
    return view.view === "fullscreen" ? { kind: "show", screen } : { kind: "stay" };
  }
  switch (view.view) {
    case "orb":
      return { kind: "reduce" };
    case "fullscreen":
      return { kind: "show", screen: FULLSCREEN };
    case "settings":
      return {
        kind: "show",
        screen:
          view.page === FOLDERS_PAGE
            ? { name: "settings", section: "privacy", folders: true }
            : { name: "settings", section: section(view.page) },
      };
    case "history":
      return { kind: "show", screen: { name: "history" } };
    case "back":
      return closes(screen) ? { kind: "back" } : { kind: "stay" };
    case "widget":
      // A plugin's widget sits in the full screen's slots: the
      // core never asks for one through `ui.show` today.
      return { kind: "stay" };
  }
}

/** Whether `screen` is one a `back` closes: the settings and the history. */
export function closes(screen: Screen): boolean {
  return screen.name === "settings" || screen.name === "history";
}

/**
 * The move a key asks for on `screen`. Escape reduces the full screen and the
 * journey to the orb (the mockup's « Échap pour réduire »), and closes the
 * settings and the history, back to where they were opened from. A reduced
 * journey stays open at the step it shows: bringing the window back returns
 * to it.
 */
export function fromKey(screen: Screen, key: string): Move {
  if (key !== "Escape") return { kind: "stay" };
  switch (screen.name) {
    case "fullscreen":
    case "onboarding":
      return { kind: "reduce" };
    case "settings":
    case "history":
      return { kind: "back" };
  }
}
