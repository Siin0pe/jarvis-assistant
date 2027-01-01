// The orb's state, read from what the core said (ADR-0247): the HUD decides
// nothing, it picks which of the core's states to draw when several hold.
//
// Priority, from the order the core sends (docs/architecture.md, « A turn »;
// `jarvis-core`'s `orchestrator/voice.rs` and `orchestrator/turn.rs`):
// 1. waiting: a permission card is open; the turn waits for the user, even
//    while « Je continue ? » is read aloud, and whatever the listening state
//    or failure.
// 2. thinking, when the turn works: `turn.working` or a step of
//    tools came after its last text. `speech.state` stays on from a turn's
//    first sound to its last, tools included but for a card's question
//    (ADR-0251), so the voice alone cannot say whether Jarvis speaks or works.
// 3. speaking: Jarvis's voice plays. It goes on after `turn.ended` until the
//    last sound (`tts.ended` follows `end_turn`), a pause does not interrupt
//    a turn, and a notice can be said at rest.
// 4. thinking: any other running turn: no text yet, or text not read aloud
//    yet (or never, with the voice off).
// 5. down, then waking: the first-launch journey is over and the model
//    failed (`model.health` `down`), or loads (`stopped`, `downloading` or
//    `starting`), so a failure never reads as rest.
// 6. listening (ACTIVE), a microphone being there.
// 7. paused: paused, or no voice to hear the user (`voice.health`
//    `no_device` or `failed`).
// 8. rest (IDLE, or nothing heard yet).

import type { HudState } from "../stores/hud";

/** Every state the orb draws, in the mockup's order. */
export const ORB_STATES = ["rest", "paused", "listening", "thinking", "speaking", "waiting", "waking", "down"] as const;

/** What the orb shows. */
export type OrbState = (typeof ORB_STATES)[number];

/**
 * Whether Jarvis is waking up: the journey is not open, and the model is not
 * loaded yet nor failed. The central core reads it too.
 */
export function waking(state: HudState): boolean {
  if (state.onboarding?.open === true) return false;
  switch (state.model?.state) {
    case "stopped":
    case "downloading":
    case "starting":
      return true;
    default:
      return false;
  }
}

/** Whether the model failed, the journey being closed. */
function modelDown(state: HudState): boolean {
  return state.onboarding?.open !== true && state.model?.state === "down";
}

/** Why Jarvis cannot hear the user at all, or `null`. */
export function deafness(state: HudState): "noDevice" | "failed" | null {
  switch (state.voice?.state) {
    case "no_device":
      return "noDevice";
    case "failed":
      return "failed";
    default:
      return null;
  }
}

/** The state the orb and the central core draw for `state`. */
export function orbState(state: HudState): OrbState {
  const turn = state.turn;
  if (turn?.permission) return "waiting";
  const running = turn !== null && (turn.status === "running" || turn.status === "waiting_permission");
  if (running && (turn.working || turn.activity === "work")) return "thinking";
  if (state.speaking.value) return "speaking";
  if (running) return "thinking";
  if (modelDown(state)) return "down";
  if (waking(state)) return "waking";
  // A window opened by the shortcut hears nothing without a microphone.
  if (state.listen?.value === "active" && deafness(state) !== "noDevice") return "listening";
  if (state.listen?.value === "paused" || deafness(state) !== null) return "paused";
  return "rest";
}
