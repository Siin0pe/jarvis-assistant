// How a stopped or failed turn says it ended, shared by the waiting layer and
// the reduced window. The full screen's `Answer.svelte` keeps its own copy.

import type { TurnView } from "../../stores/hud";
import { texts } from "../../texts";

/** The ending line of a stopped or failed turn. */
export interface TurnEnding {
  text: string;
  failed: boolean;
}

/** How `turn` ended when it was stopped or failed; `null` for a running or completed turn. */
export function endingOf(turn: TurnView | null): TurnEnding | null {
  if (turn?.status === "interrupted") return { text: texts.answer.interrupted, failed: false };
  if (turn?.status === "failed") return { text: texts.answer.failed, failed: true };
  return null;
}
