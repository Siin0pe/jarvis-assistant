// The reduced window's status bubble (JAR-148): a few words on what Jarvis
// does, read from the core's state as the store kept it. Display only: each
// state comes from an event of the core (`model.health`, `turn.working`,
// `listen.state`, `speech.state`); nothing here decides what Jarvis does.

import type { HudState } from "../stores/hud";

/** What the bubble says: a key of `texts.bubble`. */
export type BubbleKey =
  | "listening"
  | "working"
  | "paused"
  | "modelDownloading"
  | "modelStarting"
  | "modelDegraded"
  | "modelDown";

/** Whether the bubble says something is wrong: drawn as an alert. */
export function isAlert(key: BubbleKey): boolean {
  return key === "modelDown" || key === "modelDegraded";
}

/** What the bubble reads of the state. */
export type BubbleSource = Pick<HudState, "listen" | "model" | "turn" | "speaking">;

/**
 * The bubble for `state`, or `null` at rest, which hides it. A model that
 * cannot answer comes first: nothing else works without it. Then a turn the
 * core works on (`turn.working`); nothing while it answers. Then listening
 * paused or open. While
 * Jarvis speaks the orb beats and the bubble keeps quiet.
 */
export function bubbleOf(state: BubbleSource): BubbleKey | null {
  switch (state.model?.state) {
    case "down":
      return "modelDown";
    case "degraded":
      return "modelDegraded";
    case "starting":
      return "modelStarting";
    case "downloading":
      return "modelDownloading";
    default:
      break;
  }
  // A running turn is worked on or answered: the answer shows and the orb
  // beats, so « Je t'écoute » would be wrong until the turn ends. A card
  // waiting for « oui » or « non » keeps the listening bubble (mockup 02).
  if (state.turn?.status === "running") return state.turn.working ? "working" : null;
  if (state.speaking.value) return null;
  switch (state.listen?.value) {
    case "paused":
      return "paused";
    case "active":
      return "listening";
    default:
      return null;
  }
}
