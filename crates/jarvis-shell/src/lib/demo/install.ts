// The first launch's demo stream (JAR-158): what `models.state` carries on
// a machine that has nothing yet, from the mockup's language model and its
// vision part down to the listening models and the French voice, with the
// pause, a failure, the resumed download and the end when everything is
// ready. Written here because the core's own `first_start` fixture lists
// only the models `models.lock` names today (no language model, JAR-41);
// the screen groups either shape the same way. Dev only.

import type { InstallPhase } from "../protocol/InstallPhase";
import type { Lang } from "../protocol/Lang";
import type { ModelFailure } from "../protocol/ModelFailure";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelItemStatus } from "../protocol/ModelItemStatus";
import type { ModelPart } from "../protocol/ModelPart";

/** The instant the mockup draws: « 8,1 Go sur 13,4 Go », about 3 minutes left. */
export const ONBOARDING_STILL_MS = 1_600;
/** Where the stream ends: every model ready, « Continuer » enabled. */
export const ONBOARDING_END_MS = 5_000;

const GB = 1_000_000_000;

interface Needed {
  id: string;
  part: ModelPart;
  lang: Lang | null;
  total: number;
}

/** The mockup's four rows, with sizes that sum to its 13,4 Go. */
const NEEDED: readonly Needed[] = [
  { id: "qwen3.8-8b", part: "language", lang: null, total: 11_600_000_000 },
  { id: "qwen3.8-8b-vision", part: "vision", lang: null, total: 1_100_000_000 },
  { id: "nemotron-3.5-asr-streaming-1120ms-int8", part: "listening", lang: null, total: 475_276_334 },
  { id: "pocket-tts-fr-estelle", part: "voice", lang: "fr", total: 226_846_855 },
];

type Cell = readonly [ModelItemStatus, number];

const WAITING: ModelItemStatus = { state: "waiting" };
const DOWNLOADING: ModelItemStatus = { state: "downloading" };
const READY: ModelItemStatus = { state: "ready" };

function failed(failure: ModelFailure): ModelItemStatus {
  return { state: "failed", failure };
}

/** The installation in `phase`, one cell per model (its state and bytes on disk). */
function state(phase: InstallPhase, cells: readonly Cell[], remainingMs: number | null): ModelInstall {
  const items: ModelItem[] = NEEDED.map((needed, index) => {
    const [status, done] = cells[index] ?? [WAITING, 0];
    return {
      modelId: needed.id,
      part: needed.part,
      lang: needed.lang,
      status,
      doneBytes: status.state === "ready" ? needed.total : Math.min(done, needed.total),
      totalBytes: needed.total,
    };
  });
  return {
    phase,
    items,
    doneBytes: items.reduce((sum, item) => sum + item.doneBytes, 0),
    totalBytes: items.reduce((sum, item) => sum + item.totalBytes, 0),
    remainingMs,
    error: null,
  };
}

/** Each change of the stream, the mockup's numbers at its still instant. */
const STEPS: readonly { at: number; install: ModelInstall }[] = [
  { at: 0, install: state("checking", [[WAITING, 0], [WAITING, 0], [WAITING, 0], [WAITING, 0]], null) },
  { at: 400, install: state("running", [[DOWNLOADING, 0], [WAITING, 0], [WAITING, 0], [WAITING, 0]], null) },
  { at: 900, install: state("running", [[DOWNLOADING, 4 * GB], [WAITING, 0], [READY, 0], [READY, 0]], 300_000) },
  { at: ONBOARDING_STILL_MS, install: state("running", [[DOWNLOADING, 7_400_000_000], [WAITING, 0], [READY, 0], [READY, 0]], 180_000) },
  { at: 2_200, install: state("paused", [[WAITING, 7_400_000_000], [WAITING, 0], [READY, 0], [READY, 0]], null) },
  { at: 2_600, install: state("running", [[DOWNLOADING, 7_400_000_000], [WAITING, 0], [READY, 0], [READY, 0]], 180_000) },
  {
    at: 3_000,
    install: state(
      "failed",
      [[failed("server"), 7_400_000_000], [WAITING, 0], [READY, 0], [READY, 0]],
      null,
    ),
  },
  { at: 3_400, install: state("running", [[DOWNLOADING, 7_400_000_000], [WAITING, 0], [READY, 0], [READY, 0]], 120_000) },
  { at: 4_200, install: state("running", [[DOWNLOADING, 10_500_000_000], [WAITING, 0], [READY, 0], [READY, 0]], 30_000) },
  { at: ONBOARDING_END_MS, install: state("ready", [[READY, 0], [READY, 0], [READY, 0], [READY, 0]], null) },
];

/** The installation at `ms` of the demo clock: the last change at or before it. */
export function installAt(ms: number): ModelInstall {
  let shown = STEPS[0].install;
  for (const step of STEPS) {
    if (step.at > ms) break;
    shown = step.install;
  }
  return shown;
}
