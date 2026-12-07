// The HUD's single store: the state of `hud.ts` behind Svelte runes, fed by
// one event source, read by every screen. The same store serves the core
// (JAR-17) and the demo replay (JAR-133).

import type { Clock } from "../clock";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import { apply, initialState, type HudState } from "./hud";
import type { EventSource } from "./source";

/** The state shown, kept from the core's events. */
export class HudStore {
  /** What the HUD shows. Read it; only `receive` changes it. */
  readonly state: HudState = $state(initialState());

  /**
   * @param clock The time screens and animations draw with: the demo stops
   * it for a capture.
   */
  constructor(readonly clock: Clock) {}

  /** Applies one event from the core. */
  receive(envelope: EventEnvelope): void {
    apply(this.state, envelope);
  }

  /** Listens to `source` until the returned function is called. */
  connect(source: EventSource): () => void {
    return source.start((envelope) => this.receive(envelope));
  }
}
