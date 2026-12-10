// The system the HUD runs on, for the name of its Super key (JAR-143,
// JAR-228): the page's user agent, since the core's snapshot names no
// system yet (proposal on JAR-284). One reading for every screen, so the
// settings and the help never name the same key differently.

import { texts } from "./texts";

/** The system the HUD runs on, for the name of its Super key. */
export type KeySystem = keyof typeof texts.keys.superKey;

/** The system of this browser's user agent; `linux` when there is none (Node). */
export function currentKeySystem(userAgent = typeof navigator === "undefined" ? "" : navigator.userAgent): KeySystem {
  if (/Mac/.test(userAgent)) return "macos";
  if (/Windows/.test(userAgent)) return "windows";
  return "linux";
}
