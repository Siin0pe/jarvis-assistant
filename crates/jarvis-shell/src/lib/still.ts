// The HUD's « no motion » rule (ENF-07): the system's preference, or the
// core's `reducedMotion` setting, which the settings screen and the model
// both change (JAR-246). Every screen that animates reads it through this
// one function, so the two agree: the docked window, the full screen, the
// answer's words, the approval card and the popups.

import { prefersReducedMotion } from "svelte/motion";

/**
 * Whether the HUD draws no motion: the system asks for less, or the core's
 * `reducedMotion` setting is on. The setting is `null`/`undefined` while the
 * core said nothing, which counts as off (JAR-233).
 */
export function stillMotion(reducedMotion: boolean | null | undefined): boolean {
  return prefersReducedMotion.current || reducedMotion === true;
}
