// The model's state in the header (JAR-145): nothing while it is ready,
// a line while it starts, downloads, stops or fails. The mockup has no
// place for it: it sits under the clock, small, and the top left corner
// keeps only its actions (JAR-239).

import type { ModelHealth } from "../../protocol/ModelHealth";
import { texts } from "../../texts";

/** How the line looks: `working` is the accent, `danger` is red. */
export type ModelTone = "working" | "muted" | "warning" | "danger";

/** What the header says about the model, or `null` when it says nothing. */
export interface ModelLine {
  /** Which text of `texts.modelState` names the state. */
  state: Exclude<ModelHealth["state"], "ready">;
  tone: ModelTone;
  /** Downloaded share, 0 to 100, when the size is known. */
  percent: number | null;
  /** What to do, when the user can do something: only for `down`. */
  hint: string | null;
}

/** How each state that is not `ready` looks. */
const TONE: Record<ModelLine["state"], ModelTone> = {
  starting: "working",
  downloading: "working",
  stopped: "muted",
  degraded: "warning",
  down: "danger",
};

/**
 * The line for `health`. `null` when the model is ready, or before the core
 * said anything (no state is not a failure).
 */
export function modelLine(health: ModelHealth | null): ModelLine | null {
  if (health === null || health.state === "ready") return null;
  const percent =
    health.state === "downloading" && health.totalBytes !== null && health.totalBytes > 0
      ? Math.min(100, Math.floor((health.doneBytes / health.totalBytes) * 100))
      : null;
  const hint = health.state === "down" ? texts.modelState.downHint : null;
  return { state: health.state, tone: TONE[health.state], percent, hint };
}
