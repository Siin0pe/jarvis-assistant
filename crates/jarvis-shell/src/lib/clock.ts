// The time the HUD draws with. The store and every animation read it from
// here, never from `Date.now()` or a frame timestamp, so a demo capture can
// stop it at an exact instant (JAR-133).

/** A source of time, in milliseconds on the core's clock (`EventEnvelope.tsMs`). */
export interface Clock {
  /** The current time, in milliseconds. */
  now(): number;
}

/**
 * The machine's monotonic clock. Until the bridge to the core (JAR-137)
 * aligns it on the core's `tsMs`, it only gives durations.
 */
export const systemClock: Clock = {
  now: () => performance.now(),
};
