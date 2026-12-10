// What the model section shows, read from the core's answers and events
// (JAR-150). Pure: the section only renders these.

import type { CommandError } from "../protocol/CommandError";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { Telemetry } from "../stores/hud";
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
 * The card of `profile`: its kind's title, the profile's own name beside it
 * when it is not the kind's, then the model it runs and the kind's help.
 */
export function profileCard(profile: ModelProfile): ProfileCard {
  // A GGUF file the user brought (JAR-265): its own name, not a kind.
  if (profile.modelPath !== undefined) {
    return {
      value: profile.name,
      title: modelName(profile.model),
      description: texts.model.custom(profile.modelPath),
    };
  }
  const kind = texts.model.kinds[profile.kind];
  return {
    value: profile.name,
    title: profile.name === profile.kind ? kind.title : `${kind.title} (${profile.name})`,
    description: `${modelName(profile.model)}. ${kind.help}`,
  };
}

const gigabytes = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/**
 * « Mémoire graphique utilisée : 14,2 Go sur 24 », from the last
 * `telemetry.tick`; `null` while either value is unknown, so the line is
 * hidden rather than guessed.
 */
export function vramLine(telemetry: Telemetry | null): string | null {
  const used = telemetry?.vramUsedMib;
  const total = telemetry?.vramTotalMib;
  if (used == null || total == null) return null;
  return texts.model.vram(gigabytes.format(used / 1024), gigabytes.format(total / 1024));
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
        text: texts.model.downloading(health.file),
        share: health.totalBytes ? health.doneBytes / health.totalBytes : undefined,
      };
    case "stopped":
      return { kind: "problem", text: texts.model.stopped };
    case "degraded":
      return { kind: "problem", text: texts.model.degraded(health.reason) };
    case "down":
      return { kind: "problem", text: texts.model.down(health.reason) };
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
      return texts.model.refused.other(error.code);
  }
}
