// Replays a fixture's events at their timestamps, on a clock that the
// screens and animations read too, so `&t=` shows every frame of an instant
// the same way at each run.

import type { Clock } from "../clock";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { CoreStatus } from "../protocol/CoreStatus";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { EventSink, EventSource, SnapshotSink } from "../stores/source";

/** The machine time and timers the replay waits with; tests give fakes. */
export interface Timers {
  /** Monotonic time, in milliseconds. */
  now(): number;
  /** Calls `run` after `ms` milliseconds. */
  setTimeout(run: () => void, ms: number): ReturnType<typeof setTimeout>;
  /** Cancels a call of `setTimeout`. */
  clearTimeout(id: ReturnType<typeof setTimeout>): void;
}

/** The browser's own timers. */
export const browserTimers: Timers = {
  now: () => performance.now(),
  setTimeout: (run, ms) => setTimeout(run, ms),
  clearTimeout: (id) => clearTimeout(id),
};

/**
 * The replay's time, on the fixture's `tsMs` scale: it starts at the first
 * event and runs at `speed`, or stays at `atMs` after it.
 */
export class ReplayClock implements Clock {
  readonly #origin: number;
  readonly #speed: number;
  readonly #frozenAt: number | null;
  readonly #timers: Timers;
  readonly #start: number;

  /**
   * @param origin `tsMs` of the first event.
   * @param atMs Stop the clock this long after `origin`; `null` lets it run.
   * @param speed Replay speed, above 0.
   */
  constructor(origin: number, atMs: number | null, speed: number, timers: Timers = browserTimers) {
    this.#origin = origin;
    this.#frozenAt = atMs;
    this.#speed = speed;
    this.#timers = timers;
    this.#start = timers.now();
  }

  now(): number {
    if (this.#frozenAt !== null) return this.#origin + this.#frozenAt;
    return this.#origin + (this.#timers.now() - this.#start) * this.#speed;
  }

  /** Machine milliseconds until the clock reads `tsMs`; `null` when it is stopped. */
  delayUntil(tsMs: number): number | null {
    if (this.#frozenAt !== null) return null;
    return Math.max(0, (tsMs - this.now()) / this.#speed);
  }
}

/** The demo core's state, written by `cargo test` from `mock::outcomes::status`. */
const outcomes = import.meta.glob<CommandOutcome>("../protocol/fixtures/outcomes/status.json", {
  eager: true,
  import: "default",
});

/** The core's state a replay opens with, as the real core's first snapshot. */
function demoStatus(): CoreStatus {
  const outcome = outcomes["../protocol/fixtures/outcomes/status.json"];
  if (outcome?.status !== "status") throw new Error("no status outcome fixture");
  return outcome.core;
}

/** A stream that writes an answer and says nothing of the voice: its words would wait for it for ever. */
function writesWithoutVoice(events: readonly EventEnvelope[]): boolean {
  const types = new Set(events.map((envelope) => envelope.event.type));
  return types.has("turn.delta") && !types.has("speech.state") && !types.has("speech.sentence");
}

/**
 * Sends a fixture's events when the replay clock reaches their `tsMs`, after
 * the snapshot a real core opens its feed with (settings and shortcuts
 * included). The voice is off in it for a stream that writes without one.
 */
export class ReplaySource implements EventSource {
  readonly #events: readonly EventEnvelope[];
  readonly #clock: ReplayClock;
  readonly #timers: Timers;

  constructor(events: readonly EventEnvelope[], clock: ReplayClock, timers: Timers = browserTimers) {
    this.#events = events;
    this.#clock = clock;
    this.#timers = timers;
  }

  start(sink: EventSink, reload: SnapshotSink = () => {}): () => void {
    let next = 0;
    let timer: ReturnType<typeof setTimeout> | null = null;
    const step = () => {
      timer = null;
      const now = this.#clock.now();
      while (next < this.#events.length && this.#events[next].tsMs <= now) {
        sink(this.#events[next]);
        next += 1;
      }
      if (next >= this.#events.length) return;
      const delay = this.#clock.delayUntil(this.#events[next].tsMs);
      if (delay !== null) timer = this.#timers.setTimeout(step, delay);
    };
    const status = demoStatus();
    reload({
      kind: "snapshot",
      missed: 0,
      seq: 0,
      tsMs: this.#events[0]?.tsMs ?? this.#clock.now(),
      status: writesWithoutVoice(this.#events) ? { ...status, voiceOutput: false } : status,
      session: null,
    });
    step();
    return () => {
      if (timer !== null) this.#timers.clearTimeout(timer);
      timer = null;
      next = this.#events.length;
    };
  }
}
