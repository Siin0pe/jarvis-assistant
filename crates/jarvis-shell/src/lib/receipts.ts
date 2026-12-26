// The receipts of a turn (ADR-0132): one line per action that changes
// something, worded by the core from what ran, never from the answer. The
// HUD adds only how it ended, read from the result's `outcome`.

import { ANSWER_LINES } from "./fullscreen/answer/size";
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

/** The lines a box of `lines` answer lines gives the receipts, so its words stay in view. */
export function receiptLines(lines: number): number {
  return lines < ANSWER_LINES ? 1 : 2;
}

/**
 * The receipts as a box shows them on `room` lines: all of them when they
 * fit, else the last ones and how many others on the last line, with how many
 * of those were not done: on one line, that count alone. The whole answer's
 * panel and the history show them all.
 */
export function briefReceipts(
  receipts: Receipt[],
  room: number,
): { shown: Receipt[]; others: number; othersNotDone: number } {
  if (receipts.length <= room) return { shown: receipts, others: 0, othersNotDone: 0 };
  const kept = receipts.length - (room - 1);
  const others = receipts.slice(0, kept);
  return {
    shown: receipts.slice(kept),
    others: others.length,
    othersNotDone: others.filter(({ outcome }) => outcome !== "done").length,
  };
}
