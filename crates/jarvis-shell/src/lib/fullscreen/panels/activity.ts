// The Activity panel's rows (JAR-144): one per step of the turn shown,
// named as the core named it (`tool.plan`, `tool.call`), with how it stands.
// Display only: each state is read from what the core said (ADR-0005).

import type { TurnView, ToolStep } from "../../stores/hud";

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
  /** Its duration in ms, once it ended. */
  durationMs: number | null;
  /** Its progress, `done` of `total`, while it runs and the tool counts. */
  progress: { done: number; total: number } | null;
}

/** At most this many rows: the latest ones, the earlier counted. */
export const ROWS_SHOWN = 6;

/** The rows of `turn`, the latest {@link ROWS_SHOWN}, and how many came before. */
export function activityRows(turn: TurnView | null): { rows: ActivityRow[]; earlier: number } {
  if (turn === null) return { rows: [], earlier: 0 };
  const rows = turn.steps.map((step) => row(turn, step));
  const earlier = Math.max(0, rows.length - ROWS_SHOWN);
  return { rows: rows.slice(earlier), earlier };
}

function row(turn: TurnView, step: ToolStep): ActivityRow {
  const durationMs =
    step.startedAtMs !== null && step.endedAtMs !== null ? Math.max(0, step.endedAtMs - step.startedAtMs) : null;
  const progress =
    step.result === null && step.progress?.progress != null && step.progress.total != null
      ? { done: step.progress.progress, total: step.progress.total }
      : null;
  return { id: step.id, label: step.summary, state: state(turn, step), durationMs, progress };
}

function state(turn: TurnView, step: ToolStep): StepState {
  if (step.refused) return "refused";
  if (step.result !== null) return step.result.isError ? "failed" : "done";
  if (step.call !== null) return turn.status === "running" ? "running" : "stopped";
  const asked = turn.permission?.plan.calls.find((planned) => planned.call.id === step.id);
  if (asked?.needsValidation) return "waiting";
  return turn.status === "running" || turn.status === "waiting_permission" ? "planned" : "skipped";
}

const SECONDS = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/** A duration as the mockup writes it: « 0,4 s ». */
export function seconds(ms: number): string {
  return `${SECONDS.format(ms / 1_000)} s`;
}
