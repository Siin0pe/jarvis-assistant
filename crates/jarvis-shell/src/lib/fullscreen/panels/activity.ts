// The Activity panel's rows: the steps of the turn shown, named by the
// tool's label in the settings' language, else as the core named the step
// (`tool.plan`, `tool.call`), with how they stand. Calls of one same tool
// that follow each other share one box: the tool's name, then one line per
// call, which grows with each call. Display only: each state is read from
// what the core said (ADR-0247).

import type { Lang } from "../../protocol/Lang";
import type { ToolCall } from "../../protocol/ToolCall";
import type { TurnView, ToolStep } from "../../stores/hud";
import { toolLabel } from "../../tool-label";

/**
 * How a step stands, as the panel shows it: `stopped` ran when its turn
 * ended, `skipped` never ran.
 */
export type StepState = "planned" | "waiting" | "running" | "done" | "failed" | "refused" | "stopped" | "skipped";

/** One line of the panel: a box's head, or one call inside a box. */
export interface ActivityLine {
  /** The first call's id, the line's key: a box keeps it as it grows. */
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

/** One box of the panel: a step, or the calls of one tool in a row. */
export interface ActivityRow extends ActivityLine {
  /** The box's calls, the latest {@link STEPS_SHOWN}; empty for a box of one call. */
  steps: ActivityLine[];
  /** How many of the box's calls came before its lines. */
  earlier: number;
}

/** The panel's boxes, how many steps came before them, and when the panel came in. */
export interface ActivityRows {
  rows: ActivityRow[];
  earlier: number;
  /** When the turn's first step came in; `null` with no step, or for steps drawn in place. */
  shownAtMs: number | null;
}

/**
 * The shortest duration a row shows: the panel writes one decimal of a
 * second, so a step under a tenth would read « 0,0 s ».
 */
export const SHOWN_FROM_MS = 100;

/** At most this many lines, boxes' heads and calls together: the latest ones, the earlier counted. */
export const ROWS_SHOWN = 6;

/** The calls one box lists: the panel's lines but its head and the line that counts the earlier calls. */
export const STEPS_SHOWN = ROWS_SHOWN - 2;

/** The boxes of `turn` that fit in {@link ROWS_SHOWN} lines, the latest, and how many steps came before. */
export function activityRows(turn: TurnView | null, language?: Lang | null): ActivityRows {
  if (turn === null || turn.steps.length === 0) return { rows: [], earlier: 0, shownAtMs: null };
  const boxes = groups(turn).map((steps) => box(turn, steps, language));
  let lines = 0;
  let first = boxes.length;
  // The latest box always shows; an earlier one, whole, while it fits.
  while (first > 0) {
    const next = linesOf(boxes[first - 1].row);
    if (first < boxes.length && lines + next > ROWS_SHOWN) break;
    lines += next;
    first -= 1;
  }
  const earlier = boxes.slice(0, first).reduce((count, b) => count + b.count, 0);
  return { rows: boxes.slice(first).map((b) => b.row), earlier, shownAtMs: turn.steps[0].shownAtMs };
}

/** The lines a box takes: its head, its calls, and the line that counts the earlier ones. */
function linesOf(row: ActivityRow): number {
  return 1 + row.steps.length + (row.earlier > 0 ? 1 : 0);
}

/** The turn's steps, those of one same tool that follow each other together. */
function groups(turn: TurnView): ToolStep[][] {
  const out: ToolStep[][] = [];
  let lastTool: string | null = null;
  for (const step of turn.steps) {
    const tool = step.label === undefined ? null : toolOf(turn, step);
    const last = out.at(-1);
    if (last !== undefined && tool !== null && tool === lastTool) last.push(step);
    else out.push([step]);
    lastTool = tool;
  }
  return out;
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

function box(turn: TurnView, steps: ToolStep[], language: Lang | null | undefined): { row: ActivityRow; count: number } {
  const [first] = steps;
  const lines = steps.map((step) => line(turn, step, language));
  if (steps.length === 1) return { row: { ...lines[0], steps: [], earlier: 0 }, count: 1 };
  // The box's lines come in with its second call: the first was its head until then.
  const listedFrom = steps[1].shownAtMs;
  const listed = lines.map((l, i) => {
    const summary = callLabel(steps[i]);
    return {
      ...l,
      ...(summary === null ? null : { label: summary, lang: turn.lang }),
      shownAtMs: later(l.shownAtMs, listedFrom),
    };
  });
  const state = boxState(lines.map((l) => l.state));
  const durations = lines.map((l) => l.durationMs ?? 0).reduce((a, b) => a + b, 0);
  const shown = listed.slice(-STEPS_SHOWN);
  return {
    row: {
      id: first.id,
      ...named(turn, first, language),
      state,
      durationMs: state === "done" && durations >= SHOWN_FROM_MS ? durations : null,
      progress: null,
      shownAtMs: first.shownAtMs,
      changedAtMs: lines.map((l) => l.changedAtMs).reduce(later, null),
      steps: shown,
      earlier: listed.length - shown.length,
    },
    count: steps.length,
  };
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

/**
 * How a box stands: waiting while one call waits for « oui », running while
 * one runs or is still to come, else as its calls ended, a failure first.
 */
export function boxState(states: StepState[]): StepState {
  if (states.includes("waiting")) return "waiting";
  if (states.every((s) => s === "planned")) return "planned";
  if (states.some((s) => s === "running" || s === "planned")) return "running";
  if (states.every((s) => s === states[0])) return states[0];
  if (states.includes("failed")) return "failed";
  if (states.includes("done")) return "done";
  return states.includes("stopped") ? "stopped" : "skipped";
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
