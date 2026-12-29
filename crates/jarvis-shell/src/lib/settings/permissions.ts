// What « Confidentialité » shows and sends of `permission.settings`: the
// folders (ADR-0109), and what every change of the settings shares. Pure:
// the sections only render these. Every change is the whole settings sent back by `permission.update` on the revision the
// core gave; the core checks them and refuses what it would not apply.

import type { CommandError } from "../protocol/CommandError";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import { texts } from "../texts";

/** `settings` with `folder` forbidden too, at the end of the list. */
export function withForbidden(settings: PermissionSettings, folder: string): PermissionSettings {
  return { ...settings, forbiddenFolders: [...settings.forbiddenFolders, folder] };
}

/** `settings` without the forbidden folder at `index`. */
export function withoutForbidden(settings: PermissionSettings, index: number): PermissionSettings {
  return { ...settings, forbiddenFolders: settings.forbiddenFolders.filter((_, i) => i !== index) };
}

/** `settings` with the deletion of a folder that is not empty at `on` (ADR-0130). */
export function withFolderDeletion(settings: PermissionSettings, on: boolean): PermissionSettings {
  return { ...settings, folderDeletion: on };
}

/**
 * The settings once the core accepted `sent`: they are the current ones,
 * one revision on (`PermissionSettings::revision`), so the page shows
 * them without asking again.
 */
export function accepted(sent: PermissionSettings): PermissionSettings {
  return { ...sent, revision: (sent.revision + 1) >>> 0 };
}

/**
 * Why the folder typed in the field is not sent, or `null` to send it: an
 * empty field, or a folder already in the list as typed. Whether the folder
 * exists or is one at all is the core's to say (`invalid_argument`).
 */
export function folderProblem(settings: PermissionSettings, typed: string): string | null {
  const folder = typed.trim();
  if (folder === "") return null;
  return settings.forbiddenFolders.includes(folder) ? texts.permissions.alreadyListed : null;
}

/** Why `permission.update` was refused, for the user. */
export function refusalText(error: CommandError): string {
  switch (error.code) {
    case "conflict":
      // Reached only when the newer settings could not be read again.
      return texts.permissions.refused.stale;
    case "invalid_argument":
      return texts.permissions.refused.invalid;
    default:
      return texts.permissions.refused.other;
  }
}
