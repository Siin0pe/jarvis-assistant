// What the central core shows, read from the store's state: the orb's state
// (`orbState`, so both draw one colour) and the text at its centre, both read
// from what the core said (ADR-0247).
import type { HudState, TurnView } from "../../stores/hud";
import { closedTexts, coreTexts, deafTexts, locale } from "../../texts";
import type { LocalizedText } from "../../localized";
import type { Lang } from "../../protocol/Lang";
import { stepState } from "../panels/activity";
import { toolLabel } from "../../tool-label";
import { deafness, orbState, type OrbState } from "../../orb/state";

/** The core's states, the orb's. */
export type CoreMode = OrbState;

/** The text at the core's centre: the state in words, and what goes on. */
export interface CoreCenter {
  title: string;
  /** None when the title is enough. */
  caption: string | null;
  /** The language of a caption that names a step; else the HUD's, the page's (WCAG 3.1.2). */
  captionLang?: Lang;
}

export const coreMode: (state: HudState) => CoreMode = orbState;

/**
 * The state in words. While Jarvis thinks for a turn, or speaks
 * that turn's words, the caption names the step the core runs, as the
 * Activity panel names it (`tool.call`); else, while Jarvis thinks with that
 * panel beside the core (`activityShown`), it points to it.
 */
export function coreCenter(state: HudState, mode: CoreMode, activityShown = false): CoreCenter {
  const phrase = phraseOf(state, mode);
  const turn = state.turn;
  const ofTheTurn =
    turn !== null && (mode === "thinking" || (mode === "speaking" && state.speechTurn === turn.id));
  const step = ofTheTurn ? runningStep(turn, state.settings?.language) : null;
  if (step !== null) return { title: phrase.title, caption: step.text, captionLang: step.lang };
  const caption = mode === "thinking" && activityShown ? coreTexts.thinking.activity : phrase.caption;
  return { title: phrase.title, caption };
}

/** What the core says of `mode`, true to what Jarvis can hear and do. */
function phraseOf(state: HudState, mode: CoreMode): CoreCenter {
  const deaf = deafness(state);
  const microphone = state.voiceMode ?? "listen";
  switch (mode) {
    case "waiting": {
      const title = coreTexts.waiting.title;
      if (deaf !== null || microphone === "muted") return { title, caption: coreTexts.waiting.onCard };
      // The core says whether a spoken « oui » is taken (ADR-0251).
      if (state.turn?.permission?.spokenYes === false) {
        return { title, caption: microphone === "ptt" ? closedTexts.ptt.waiting.noOnly : coreTexts.waiting.noOnly };
      }
      return microphone === "ptt" ? closedTexts.ptt.waiting : coreTexts.waiting;
    }
    case "speaking":
      if (deaf !== null || microphone === "muted") return { title: coreTexts.speaking.title, caption: null };
      return microphone === "ptt" ? closedTexts.ptt.speaking : coreTexts.speaking;
    case "waking":
      return { title: coreTexts.waking.title, caption: loadingCaption(state) };
    case "paused":
    case "rest": {
      if (deaf !== null) return deafTexts[deaf];
      if (microphone === "listen") return coreTexts[mode];
      return closedTexts[microphone][mode];
    }
    default:
      return coreTexts[mode];
  }
}

/**
 * The model starts, or downloads: its percentage from `model.health`, else
 * from the language models while one of them downloads (`models.state`).
 * None while their installation is paused or failed: nothing starts.
 */
function loadingCaption(state: HudState): string | null {
  const health = state.model;
  if (health?.state === "downloading") {
    return health.totalBytes ? coreTexts.waking.downloading(percent(health.doneBytes, health.totalBytes)) : coreTexts.waking.downloadingUnknown;
  }
  const install = state.models;
  const missing = install?.items.filter((item) => item.part === "language" && item.status.state !== "ready") ?? [];
  if (health?.state !== "starting" && missing.length > 0) {
    if (install?.phase === "paused" || install?.phase === "failed") return null;
    if (missing.some((item) => item.status.state === "failed")) return null;
    // Waiting behind another model, its share would stay at 0 %.
    const downloading = missing.some((item) => item.status.state === "downloading");
    const total = missing.reduce((sum, item) => sum + item.totalBytes, 0);
    const done = missing.reduce((sum, item) => sum + item.doneBytes, 0);
    if (install?.phase === "running" && downloading && total > 0) return coreTexts.waking.downloading(percent(done, total));
  }
  return coreTexts.waking.caption;
}

function percent(done: number, total: number): number {
  return Math.min(100, Math.floor((done * 100) / total));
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
