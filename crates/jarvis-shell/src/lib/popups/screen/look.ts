// The screen look (`PopupEcran`): what the HUD draws around the area Jarvis
// looked at, as pure functions of the HUD's clock, so the capture bench steps
// them frame by frame. What Jarvis saw and answered comes from the screen
// plugin; the HUD only shows it.

/**
 * The selection's marching ants (`.sel` of `PopupEcran.dc.html`): dashes of
 * 6 px every 12 px, moving 24 px each 1.2 s, linearly, around the area.
 */
export const ANTS = Object.freeze({ dashPx: 12, travelPx: 24, periodMs: 1200 });

/** How far the dashes have moved at `nowMs`, 0 to `ANTS.travelPx`; still with `reducedMotion`. */
export function antsOffsetPx(nowMs: number, reducedMotion: boolean): number {
  if (reducedMotion) return 0;
  const phase = (((nowMs % ANTS.periodMs) + ANTS.periodMs) % ANTS.periodMs) / ANTS.periodMs;
  return phase * ANTS.travelPx;
}
