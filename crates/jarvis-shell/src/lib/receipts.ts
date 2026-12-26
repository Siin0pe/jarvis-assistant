// The receipts of a turn (ADR-0132): one line per action that changes
// something, worded by the core from what ran, never from the answer. The
// HUD adds only how it ended, read from the result's `outcome`.

import type { ToolResult } from "./protocol/ToolResult";
import type { ToolStep, TurnView } from "./stores/hud";
import type { ActionOutcome } from "./texts";

/** One action's receipt. */
export interface Receipt {
  /** The call's id. */
  id: string;
  /** The core's words: what was done, else the step that was not. */
  text: string;
  outcome: ActionOutcome;
}

/** How a call ended, as its result says. */
export function outcomeOf(result: ToolResult): ActionOutcome {
  switch (result.outcome) {
    case "done":
      return "done";
    case "failed":
      return "failed";
    case "refused":
      return "refused";
  }
}

/** Whether `step` failed and `later`, the same tool on the same object, then did it. */
function corrects(later: ToolStep, step: ToolStep): boolean {
  const { call, summary, label } = step;
  // A summary that names no object (the tool's label or its name) may be of
  // another action: both stay.
  const named = call !== null && summary !== call.tool && summary !== label?.fr && summary !== label?.en;
  return (
    named &&
    later.result?.outcome === "done" &&
    later.call?.pluginId === call.pluginId &&
    later.call.tool === call.tool &&
    later.summary === summary
  );
}

/**
 * The receipts of `turn`, in the order of its steps; none for a step that
 * changes nothing. A failure shows once the turn ended, since the model may
 * correct its own mistake and call again, and not at all when it did: the
 * action went well. The history keeps both.
 */
export function receiptsOf(turn: TurnView | null): Receipt[] {
  if (turn === null) return [];
  const { steps } = turn;
  const going = turn.status === "running" || turn.status === "waiting_permission";
  return steps.flatMap((step, i) => {
    const { id, result } = step;
    if (result?.receipt === undefined) return [];
    const outcome = outcomeOf(result);
    if (outcome === "failed" && (going || steps.slice(i + 1).some((later) => corrects(later, step)))) return [];
    return [{ id, text: result.receipt, outcome }];
  });
}

/** The lines the answer's box gives the receipts, so its words stay in view. */
export const RECEIPT_LINES = 2;

/**
 * The receipts as the answer's box shows them: all of them on
 * `RECEIPT_LINES`, else the last one and how many others, with how many of
 * those were not done. The whole answer's panel and the history show them all.
 */
export function briefReceipts(receipts: Receipt[]): { shown: Receipt[]; others: number; othersNotDone: number } {
  if (receipts.length <= RECEIPT_LINES) return { shown: receipts, others: 0, othersNotDone: 0 };
  const others = receipts.slice(0, 1 - RECEIPT_LINES);
  return {
    shown: receipts.slice(1 - RECEIPT_LINES),
    others: others.length,
    othersNotDone: others.filter(({ outcome }) => outcome !== "done").length,
  };
}
