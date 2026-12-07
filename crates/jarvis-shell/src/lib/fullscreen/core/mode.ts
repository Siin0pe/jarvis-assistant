// What the central core shows, read from the store's state: one of the six
// states of the orb (JAR-19) and the text at its centre, both read from
// what the core said (ADR-0005).
import type { HudState } from "../../stores/hud";
import { coreTexts } from "../../texts";
import { activityRows } from "../panels/activity";

/** The core's states, as the orb's. */
export type CoreMode = "rest" | "paused" | "listening" | "thinking" | "speaking" | "waiting";

/** The text at the core's centre: the state in words, and what goes on. */
export interface CoreCenter {
  title: string;
  caption: string;
}

/**
 * The core's state: a card waiting for the user first, then Jarvis's voice,
 * then a turn under way, then the listening state.
 */
export function coreMode(state: HudState): CoreMode {
  const turn = state.turn;
  if (turn?.status === "waiting_permission") return "waiting";
  if (state.speaking.value) return "speaking";
  if (turn?.status === "running") return "thinking";
  if (state.listen?.value === "paused") return "paused";
  if (state.listen?.value === "active") return "listening";
  return "rest";
}

/**
 * The state in words (JAR-184). While Jarvis thinks or speaks for a turn,
 * the caption names the step the core runs, as the Activity panel names it
 * (`tool.call`); else the state's own caption. The first word's latency is
 * no longer shown here: it meant nothing to the user.
 */
export function coreCenter(state: HudState, mode: CoreMode): CoreCenter {
  const phrase = coreTexts[mode];
  const step = mode === "thinking" || mode === "speaking" ? runningStep(state) : null;
  return { title: phrase.title, caption: step ?? phrase.caption };
}

/** The label of the turn's latest step that runs, or `null`. */
function runningStep(state: HudState): string | null {
  const rows = activityRows(state.turn).rows;
  for (let i = rows.length - 1; i >= 0; i--) {
    // A sentence of its own at the centre: its first letter up.
    if (rows[i].state === "running") return rows[i].label.charAt(0).toLocaleUpperCase("fr") + rows[i].label.slice(1);
  }
  return null;
}
