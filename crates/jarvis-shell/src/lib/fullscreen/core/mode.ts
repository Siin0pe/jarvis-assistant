// What the central core shows, read from the store's state: one of the six
// states of the orb (JAR-19) and the text at its centre. The latency is
// the core's own measure (`turn.first_word`), never computed here.
import type { HudState } from "../../stores/hud";
import { coreTexts } from "../../texts";

/** The core's states, as the orb's. */
export type CoreMode = "rest" | "paused" | "listening" | "thinking" | "speaking" | "waiting";

/** The text at the core's centre. */
export type CoreCenter =
  | { kind: "latency"; seconds: string }
  | { kind: "phrase"; title: string; caption: string };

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

const seconds = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });

/**
 * During a turn, the first word's latency once the core measured it; else
 * a sentence that says the state. Jarvis speaking another turn's words
 * (« répète », a spoken notice) shows no latency: the core measured none.
 */
export function coreCenter(state: HudState, mode: CoreMode): CoreCenter {
  const turn = state.turn;
  const firstWordMs = turn?.firstWordMs ?? null;
  const ofTheTurn =
    (mode === "thinking" && turn?.status === "running") ||
    (mode === "speaking" && turn !== null && state.speechTurn === turn.id);
  if (ofTheTurn && firstWordMs !== null) {
    return { kind: "latency", seconds: seconds.format(firstWordMs / 1_000) };
  }
  return { kind: "phrase", ...coreTexts[mode] };
}
