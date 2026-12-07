// The orb's state, read from what the core said (ADR-0005): the HUD decides
// nothing, it picks which of the core's states to draw when several hold.
//
// Priority, from the order the core sends (docs/architecture.md, « A turn »;
// `jarvis-core`'s `orchestrator/voice.rs` and `orchestrator/turn.rs`):
// 1. waiting: a permission card is open; the turn waits for the user, even
//    while « Je continue ? » is read aloud, and whatever the listening state.
// 2. thinking, when the turn works: `turn.working` (JAR-115) or a step of
//    tools came after its last text. `speech.state` stays on from a turn's
//    first sound to its last, tools included, so the voice alone cannot say
//    whether Jarvis speaks or works.
// 3. speaking: Jarvis's voice plays. It goes on after `turn.ended` until the
//    last sound (`tts.ended` follows `end_turn`), a pause does not interrupt
//    a turn, and a notice can be said at rest.
// 4. thinking: any other running turn: no text yet, or text not read aloud
//    yet (or never, with the voice off).
// 5. paused, listening (ACTIVE), rest (IDLE, or nothing heard yet).

import type { HudState } from "../stores/hud";

/** Every state the orb draws, in the mockup's order. */
export const ORB_STATES = ["rest", "paused", "listening", "thinking", "speaking", "waiting"] as const;

/** What the orb shows. */
export type OrbState = (typeof ORB_STATES)[number];

/** The state the orb draws for `state`. */
export function orbState(state: HudState): OrbState {
  const turn = state.turn;
  if (turn?.permission) return "waiting";
  const running = turn !== null && (turn.status === "running" || turn.status === "waiting_permission");
  if (running && (turn.working || turn.activity === "work")) return "thinking";
  if (state.speaking.value) return "speaking";
  if (running) return "thinking";
  switch (state.listen?.value) {
    case "paused":
      return "paused";
    case "active":
      return "listening";
    default:
      return "rest";
  }
}
