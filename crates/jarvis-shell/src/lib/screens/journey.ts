// The first-launch journey's view logic (JAR-263, ADR-0072): the step before
// and after the one the core names, whether « Suivant » can be offered yet,
// and the discreet line the frame carries while the language model downloads.
// Pure: the screen only renders these.

import type { ModelInstall } from "../protocol/ModelInstall";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { texts } from "../texts";
import { volumeText } from "./onboarding";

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

/** One state of the language model's download, as the rail's line shows it. */
export interface DownloadLine {
  /** The worst of the language model and its vision part. */
  state: "waiting" | "running" | "paused" | "failed" | "ready";
  /** Bytes on disk and bytes to fetch, both parts together. */
  doneBytes: number;
  totalBytes: number;
  /** The share done, 0 to 1; `null` while the total is unknown. */
  share: number | null;
}

/**
 * The language model's download, from `models.state`: its language part and
 * its vision projector, never the listening models or a voice. `null` when
 * the core lists neither, so the rail shows no line.
 */
export function languageDownload(install: ModelInstall | null): DownloadLine | null {
  if (install === null) return null;
  const items = install.items.filter((item) => item.part === "language" || item.part === "vision");
  if (items.length === 0) return null;
  const doneBytes = items.reduce((sum, item) => sum + item.doneBytes, 0);
  const totalBytes = items.reduce((sum, item) => sum + item.totalBytes, 0);
  const state = items.some((item) => item.status.state === "failed")
    ? "failed"
    : items.every((item) => item.status.state === "ready")
      ? "ready"
      : install.phase === "paused"
        ? "paused"
        : items.some((item) => item.status.state === "downloading")
          ? "running"
          : "waiting";
  return { state, doneBytes, totalBytes, share: totalBytes > 0 ? doneBytes / totalBytes : null };
}

/** The figure beside the line: « 7,4 Go sur 11,6 Go », « Prêt », « En pause »… */
export function downloadFigure(line: DownloadLine): string {
  switch (line.state) {
    case "ready":
      return texts.journey.download.ready;
    case "paused":
      return texts.journey.download.paused;
    case "failed":
      return texts.journey.download.failed;
    case "waiting":
      return texts.journey.download.waiting;
    case "running":
      return line.share === null
        ? texts.journey.download.running
        : texts.journey.download.size(volumeText(line.doneBytes), volumeText(line.totalBytes));
  }
}
