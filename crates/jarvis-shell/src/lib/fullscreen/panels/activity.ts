// The Activity panel's rows: one per step of the turn shown,
// named by the tool's label in the settings' language, else as the
// core named the step (`tool.plan`, `tool.call`), with how it stands.
// Display only: each state is read from what the core said (ADR-0005).

import type { Lang } from "../../protocol/Lang";
import type { TurnView, ToolStep } from "../../stores/hud";
import { toolLabel } from "../../tool-label";

/**
 * How a step stands, as the panel shows it: `stopped` ran when its turn
 * ended, `skipped` never ran.
 */
export type StepState = "planned" | "waiting" | "running" | "done" | "failed" | "refused" | "stopped" | "skipped";

/** One row of the panel. */
export interface ActivityRow {
  /** The call's id, the row's key. */
  id: string;
  /** What the step does, from the core's events. */
  label: string;
  state: StepState;
  /** Its duration in ms, once it ended, from {@link SHOWN_FROM_MS}. */
  durationMs: number | null;
  /** Its progress, `done` of `total`, while it runs and the tool counts. */
  progress: { done: number; total: number } | null;
}

/**
 * The shortest duration a row shows: the panel writes one decimal of a
 * second, so a step under a tenth would read « 0,0 s ».
 */
export const SHOWN_FROM_MS = 100;

/** At most this many rows: the latest ones, the earlier counted. */
export const ROWS_SHOWN = 6;

/** The rows of `turn`, the latest {@link ROWS_SHOWN}, and how many came before. */
export function activityRows(
  turn: TurnView | null,
  language?: Lang | null,
): { rows: ActivityRow[]; earlier: number } {
  if (turn === null) return { rows: [], earlier: 0 };
  const earlier = Math.max(0, turn.steps.length - ROWS_SHOWN);
  return { rows: turn.steps.slice(earlier).map((step) => row(turn, step, language)), earlier };
}

function row(turn: TurnView, step: ToolStep, language: Lang | null | undefined): ActivityRow {
  const durationMs = step.durationMs !== null && step.durationMs >= SHOWN_FROM_MS ? step.durationMs : null;
  const progress =
    step.result === null && step.progress?.progress != null && step.progress.total != null
      ? { done: step.progress.progress, total: step.progress.total }
      : null;
  const label = toolLabel(step.label, language) ?? step.summary;
  return { id: step.id, label, state: stepState(turn, step), durationMs, progress };
}

/** How `step` of `turn` stands, by what the core said. */
export function stepState(turn: TurnView, step: ToolStep): StepState {
  if (step.result !== null) return step.result.outcome;
  if (step.call !== null) return turn.status === "running" ? "running" : "stopped";
  const asked = turn.permission?.plan.calls.find((planned) => planned.call.id === step.id);
  if (asked?.needsValidation) return "waiting";
  return turn.status === "running" || turn.status === "waiting_permission" ? "planned" : "skipped";
}
