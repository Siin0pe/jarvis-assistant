// The core's events in the HUD (JAR-137): the store's source in the app.
// The shell sends a snapshot of the core, then the bus's events, over a
// Tauri channel the HUD opens with `subscribe`; the HUD acknowledges each
// message once applied (`feed_ack`), so the shell never sends faster than
// the HUD reads (`src-tauri/src/feed.rs`).

import { Channel, invoke } from "@tauri-apps/api/core";

import type { Clock } from "../clock";
import type { Feed } from "../protocol/Feed";
import type { EventSink, EventSource, SnapshotSink } from "../stores/source";

/** How the HUD opens its feed and acknowledges its messages; tests give a fake. */
export interface FeedTransport {
  /** Opens the feed: each message goes to `onMessage`, in order. */
  subscribe(onMessage: (feed: Feed) => void): Promise<void>;
  /** Tells the shell the last message is applied: the next one can come. */
  ack(): Promise<void>;
}

/** The shell's Tauri commands of the feed (`bridge.rs`). */
export const tauriTransport: FeedTransport = {
  async subscribe(onMessage) {
    const channel = new Channel<Feed>();
    channel.onmessage = onMessage;
    await invoke("subscribe", { channel });
  },
  ack: () => invoke<void>("feed_ack"),
};

/**
 * The time on the core's clock (`tsMs`), read from the machine's between
 * two messages: each message's time sets it, and it never goes back, so a
 * batch of late events does not make an animation jump backwards.
 */
export class CoreClock implements Clock {
  #tsMs = 0;
  #at: number;
  readonly #machine: () => number;

  /** @param machine Monotonic machine time, in milliseconds. */
  constructor(machine: () => number = () => performance.now()) {
    this.#machine = machine;
    this.#at = machine();
  }

  /** The core's clock read `tsMs` now. */
  align(tsMs: number): void {
    if (tsMs <= this.now()) return;
    this.#tsMs = tsMs;
    this.#at = this.#machine();
  }

  now(): number {
    return this.#tsMs + (this.#machine() - this.#at);
  }
}

/** The core's events through the shell, the store's source in the app. */
export class TauriSource implements EventSource {
  readonly #transport: FeedTransport;
  readonly #clock: CoreClock;
  readonly #onError: (message: string) => void;

  /**
   * @param clock Set by each message's time; the store draws with it.
   * @param onError Told when the feed cannot open or a message cannot be acknowledged.
   */
  constructor(clock: CoreClock, onError: (message: string) => void, transport: FeedTransport = tauriTransport) {
    this.#clock = clock;
    this.#onError = onError;
    this.#transport = transport;
  }

  start(sink: EventSink, reload: SnapshotSink): () => void {
    let stopped = false;
    const fail = (e: unknown) => {
      if (!stopped) this.#onError(e instanceof Error ? e.message : String(e));
    };
    // The shell's feed ends when the window closes or the page subscribes
    // again; once stopped here, nothing is applied or acknowledged, so the
    // shell sends nothing more either.
    this.#transport
      .subscribe((feed) => {
        if (stopped) return;
        try {
          if (feed.kind === "snapshot") {
            this.#clock.align(feed.tsMs);
            reload(feed);
          } else {
            // One event the store could not apply does not drop the rest of
            // its batch (JAR-247): each is applied, and the first failure is
            // reported once the batch went through.
            let failure: unknown = null;
            for (const envelope of feed.events) {
              this.#clock.align(envelope.tsMs);
              try {
                sink(envelope);
              } catch (e: unknown) {
                failure ??= e;
              }
            }
            if (failure !== null) fail(failure);
          }
        } catch (e: unknown) {
          // A message the store could not apply is reported, and the feed
          // goes on: without the acknowledgment, the shell would wait for
          // ever.
          fail(e);
        } finally {
          this.#transport.ack().catch(fail);
        }
      })
      .catch(fail);
    return () => {
      stopped = true;
    };
  }
}
