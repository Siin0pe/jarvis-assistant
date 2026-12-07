// The model's state in the header (JAR-145): nothing while it is ready,
// a line while it starts, downloads, stops or fails. The mockup has no
// place for it: it sits under the tagline, where the eye reads « local ».

import type { ModelHealth } from "../../protocol/ModelHealth";

/** How the line looks: `working` beats, `danger` is red. */
export type ModelTone = "working" | "muted" | "warning" | "danger";

/** What the header says about the model, or `null` when it says nothing. */
export interface ModelLine {
  /** Which text of `texts.model` names the state. */
  state: Exclude<ModelHealth["state"], "ready">;
  tone: ModelTone;
  /** Downloaded share, 0 to 100, when the size is known. */
  percent: number | null;
  /** What the core says is wrong, as it says it. */
  reason: string | null;
}

/**
 * The line for `health`. `null` when the model is ready, or before the core
 * said anything (no state is not a failure).
 */
export function modelLine(health: ModelHealth | null): ModelLine | null {
  if (health === null) return null;
  switch (health.state) {
    case "ready":
      return null;
    case "starting":
      return { state: "starting", tone: "working", percent: null, reason: null };
    case "downloading": {
      const { doneBytes, totalBytes } = health;
      const percent =
        totalBytes === null || totalBytes <= 0 ? null : Math.min(100, Math.floor((doneBytes / totalBytes) * 100));
      return { state: "downloading", tone: "working", percent, reason: null };
    }
    case "stopped":
      return { state: "stopped", tone: "muted", percent: null, reason: null };
    case "degraded":
      return { state: "degraded", tone: "warning", percent: null, reason: health.reason };
    case "down":
      return { state: "down", tone: "danger", percent: null, reason: health.reason };
  }
}
