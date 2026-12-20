// What the model section shows, read from the core's answers and events.
// Pure: the section only renders these.

import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelProfile } from "../protocol/ModelProfile";
import { volumeText } from "../screens/volume";
import { texts } from "../texts";

/** One card of the model choice. */
export interface ProfileCard {
  /** The profile's name, sent back by `profile.select`. */
  value: string;
  title: string;
  description: string;
}

/** The file name of a model without its `.gguf` extension. */
function modelName(file: string): string {
  return file.replace(/\.gguf$/i, "");
}

/**
 * The card of `profile`, by its `origin`. A profile of the catalogue shows as
 * the journey's model step shows it: its title, what it is for, the model's
 * name and its download, so no internal id reaches the user (ADR-0087). A
 * brought GGUF file shows its own file name. A profile written by hand in
 * `config.toml` shows the name the user gave it and its model file name.
 */
export function profileCard(profile: ModelProfile, catalogue: readonly CatalogueModel[] = []): ProfileCard {
  switch (profile.origin.kind) {
    case "brought":
      return {
        value: profile.name,
        title: modelName(profile.model),
        description: texts.model.custom,
      };
    case "catalogue": {
      const model = catalogue.find((known) => known.profile === profile.name);
      if (model !== undefined) {
        const step = texts.journey.modelStep;
        return {
          value: profile.name,
          title: step.title(model.name, model.strength),
          description: `${step.strengths[model.strength]} ${step.detail(step.memory(model.cardGib), volumeText(model.downloadBytes))}`,
        };
      }
      return {
        value: profile.name,
        title: modelName(profile.model),
        description: texts.model.local,
      };
    }
    case "manual":
      return {
        value: profile.name,
        title: profile.name,
        description: modelName(profile.model),
      };
  }
}

/** The model server's state while it is not simply running. */
export type ModelStatus =
  | { kind: "progress"; text: string; share?: number }
  | { kind: "problem"; text: string };

/** What the section says of the model server: nothing while it runs. */
export function modelStatus(health: ModelHealth | null): ModelStatus | null {
  if (health === null) return null;
  switch (health.state) {
    case "ready":
      return null;
    case "starting":
      return { kind: "progress", text: texts.model.restarting };
    case "downloading":
      return {
        kind: "progress",
        text: texts.model.downloading,
        share: health.totalBytes ? health.doneBytes / health.totalBytes : undefined,
      };
    case "stopped":
      return { kind: "problem", text: texts.model.stopped };
    case "degraded":
      return { kind: "problem", text: texts.model.degraded };
    case "down":
      return { kind: "problem", text: texts.model.down };
  }
}

/**
 * Why `profile.select` was refused, for the user. The core refuses a second
 * switch while one runs with `invalid_argument` (`ProfileManager::select`).
 */
export function refusalText(error: CommandError): string {
  switch (error.code) {
    case "invalid_argument":
      return texts.model.refused.busy;
    case "unknown_profile":
      return texts.model.refused.unknown(error.profile);
    default:
      return texts.model.refused.other;
  }
}
