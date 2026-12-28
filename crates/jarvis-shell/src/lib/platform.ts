// The system the HUD runs on, for the name of its Super key and where its
// icon sits: the page's user agent, since the core's snapshot names no system.
// One reading for every screen, so the settings and the help never name the
// same key differently.

import type { KeySystem } from "./keys";

export type { KeySystem };

/** The system of this browser's user agent; `linux` when there is none (Node). */
export function currentKeySystem(userAgent = typeof navigator === "undefined" ? "" : navigator.userAgent): KeySystem {
  if (/Mac/.test(userAgent)) return "macos";
  if (/Windows/.test(userAgent)) return "windows";
  return "linux";
}
