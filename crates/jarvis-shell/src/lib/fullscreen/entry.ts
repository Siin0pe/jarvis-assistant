// The full screen's entry, played once when it opens, in the
// mockup's order and timings (`Main.dc.html`): the core boots, then the
// links to the panels draw, then the panels slide in on the `up` curve.
// Afterwards only the rings move. Pure functions of the time since the
// screen opened, read on the store's clock, so a demo stopped at `&t=`
// shows the same instant of the entry at every run.

/** A cubic Bézier timing curve, as CSS writes it: `cubic-bezier(x1, y1, x2, y2)`. */
export type Curve = readonly [number, number, number, number];

/** The mockup's `up` curve (`--ease-out`), for the core's boot and the panels. */
export const UP: Curve = [0.2, 0.7, 0.2, 1];

/** CSS's `ease-out`, for the links (`--ease-fade`). */
export const EASE_OUT: Curve = [0, 0, 0.58, 1];

/** One part of the entry: when it starts and how long it lasts, in ms. */
interface Part {
  delayMs: number;
  durationMs: number;
  curve: Curve;
}

/**
 * The mockup's parts: `.boot`, `.draw`, `.fromL` and `.fromR`, with the
 * motion tokens' curves and the durations that still have tokens
 * (`tokens.css`, checked by the tests).
 * The panels take 0.4 s, not the mockup's 0.7 s (JAR-574).
 */
export const ENTRY = {
  core: { delayMs: 0, durationMs: 1_200, curve: UP },
  links: { delayMs: 900, durationMs: 800, curve: EASE_OUT },
  left: { delayMs: 1_200, durationMs: 400, curve: UP },
  right: { delayMs: 1_400, durationMs: 400, curve: UP },
} as const satisfies Record<string, Part>;

/** When the last part ends: past it, nothing of the entry moves. */
export const ENTRY_MS = Math.max(...Object.values(ENTRY).map((p) => p.delayMs + p.durationMs));

/** How far each part has come, 0 to 1, eased by its curve. */
export type EntryFrame = Record<keyof typeof ENTRY, number>;

/** The entry `elapsedMs` after the screen opened. */
export function entryAt(elapsedMs: number): EntryFrame {
  const at = (part: Part) => ease(part.curve, (elapsedMs - part.delayMs) / part.durationMs);
  return { core: at(ENTRY.core), links: at(ENTRY.links), left: at(ENTRY.left), right: at(ENTRY.right) };
}

/** The entry ended, as reduced motion shows it from the start. */
export const ENTERED: EntryFrame = entryAt(ENTRY_MS);

/**
 * The curve's progress at `x`, the share of the time gone (clamped to 0
 * and 1): the `y` of the point whose `x` it is, found by bisection on the
 * curve's parameter, which `x` grows with for every curve whose control
 * points lie between 0 and 1.
 */
export function ease([x1, y1, x2, y2]: Curve, x: number): number {
  if (!(x > 0)) return 0;
  if (x >= 1) return 1;
  const bezier = (a: number, b: number, t: number) => 3 * a * (1 - t) ** 2 * t + 3 * b * (1 - t) * t ** 2 + t ** 3;
  let lo = 0;
  let hi = 1;
  // 30 halvings: the parameter to 1e-9, far below a pixel.
  for (let i = 0; i < 30; i++) {
    const mid = (lo + hi) / 2;
    if (bezier(x1, x2, mid) < x) lo = mid;
    else hi = mid;
  }
  return bezier(y1, y2, (lo + hi) / 2);
}
