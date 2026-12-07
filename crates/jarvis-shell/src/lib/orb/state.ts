// The orb's state, read from what the core said (ADR-0005): the HUD decides
// nothing, it picks which of the core's states to draw when several hold.
//
// Priority, from docs/architecture.md (« A turn », « Listening states »):
// 1. waiting: a permission card is open; the turn waits for the user, even
//    while « Je continue ? » is read aloud, and whatever the listening state.
// 2. speaking: Jarvis's voice plays. A pause does not interrupt the turn and
//    a notice can be said at rest, so the voice wins over both.
// 3. thinking: a turn runs with no answer text, or announced `turn.working`
//    (JAR-115). Its text arrives a moment before the voice reads it, and
//    with the voice off it is never read: the turn still thinks then. Once
//    its voice played and stopped, the answer is given: the core ends the
//    voice a few milliseconds before the turn, and the orb goes back to the
//    listening state rather than flash « thinking ». A running turn wins
//    over the listening states: it may run while paused or at rest (a typed
//    request).
// 4. paused, listening (ACTIVE), rest (IDLE, or nothing heard yet).

import type { HudState } from "../stores/hud";

/** Every state the orb draws, in the mockup's order. */
export const ORB_STATES = ["rest", "paused", "listening", "thinking", "speaking", "waiting"] as const;

/** What the orb shows. */
export type OrbState = (typeof ORB_STATES)[number];

/** The state the orb draws for `state`. */
export function orbState(state: HudState): OrbState {
  const turn = state.turn;
  if (turn?.permission) return "waiting";
  if (state.speaking.value) return "speaking";
  if (turn !== null && (turn.status === "running" || turn.status === "waiting_permission")) {
    // The voice changed since the turn started, and is now silent.
    const spoken = state.speaking.sinceMs >= turn.startedAtMs;
    if (turn.text === "" || turn.working || !spoken) return "thinking";
  }
  switch (state.listen?.value) {
    case "paused":
      return "paused";
    case "active":
      return "listening";
    default:
      return "rest";
  }
}
