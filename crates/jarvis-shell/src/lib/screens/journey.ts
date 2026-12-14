// The first-launch journey's view logic (ADR-0072): the step before
// and after the one the core names, whether « Suivant » can be offered yet,
// and the download bar the frame carries while models download.
// Pure: the screen only renders these.

import type { ModelInstall } from "../protocol/ModelInstall";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { texts } from "../texts";
import { progressText, progressValue, remainingText } from "./onboarding";

/** Where the current step sits in the core's list; -1 when the list lacks it. */
export function stepPosition(journey: OnboardingState): number {
  return journey.steps.indexOf(journey.step);
}

/** The step before the current one, `null` on the first. */
export function previousStep(journey: OnboardingState): OnboardingStep | null {
  const at = stepPosition(journey);
  return at > 0 ? (journey.steps[at - 1] ?? null) : null;
}

/** The step after the current one, `null` on the last. */
export function nextStep(journey: OnboardingState): OnboardingStep | null {
  const at = stepPosition(journey);
  return at < 0 ? null : (journey.steps[at + 1] ?? null);
}

/**
 * Whether the HUD may offer « Suivant » from the current step. It knows one
 * of the core's conditions: the download step is left once every model is
 * ready. The others (a profile written in `config.toml`, a relaunch's end)
 * the core decides; the frame shows the refusal it answers with.
 */
export function mayGoNext(journey: OnboardingState, install: ModelInstall | null): boolean {
  if (nextStep(journey) === null) return false;
  if (journey.step === "download") return install?.phase === "ready";
  return true;
}

/**
 * Whether the HUD may offer « Terminer » from the current step. A relaunched
 * journey ends from any step, whatever `models.state` says (ADR-0072 point 6):
 * its models are already installed. A first run ends from its last step,
 * once every model is ready.
 */
export function mayFinish(journey: OnboardingState, install: ModelInstall | null): boolean {
  if (journey.relaunched) return true;
  if (nextStep(journey) !== null) return false;
  return install?.phase === "ready";
}

/** The journey's download bar: every model the install fetches, as the rail shows it. */
export interface DownloadBar {
  /** Running moves the bar; paused and failed keep it still. */
  state: "running" | "paused" | "failed";
  /** The share done, 0 to 1; `undefined` while the total is unknown. */
  share: number | undefined;
  /** « 61 % », `null` while the total is unknown. */
  percent: string | null;
  /** « 7,4 Go sur 11,6 Go », `null` while the total is unknown. */
  size: string | null;
  /** The time left the core estimates, or why the bar stands still. */
  status: string | null;
}

/**
 * The download under way, from `models.state`: the language model, the
 * voices and the listening models together, the core's bytes and time left.
 * `null` while nothing is fetched (being read, or every model in), so the
 * rail shows no bar.
 */
export function downloadBar(install: ModelInstall | null): DownloadBar | null {
  if (install === null) return null;
  const { phase } = install;
  if (phase !== "running" && phase !== "paused" && phase !== "failed") return null;
  if (install.items.every((item) => item.status.state === "ready")) return null;
  const share = progressValue(install);
  const status =
    phase === "running"
      ? remainingText(install)
      : phase === "paused"
        ? texts.journey.download.paused
        : texts.journey.download.failed;
  return {
    state: phase,
    share,
    percent: share === undefined ? null : texts.journey.download.percent(Math.floor(share * 100)),
    size: progressText(install),
    status,
  };
}
