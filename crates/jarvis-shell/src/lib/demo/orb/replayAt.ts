// The orb's demo pages (JAR-146): a fixture replayed into a store up to the
// instant that shows its state, on a clock that may keep running so the orb
// still moves. Dev only.

import { HudStore } from "../../stores/hud.svelte";
import { loadFixture } from "../fixtures";
import { ReplayClock } from "../replay";

/**
 * A store holding the events of `name` up to `stateAtMs` after its first
 * one. Its clock starts at that first event and runs, or stays at `clockAtMs`
 * after it when given (a capture).
 *
 * @throws When no fixture has that name, or it is empty.
 */
export async function replayAt(name: string, stateAtMs: number, clockAtMs: number | null): Promise<HudStore> {
  const events = await loadFixture(name);
  if (events === null || events.length === 0) throw new Error(`no demo stream named ${name}`);
  const origin = events[0].tsMs;
  const store = new HudStore(new ReplayClock(origin, clockAtMs, 1));
  for (const e of events) {
    if (e.tsMs - origin <= stateAtMs) store.receive(e);
  }
  return store;
}
