// A plugin's own settings (`[[settings]]` of its manifest), read with
// `plugin.settings` and sent with `plugin.configure`. Pure: the form only
// renders these. A secret is never sent back to the HUD: its field starts
// empty, and an empty field leaves it as it is.

import type { CommandError } from "../protocol/CommandError";
import type { Lang } from "../protocol/Lang";
import type { SettingDecl } from "../protocol/SettingDecl";
import type { SettingValue } from "../protocol/SettingValue";
import { texts } from "../texts";

/** What each field holds while the user edits: a switch's position, or text. */
export type Draft = Record<string, string | boolean>;

/** The fields as the core gave them. */
export function draftOf(decls: readonly SettingDecl[], values: Record<string, SettingValue>): Draft {
  return Object.fromEntries(
    decls.map((decl) => {
      const value = decl.kind === "secret" ? undefined : (values[decl.key] ?? decl.default ?? undefined);
      if (decl.kind === "bool") return [decl.key, value === true];
      return [decl.key, value === undefined ? "" : String(value)];
    }),
  );
}

/**
 * The values to send for `draft`, or why not: a required field left empty
 * (a secret already kept counts as filled), or a number that is not one.
 * An empty optional field removes its value (`null`).
 */
export function valuesOf(
  decls: readonly SettingDecl[],
  draft: Draft,
  secretsSet: readonly string[],
): { values: Record<string, SettingValue | null> } | { problem: (language: Lang) => string } {
  const values: Record<string, SettingValue | null> = {};
  for (const decl of decls) {
    const field = draft[decl.key];
    if (decl.kind === "bool") {
      values[decl.key] = field === true;
      continue;
    }
    const text = typeof field === "string" ? field.trim() : "";
    if (text === "") {
      if (decl.kind === "secret" && secretsSet.includes(decl.key)) continue;
      if (decl.required) return { problem: (language) => texts.functions.settings.required(decl.label[language] ?? decl.label.en) };
      if (decl.kind !== "secret") values[decl.key] = null;
      continue;
    }
    if (decl.kind === "number") {
      const number = Number(text.replace(",", "."));
      if (!Number.isFinite(number)) return { problem: (language) => texts.functions.settings.notNumber(decl.label[language] ?? decl.label.en) };
      values[decl.key] = number;
    } else {
      values[decl.key] = text;
    }
  }
  return { values };
}

/** Why `plugin.settings` or `plugin.configure` was refused, for the user. */
export function settingsRefusal(error: CommandError): string {
  switch (error.code) {
    case "unavailable":
      return texts.functions.settings.refused.unavailable;
    case "invalid_argument":
      return texts.functions.settings.refused.invalid;
    default:
      return texts.functions.settings.refused.other;
  }
}
