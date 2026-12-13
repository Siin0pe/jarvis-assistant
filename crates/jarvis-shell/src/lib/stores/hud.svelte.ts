// The HUD's single store: the state of `hud.ts` behind Svelte runes, fed by
// one event source, read by every screen. The same store serves the core
// and the demo replay.

import type { Clock } from "../clock";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { apply, initialState, type HudState } from "./hud";
import { reload } from "./snapshot";
import type { EventSource, Snapshot } from "./source";

/** The state shown, kept from the core's events. */
export class HudStore {
  /** What the HUD shows. Read it; only `receive` changes it. */
  readonly state: HudState = $state(initialState());

  /**
   * @param clock The time screens and animations draw with: the demo stops
   * it for a capture.
   */
  /** Who hears each event after it is applied: the plugins' windows. */
  readonly #listeners = new Set<(envelope: EventEnvelope) => void>();

  constructor(readonly clock: Clock) {}

  /** Applies one event from the core, then tells the listeners. */
  receive(envelope: EventEnvelope): void {
    apply(this.state, envelope);
    for (const listener of this.#listeners) listener(envelope);
  }

  /** Hears every event from now on, until the returned function is called. */
  listen(listener: (envelope: EventEnvelope) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }

  /** Rebuilds the state from a snapshot of the core. */
  reload(snapshot: Snapshot): void {
    reload(this.state, snapshot);
  }

  /**
   * Listens to `source` until the returned function is called. Its `seq`
   * starts a new count: a stream that starts again at 1 (a replay, a core
   * that restarted) is applied, not taken for repeats of the last one.
   */
  connect(source: EventSource): () => void {
    this.state.seq = null;
    return source.start(
      (envelope) => this.receive(envelope),
      (snapshot) => this.reload(snapshot),
    );
  }
}
