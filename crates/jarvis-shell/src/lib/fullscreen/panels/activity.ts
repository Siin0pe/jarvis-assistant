// The Activity panel's lines: one for each step of the turn shown, named by
// the tool's label in the settings' language, else as the core named the step
// (`tool.plan`, `tool.call`), with how it stands. Calls of one same tool that
// follow each other are named by what each does, or they would read the same.
// Display only: each state is read from what the core said (ADR-0247).

import type { Lang } from "../../protocol/Lang";
import type { ToolCall } from "../../protocol/ToolCall";
import type { TurnView, ToolStep } from "../../stores/hud";
import { toolLabel } from "../../tool-label";

/**
 * How a step stands, as the panel shows it: `stopped` ran when its turn
 * ended, `skipped` never ran.
 */
export type StepState = "planned" | "waiting" | "running" | "done" | "failed" | "refused" | "stopped" | "skipped";

/** One line of the panel: one step. */
export interface ActivityLine {
  /** The step's call id, the line's key. */
  id: string;
  /** What the step does, from the core's events. */
  label: string;
  /** The language of `label`: the settings' for a tool's label, else the turn's (WCAG 3.1.2). */
  lang: Lang;
  state: StepState;
  /** Its duration in ms, once it ended, from {@link SHOWN_FROM_MS}. */
  durationMs: number | null;
  /** Its progress, `done` of `total`, while it runs and the tool counts. */
  progress: { done: number; total: number } | null;
  /** When the line came in, on the store's clock; `null` for a line drawn in place. */
  shownAtMs: number | null;
  /** When what its right column says last changed; `null` when it never did on screen. */
  changedAtMs: number | null;
}

/** The panel's lines, how many steps come before and after them, and when the panel came in. */
export interface ActivityRows {
  rows: ActivityLine[];
  earlier: number;
  later: number;
  /** When the turn's first step came in; `null` with no step, or for steps drawn in place. */
  shownAtMs: number | null;
}

/**
 * The shortest duration a row shows: the panel writes one decimal of a
 * second, so a step under a tenth would read « 0,0 s ».
 */
export const SHOWN_FROM_MS = 100;

/** At most this many steps, the latest ones, the earlier counted. */
export const STEPS_SHOWN = 5;

/** The steps listed on a low window. */
export const STEPS_SHOWN_LOW = 3;

/**
 * The latest `most` steps of `turn`, and how many are not listed. The lines
 * start at the first step still planned, waiting or running at the latest;
 * the steps past the last line, which may run too, are counted apart.
 */
export function activityRows(turn: TurnView | null, language?: Lang | null, most = STEPS_SHOWN): ActivityRows {
  if (turn === null || turn.steps.length === 0) return { rows: [], earlier: 0, later: 0, shownAtMs: null };
  const open = turn.steps.findIndex((step) => ["planned", "waiting", "running"].includes(stepState(turn, step)));
  const latest = Math.max(0, turn.steps.length - most);
  const earlier = open < 0 ? latest : Math.min(open, latest);
  const rows = turn.steps.slice(earlier, earlier + most).map((step, i) => {
    const shown = line(turn, step, language);
    const summary = repeats(turn, earlier + i) ? callLabel(step) : null;
    return summary === null ? shown : { ...shown, label: summary, lang: turn.lang };
  });
  return { rows, earlier, later: turn.steps.length - earlier - rows.length, shownAtMs: turn.steps[0].shownAtMs };
}

/** Whether the step at `index` calls the same labelled tool as the one before or after it. */
function repeats(turn: TurnView, index: number): boolean {
  const toolAt = (at: number): string | null => {
    const step = turn.steps[at];
    return step?.label === undefined ? null : toolOf(turn, step);
  };
  const tool = toolAt(index);
  return tool !== null && (tool === toolAt(index - 1) || tool === toolAt(index + 1));
}

/** The plugin and tool `step` calls, from its call or its plan; `null` when unknown. */
function toolOf(turn: TurnView, step: ToolStep): string | null {
  const call = step.call ?? plannedCall(turn, step);
  return call === null ? null : `${call.pluginId}\u0000${call.tool}`;
}

function plannedCall(turn: TurnView, step: ToolStep): ToolCall | null {
  for (const plan of [turn.plan, turn.permission?.plan]) {
    const planned = plan?.calls.find((p) => p.call.id === step.id);
    if (planned !== undefined) return planned.call;
  }
  return null;
}

/** `step`'s name: its tool's label in the settings' language, else the core's words in the turn's. */
function named(turn: TurnView, step: ToolStep, language: Lang | null | undefined): Pick<ActivityLine, "label" | "lang"> {
  const label = toolLabel(step.label, language);
  return label === null ? { label: step.summary, lang: turn.lang } : { label: label.text, lang: label.lang };
}

/** What a call of a box does, as the core summed it up; `null` when the core had no summary for it. */
function callLabel(step: ToolStep): string | null {
  return step.call === null || step.call.summary !== null ? step.summary : null;
}

function line(turn: TurnView, step: ToolStep, language: Lang | null | undefined): ActivityLine {
  const durationMs = step.durationMs !== null && step.durationMs >= SHOWN_FROM_MS ? step.durationMs : null;
  const progress =
    step.result === null && step.progress?.progress != null && step.progress.total != null
      ? { done: step.progress.progress, total: step.progress.total }
      : null;
  return {
    id: step.id,
    ...named(turn, step, language),
    state: stepState(turn, step),
    durationMs,
    progress,
    shownAtMs: step.shownAtMs,
    changedAtMs: later(step.shownAtMs, step.endedAtMs),
  };
}

/** The later of two times, `null` standing for none. */
function later(a: number | null, b: number | null): number | null {
  if (a === null) return b;
  return b === null ? a : Math.max(a, b);
}

/** How `step` of `turn` stands, by what the core said. */
export function stepState(turn: TurnView, step: ToolStep): StepState {
  if (step.result !== null) return step.result.outcome;
  if (step.call !== null) return turn.status === "running" ? "running" : "stopped";
  const asked = turn.permission?.plan.calls.find((planned) => planned.call.id === step.id);
  if (asked?.needsValidation) return "waiting";
  return turn.status === "running" || turn.status === "waiting_permission" ? "planned" : "skipped";
}
