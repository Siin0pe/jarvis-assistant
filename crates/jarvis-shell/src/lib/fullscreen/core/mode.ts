// What the central core shows, read from the store's state: one of the
// states of the orb and the text at its centre, both read from
// what the core said (ADR-0005).
import type { HudState, TurnView } from "../../stores/hud";
import { closedTexts, coreTexts, locale } from "../../texts";
import type { LocalizedText } from "../../localized";
import type { Lang } from "../../protocol/Lang";
import type { VoiceMode } from "../../protocol/VoiceMode";
import { stepState } from "../panels/activity";
import { toolLabel } from "../../tool-label";
import { waking } from "../../orb/state";

/** The core's states, as the orb's. */
export type CoreMode = "rest" | "paused" | "listening" | "thinking" | "speaking" | "waiting" | "waking";

/** The text at the core's centre: the state in words, and what goes on. */
export interface CoreCenter {
  title: string;
  /** None when the title is enough (« Je réfléchis »). */
  caption: string | null;
  /** The language of a caption that names a step; else the HUD's, the page's (WCAG 3.1.2). */
  captionLang?: Lang;
}

/**
 * The core's state: a card waiting for the user first, then Jarvis's voice,
 * then a turn under way, then Jarvis waking up (`waking`), then the
 * listening state.
 */
export function coreMode(state: HudState): CoreMode {
  const turn = state.turn;
  if (turn?.status === "waiting_permission") return "waiting";
  if (state.speaking.value) return "speaking";
  if (turn?.status === "running") return "thinking";
  if (waking(state)) return "waking";
  if (state.listen?.value === "paused") return "paused";
  if (state.listen?.value === "active") return "listening";
  return "rest";
}

/**
 * The state in words. While Jarvis thinks for a turn, or speaks
 * that turn's words, the caption names the step the core runs, as the
 * Activity panel names it (`tool.call`); else the state's own caption.
 */
export function coreCenter(state: HudState, mode: CoreMode): CoreCenter {
  const phrase = phraseOf(state.voiceMode, mode);
  const turn = state.turn;
  const ofTheTurn =
    turn !== null && (mode === "thinking" || (mode === "speaking" && state.speechTurn === turn.id));
  const step = ofTheTurn ? runningStep(turn, state.settings?.language) : null;
  if (step === null) return { title: phrase.title, caption: phrase.caption };
  return { title: phrase.title, caption: step.text, captionLang: step.lang };
}

/**
 * What the core says of `mode`: the voice cannot answer while the
 * microphone is cut, and needs the key in push to talk.
 */
function phraseOf(microphone: VoiceMode | null, mode: CoreMode): CoreCenter {
  if (microphone === null || microphone === "listen") return coreTexts[mode];
  const closed: Partial<Record<CoreMode, CoreCenter>> = closedTexts[microphone];
  return closed[mode] ?? coreTexts[mode];
}

/**
 * The label of `turn`'s latest step that runs, as a sentence, or `null`.
 * Every step is read, not only the panel's last rows; the tool's label names
 * it, and a call with neither label nor summary (the step reads as
 * the tool's id) names nothing.
 */
function runningStep(turn: TurnView, language: Lang | null | undefined): LocalizedText | null {
  for (let i = turn.steps.length - 1; i >= 0; i--) {
    const step = turn.steps[i];
    if (stepState(turn, step) !== "running") continue;
    const label = toolLabel(step.label, language);
    if (label === null && step.summary === step.call?.tool) continue;
    // A sentence of its own at the centre: its first letter up, by code point.
    const [first = "", ...rest] = label?.text ?? step.summary;
    return { text: first.toLocaleUpperCase(locale()) + rest.join(""), lang: label?.lang ?? turn.lang };
  }
  return null;
}
