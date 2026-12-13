// What the model section shows, read from the core's answers and events.
// Pure: the section only renders these.

import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelProfile } from "../protocol/ModelProfile";
import { vramText } from "../screens/model-step";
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
 * The card of `profile`. A profile of the catalogue shows as the journey's
 * model step shows it: the model's name, what it is for, its download and its
 * video memory, so no internal id reaches the user (ADR-0087). A profile
 * written by hand in `config.toml` shows its kind's title, with its own name
 * beside it when that is not the kind's, then the kind's help.
 */
export function profileCard(profile: ModelProfile, catalogue: readonly CatalogueModel[] = []): ProfileCard {
  // A GGUF file the user brought: its own name, not a kind.
  if (profile.modelPath !== undefined) {
    return {
      value: profile.name,
      title: modelName(profile.model),
      description: texts.model.custom,
    };
  }
  const model = catalogue.find((known) => known.profile === profile.name);
  if (model !== undefined) {
    const step = texts.journey.modelStep;
    return {
      value: profile.name,
      title: model.name,
      description: `${step.strengths[model.strength]} ${step.download(volumeText(model.downloadBytes))} · ${step.vram(vramText(model.vramMib))}`,
    };
  }
  const kind = texts.model.kinds[profile.kind];
  return {
    value: profile.name,
    title: profile.name === profile.kind ? kind.title : `${kind.title} (${profile.name})`,
    description: kind.help,
  };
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
