// What a past turn shows in the history: its actions, each named by
// the summary the core filled from the tool's template (never the raw
// arguments), and how it ended. Read from the recorded turn only.

import type { Turn } from "../protocol/Turn";
import type { ActionOutcome, TurnEnd } from "../texts";
import { texts } from "../texts";

/** One action of a turn. */
export interface Action {
  /** The call's identifier, unique in the turn. */
  id: string;
  /** The summary, else the tool's label, never its identifier. */
  text: string;
  outcome: ActionOutcome;
}

/** The actions of `turn`, in the order the model asked for them. */
export function actionsOf(turn: Turn): Action[] {
  return turn.toolCalls.map((call) => {
    const result = turn.toolResults.find((r) => r.callId === call.id);
    let outcome: ActionOutcome;
    if (call.decision === "deny" || result?.outcome === "refused") outcome = "refused";
    else if (result === undefined) outcome = "pending";
    else if (result.outcome === "failed") outcome = "notDone";
    else outcome = call.decision === "ask" ? "agreed" : "done";
    return { id: call.id, text: call.summary ?? call.label?.fr ?? call.label?.en ?? texts.history.tool, outcome };
  });
}

/** How `turn` ended when it did not end with its whole answer; `null` when it did. */
export function endOf(turn: Turn): TurnEnd | null {
  switch (turn.status) {
    case "done":
      return null;
    case "interrupted":
      return "interrupted";
    case "failed":
      return "failed";
    case "running":
    case "waiting_permission":
      return "running";
  }
}
