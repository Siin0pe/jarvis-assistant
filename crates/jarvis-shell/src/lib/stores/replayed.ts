// The store's state after a fixture's replay, for tests of the store and
// of the views that read it.
import { loadFixture } from "../demo/fixtures";
import { apply, initialState, type HudState } from "./hud";

/** The state after replaying a fixture up to `atMs` after its first event, or to its end. */
export async function stateAt(name: string, atMs = Infinity): Promise<HudState> {
  const events = await loadFixture(name);
  if (events === null) throw new Error(`no fixture ${name}`);
  const state = initialState();
  for (const e of events) {
    if (e.tsMs - events[0].tsMs <= atMs) apply(state, e);
  }
  return state;
}
