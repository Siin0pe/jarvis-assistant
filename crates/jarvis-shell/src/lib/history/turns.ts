// What a past turn shows in the history (JAR-156): its actions, each named by
// the summary the core filled from the tool's template (never the raw
// arguments), and how it ended. Read from the recorded turn only.

import type { Turn } from "../protocol/Turn";
import type { ActionOutcome, TurnEnd } from "../texts";
import { texts } from "../texts";

/** One action of a turn. */
export interface Action {
  /** The call's identifier, unique in the turn. */
  id: string;
  /** The summary, or the tool's name when its plugin gave no template. */
  text: string;
  outcome: ActionOutcome;
}

/** The actions of `turn`, in the order the model asked for them. */
export function actionsOf(turn: Turn): Action[] {
  return turn.toolCalls.map((call) => {
    const result = turn.toolResults.find((r) => r.callId === call.id);
    let outcome: ActionOutcome;
    if (call.decision === "deny") outcome = "refused";
    else if (result === undefined) outcome = "pending";
    // An error result is a failure or a refusal on the card: the decision
    // stays `ask` either way, so both read « non effectué ».
    else if (result.isError) outcome = "notDone";
    else outcome = call.decision === "ask" ? "agreed" : "done";
    return { id: call.id, text: call.summary ?? texts.history.tool(call.tool), outcome };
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
