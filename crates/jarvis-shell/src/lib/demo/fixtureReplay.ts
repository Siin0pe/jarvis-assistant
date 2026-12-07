// A fixture replayed into a new store: what `?demo=<fixture>` and the demo
// pages built on a fixture (`nav`, `fullscreen`) share.

import type { EventEnvelope } from "../protocol/EventEnvelope";
import { HudStore } from "../stores/hud.svelte";
import { loadFixture } from "./fixtures";
import type { DemoParams } from "./params";
import { ReplayClock, ReplaySource } from "./replay";

/** A fixture being replayed, and what stops it. */
export interface Replay {
  /** The store it feeds. */
  store: HudStore;
  /** Stops the replay. */
  stop: () => void;
  /** The fixture's events. */
  events: EventEnvelope[];
}

/**
 * Replays the fixture `name` into a new store, on a clock set by `params`;
 * `null` when no fixture has that name.
 *
 * @throws When the fixture is empty.
 */
export async function replayFixture(name: string, params: Pick<DemoParams, "atMs" | "speed">): Promise<Replay | null> {
  const events = await loadFixture(name);
  if (events === null) return null;
  if (events.length === 0) throw new Error(`demo ${name} has no event`);
  const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
  const store = new HudStore(clock);
  return { store, stop: store.connect(new ReplaySource(events, clock)), events };
}
