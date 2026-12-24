// The « Le modèle » step's view logic (ADR-0072): the catalogue as
// a list, the model the card proposes, the profile recorded, and the GGUF
// file the user brings. Pure: the step only renders these (ADR-0005).

import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { ModelProfileId } from "../protocol/ModelProfileId";
import type { OnboardingState } from "../protocol/OnboardingState";
import { texts } from "../texts";
import { gigabytes } from "./journey/machine";
import { mebibytesText, volumeText } from "./volume";

/** One row of the model list. */
export interface ModelRow {
  /** The value `profile.select` takes. */
  profile: ModelProfileId;
  /** What the user reads first: the model's name, or the file's name for a
   * brought model. */
  title: string;
  /** « Qwen3.5-9B », or the file's name for a brought model. */
  name: string;
  /** Minimum VRAM / RAM line (« Dès 8 Go VRAM »), `null` for a brought file. */
  memory: string | null;
  /** « 11,6 Go », `null` for a file already on the disk. */
  download: string | null;
  /** What the model brings, in one line; `null` for a brought model. */
  strength: string | null;
  /** Why it cannot be chosen, `null` when it can. */
  reason: string | null;
  /** The card's proposed tier. */
  proposed: boolean;
  /** The user's own GGUF file. */
  custom: boolean;
}

/** The tier the card proposes, `null` before the core read the card. */
export function proposedProfile(journey: OnboardingState): ModelProfileId | null {
  return journey.machine?.proposedProfile ?? null;
}

/**
 * The profile the step preselects, as ADR-0072 point 2 asks: the choice
 * recorded in `config.toml` once there is one, the card's proposed tier
 * before (the first start's seeded profile is not a choice). Falls back to
 * the active profile when the card was not read, and to the first model of
 * a catalogue that has no proposal.
 */
export function initialModelChoice(
  journey: OnboardingState,
  active: ModelProfileId | null,
): ModelProfileId | null {
  if (journey.profileChosen && active !== null && active !== "") return active;
  return proposedProfile(journey) ?? active ?? journey.models[0]?.profile ?? null;
}

/** The file's name alone, for a path a picker gave on either system. */
export function fileName(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  return name === "" ? path : name;
}

/**
 * The card's memory as the user reads it (« 8 Go »), `null` when the core
 * found no card or could not read its memory.
 */
export function cardMemory(journey: OnboardingState): string | null {
  const mib = journey.machine?.card?.vramTotalMib ?? null;
  return mib === null ? null : `${gigabytes(mib)} ${texts.telemetry.units.gigabytes}`;
}

/** Why a model cannot be chosen, the card first; `null` when it can. */
function refusalReason(model: CatalogueModel, memory: string | null): string | null {
  if (!model.fits) return texts.journey.modelStep.tooBig(model.cardGib, memory);
  return model.fitsDisk ? null : texts.journey.modelStep.noRoom;
}

/**
 * The row of a model of the catalogue, as the core judged it. A model the
 * card cannot hold says the card it asks for, beside the memory of the
 * user's when the core read it.
 */
export function catalogueRow(
  model: CatalogueModel,
  proposed: ModelProfileId | null,
  memory: string | null = null,
): ModelRow {
  return {
    profile: model.profile,
    title: texts.journey.modelStep.title(model.name, model.strength),
    name: model.name,
    memory: texts.journey.modelStep.memory(model.cardGib),
    download: volumeText(model.downloadBytes),
    strength: texts.journey.modelStep.strengths[model.strength],
    reason: refusalReason(model, memory),
    proposed: model.profile === proposed,
    custom: false,
  };
}

/** The row of a GGUF file the user brought (`profile.add`). */
export function customRow(profile: ModelProfile): ModelRow {
  const name = profile.origin.kind === "brought" ? fileName(profile.origin.modelPath) : profile.model;
  return {
    profile: profile.name,
    title: name,
    name,
    memory: null,
    download: null,
    strength: null,
    reason: null,
    proposed: false,
    custom: true,
  };
}

/** The brought models `profiles` holds, in the manager's order. */
export function customProfiles(profiles: readonly ModelProfile[]): ModelProfile[] {
  return profiles.filter((profile) => profile.origin.kind === "brought");
}

/** The rows of the step: the catalogue, then the user's own file. */
export function modelRows(
  journey: OnboardingState,
  profiles: readonly ModelProfile[],
): ModelRow[] {
  const proposed = proposedProfile(journey);
  const memory = cardMemory(journey);
  const listed: ModelRow[] = journey.models.map((model) => catalogueRow(model, proposed, memory));
  const known = new Set(listed.map((row) => row.profile));
  for (const profile of customProfiles(profiles)) {
    if (!known.has(profile.name)) listed.push(customRow(profile));
  }
  return listed;
}

/**
 * What « Utiliser ton propre modèle » accepts, under the button: one GGUF
 * file, and the largest the card holds once the core has read it.
 */
export function bringHint(journey: OnboardingState): string {
  const max = journey.machine?.broughtModelMaxMib ?? null;
  return texts.journey.modelStep.bringHint(max === null ? null : mebibytesText(max));
}

/**
 * The row shown first, on its own: the card's proposed model, when it fits.
 * `null` when the card was not read, and every row is then listed openly.
 */
export function recommendedRow(rows: readonly ModelRow[]): ModelRow | null {
  return rows.find((row) => row.proposed && row.reason === null) ?? null;
}

/** The rows folded under « Autres modèles »: all but the recommended one. */
export function otherRows(rows: readonly ModelRow[], recommended: ModelRow | null): ModelRow[] {
  return rows.filter((row) => row !== recommended);
}

/**
 * Why `profile.add` (or `profile.list`) did not work, for the user. A path
 * the core refused names the file alone, never the folder.
 */
export function addRefusal(error: CommandError): string {
  switch (error.code) {
    case "not_a_gguf":
      return texts.journey.modelStep.notGguf(fileName(error.path));
    case "split_gguf":
      return texts.journey.modelStep.splitGguf(fileName(error.path));
    case "model_too_large":
      return texts.journey.modelStep.tooLarge(
        fileName(error.path),
        mebibytesText(error.sizeMib, "up"),
        mebibytesText(error.maxMib),
      );
    case "invalid_argument":
      return texts.journey.modelStep.unreadable;
    default:
      return texts.journey.modelStep.refused;
  }
}
