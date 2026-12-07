// The time the HUD draws with. The store and every animation read it from
// here, never from `Date.now()` or a frame timestamp, so a demo capture can
// stop it at an exact instant (JAR-133).

/** A source of time, in milliseconds on the core's clock (`EventEnvelope.tsMs`). */
export interface Clock {
  /** The current time, in milliseconds. */
  now(): number;
}
//
// There is no clock for the real core yet on purpose: the machine's
// `performance.now()` has another origin than `tsMs`, and a screen would
// compute meaningless durations from it. The bridge (JAR-137) builds one
// aligned on the core's `tsMs`.

/**
 * The machine's calendar time, `Date.now()`: what the history needs to tell
 * today from yesterday. Never a measure of durations between core events
 * (see above).
 */
export const systemClock: Clock = { now: () => Date.now() };
