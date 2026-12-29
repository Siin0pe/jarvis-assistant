// The card of the action Jarvis is doing or has just done (JAR-531): what
// was asked, what acts, and what came of it. How it ended is the call's
// receipt (`receipts.ts`), so an action with no receipt is never said done,
// whatever the answer claims.

import type { OwnerName } from "../../tool-owner";
import type { Lang } from "../../protocol/Lang";
import type { PluginId } from "../../protocol/PluginId";
import { receiptsOf } from "../../receipts";
import type { ToolStep, TurnView } from "../../stores/hud";
import type { ActionOutcome } from "../../texts";
import { requestOf } from "../answer/request";

/** What the card shows. */
export interface ActionCardView {
  /** The turn and the call: one action keeps its card from its start to its end. */
  key: string;
  /** What the user asked; `null` when files were sent alone, or for Jarvis's own notice. */
  request: string | null;
  /** The language of the request and of the core's words. */
  lang: Lang;
  /** The plugin or the account that acts. */
  name: OwnerName;
  /** The core's words: the step while it runs, then its receipt. */
  text: string;
  /** How it ended; `null` while it runs. */
  outcome: ActionOutcome | null;
  /** When the card came in, on the core's clock; `null` for one a snapshot holds, drawn in place. */
  openedAtMs: number | null;
}

/**
 * Whether `step` is an action: a change launched with no result yet, or one
 * the core wrote a receipt for. A call a snapshot holds without its result
 * counts, since nothing says whether it changes something.
 */
function isAction({ call, readOnly, result, shownAtMs }: ToolStep): boolean {
  if (result !== null) return result.receipt !== undefined;
  return call !== null && (readOnly === false || shownAtMs === null);
}

/**
 * The last action of `turn`: the one with no result yet, else the last to
 * end. Not the last in the turn's order, where a call refused by a rule
 * comes after the planned ones that ran later.
 */
function lastAction(turn: TurnView): ToolStep | undefined {
  const actions = turn.steps.filter(isAction);
  const endedAt = (step: ToolStep) => step.endedAtMs ?? Number.NEGATIVE_INFINITY;
  return (
    actions.find(({ result }) => result === null) ??
    actions.reduce<ToolStep | undefined>((last, step) => (last && endedAt(last) > endedAt(step) ? last : step), undefined)
  );
}

/**
 * The card of `turn`'s last action, while it runs or with its receipt.
 * `null` with neither (stopped before its result, failed while the model may
 * still correct it), while the user is asked something, and when `nameOf`
 * does not know what acts. An older action never takes its place: its tick
 * would read as this one's.
 */
export function actionCard(turn: TurnView | null, nameOf: (id: PluginId) => OwnerName | null): ActionCardView | null {
  if (turn === null || turn.permission !== null) return null;
  const step = lastAction(turn);
  if (step === undefined || step.pluginId === null) return null;
  const receipt = receiptsOf(turn).find(({ id }) => id === step.id);
  const running = step.result === null && step.readOnly === false && turn.status === "running";
  if (receipt === undefined && !running) return null;
  const name = nameOf(step.pluginId);
  if (name === null) return null;
  // A failure is told at the turn's end only: its card comes in then, unless a snapshot held it.
  const failedLive = receipt?.outcome === "failed" && step.endedAtMs !== null;
  return {
    key: `${turn.id ?? ""}/${step.id}`,
    request: requestOf(turn.input),
    lang: turn.lang,
    name,
    text: receipt?.text ?? step.summary,
    outcome: receipt?.outcome ?? null,
    openedAtMs: failedLive ? turn.endedAtMs : (step.calledAtMs ?? step.endedAtMs),
  };
}
