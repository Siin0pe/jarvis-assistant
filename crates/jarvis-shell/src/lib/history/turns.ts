// What a past turn shows in the history: its actions, each named by its
// receipt when it changes something (ADR-0239), else by
// the summary the core filled from the tool's template (never the raw
// arguments), and how it ended. Read from the recorded turn only.

import { language } from "../language.svelte";
import { toolLabel } from "../tool-label";
import type { Lang } from "../protocol/Lang";
import type { Turn } from "../protocol/Turn";
import { outcomeOf } from "../receipts";
import type { ActionOutcome, TurnEnd } from "../texts";
import { texts } from "../texts";

/** One action of a turn. */
export interface Action {
  /** The call's identifier, unique in the turn. */
  id: string;
  /** Its receipt, else the summary, else the tool's label, never its identifier. */
  text: string;
  /** The language of `text`; `undefined` for the HUD's own words, the page's (WCAG 3.1.2). */
  lang: Lang | undefined;
  /** Whether `text` is the core's receipt, for an action that changes something (ADR-0239). */
  receipt: boolean;
  outcome: ActionOutcome;
}

/** The actions of `turn`, in the order the model asked for them. */
export function actionsOf(turn: Turn): Action[] {
  return turn.toolCalls.map((call) => {
    const result = turn.toolResults.find((r) => r.callId === call.id);
    let outcome: ActionOutcome;
    if (call.decision === "deny" || result?.outcome === "refused") outcome = "refused";
    else if (result === undefined) outcome = "pending";
    else if (result.outcome === "done" && call.decision === "ask") outcome = "agreed";
    else outcome = outcomeOf(result);
    const said = result?.receipt ?? call.summary;
    const name =
      said != null ? { text: said, lang: turn.lang } : (toolLabel(call.label, language()) ?? { text: texts.history.tool, lang: undefined });
    return {
      id: call.id,
      ...name,
      receipt: result?.receipt !== undefined,
      outcome,
    };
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
