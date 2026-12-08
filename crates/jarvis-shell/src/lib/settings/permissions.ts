// What the « Autorisations » section shows and sends (JAR-155), read from
// `permission.settings`. Pure: the section only renders these. Every change
// is the whole settings sent back by `permission.update` on the revision the
// core gave; the core checks them and refuses what it would not apply.

import type { CommandError } from "../protocol/CommandError";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ValidationMode } from "../protocol/ValidationMode";
import { texts } from "../texts";

/** One line of the rules' list. */
export interface RuleLine {
  /** The value the rule allows, or the tool when it covers every call. */
  title: string;
  /** Which tool and argument, or « every call ». */
  detail: string;
  /** « Toujours autorisé », « Toujours refusé », « Toujours demandé ». */
  effect: string;
}

/** A glob character in a class of its own, as `globset::escape` writes it. */
const ESCAPED = /\[([*?[\]{}\\])\]/g;

/**
 * The value a pattern matches, as the user wrote or said it, when the
 * pattern is one exact value: an « always allow » escapes the value's glob
 * characters, each in a class of its own (`globset::escape`: `*` becomes
 * `[*]`, and outside Windows `\` becomes `[\]`, JAR-209). A pattern with a glob character left (one written by hand in
 * `permissions.toml`, matching many values) is shown as written, so a
 * wildcard never reads like one exact file.
 */
export function patternText(pattern: string): string {
  const unescaped = pattern.replace(ESCAPED, "");
  return /[*?[\]{}]/.test(unescaped) ? pattern : pattern.replace(ESCAPED, "$1");
}

/** The line of `rule`. */
export function ruleLine(rule: PermissionRule): RuleLine {
  const effect = texts.permissions.effects[rule.effect];
  if (rule.argument === null || rule.pattern === null) {
    return { title: rule.tool, detail: texts.permissions.wholeTool, effect };
  }
  return {
    title: patternText(rule.pattern),
    detail: texts.permissions.ruleDetail(rule.tool, rule.argument),
    effect,
  };
}

/** The validation modes, from the least asked to the most, as the select lists them. */
export const VALIDATION_MODES: readonly ValidationMode[] = ["off", "sensitive", "actions", "all"];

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

/** `settings` validated in `mode`. */
export function withValidation(settings: PermissionSettings, mode: ValidationMode): PermissionSettings {
  return { ...settings, validation: mode };
}

/**
 * The settings once the core accepted `sent`: they are the current ones,
 * one revision on (`PermissionSettings::revision`), so the section shows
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
      return texts.permissions.refused.invalid(error.reason);
    default:
      return texts.permissions.refused.other(error.code);
  }
}
