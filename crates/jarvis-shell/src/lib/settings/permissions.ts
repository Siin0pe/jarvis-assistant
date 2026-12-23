// What « Fonctions » and « Confidentialité » show and send of
// `permission.settings`: the rules on one value, under their tool, and the
// folders (ADR-0109). Pure: the sections only render these. Every change
// is the whole settings sent back by `permission.update` on the revision the
// core gave; the core checks them and refuses what it would not apply.

import type { CommandError } from "../protocol/CommandError";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import { texts } from "../texts";

/** A rule of one tool on one value, as « Fonctions » shows it under the tool. */
export interface ValueRule {
  /** Where the rule sits in `PermissionSettings::rules`. */
  index: number;
  /** The value the rule matches, as the user wrote or said it. */
  value: string;
  /** « Toujours autorisé pour paul@… ». */
  text: string;
}

/** A glob character in a class of its own, as `globset::escape` writes it. */
const ESCAPED = /\[([*?[\]{}\\])\]/g;

/**
 * The value a pattern matches, as the user wrote or said it, when the
 * pattern is one exact value: an « always allow » escapes the value's glob
 * characters, each in a class of its own (`globset::escape`: `*` becomes
 * `[*]`, and outside Windows `\` becomes `[\]`). A pattern with a glob character left (one written by hand in
 * `permissions.toml`, matching many values) is shown as written, so a
 * wildcard never reads like one exact file.
 */
export function patternText(pattern: string): string {
  const unescaped = pattern.replace(ESCAPED, "");
  return /[*?[\]{}]/.test(unescaped) ? pattern : pattern.replace(ESCAPED, "$1");
}

/** The rules of `tool` on one value, in the settings' order; its rules on every call are its level. */
export function valueRules(settings: PermissionSettings, tool: string): ValueRule[] {
  return settings.rules.flatMap((rule, index) => {
    if (rule.tool !== tool || rule.argument === null || rule.pattern === null) return [];
    const value = patternText(rule.pattern);
    return [{ index, value, text: texts.permissions.valueRule(texts.permissions.effects[rule.effect], value) }];
  });
}

/** `settings` without its rule at `index`. */
export function withoutRule(settings: PermissionSettings, index: number): PermissionSettings {
  return { ...settings, rules: settings.rules.filter((_, i) => i !== index) };
}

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
