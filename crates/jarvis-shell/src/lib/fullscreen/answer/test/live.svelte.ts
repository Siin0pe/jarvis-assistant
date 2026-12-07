// A HUD state behind Svelte runes, as `HudStore` keeps it, for tests that
// change it after a component mounted.
import { initialState, type HudState } from "../../../stores/hud";

/** A reactive state with no event applied. */
export function liveState(): HudState {
  const state: HudState = $state(initialState());
  return state;
}
