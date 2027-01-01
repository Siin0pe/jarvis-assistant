// A plugin's tools in « Fonctions »: what each does (read, change, delete)
// and its permission (« Toujours », « Demander », « Jamais »); a tool asked
// each time offers no « Toujours ». A tool's permission is its rule in
// `permission.settings` (ADR-0239); without one the tool keeps its default,
// « Demander » when its effect asks, else « Toujours », as the core's gate
// does. Pure: the page sends what these return with
// `permission.update`, and the core checks it.

import { language } from "../language.svelte";
import type { Decision } from "../protocol/Decision";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { texts } from "../texts";
import type { ToolLevel, ToolRisk } from "../texts/plugins";
import { deletes, readsOnly } from "../tool-access";
import { toolLabel } from "../tool-label";

/** The levels, in the order the page offers them. */
export const LEVELS: readonly ToolLevel[] = ["always", "ask", "never"];

/**
 * The levels the page offers for `policy`: a tool the core asks each time
 * cannot be set to « Toujours ».
 */
export function offeredLevels(policy: ToolPolicy): readonly ToolLevel[] {
  return policy.effect.ask === "each-time" ? LEVELS.filter((one) => one !== "always") : LEVELS;
}

/** What the tool does to the data: it only reads, deletes, or changes something. */
export function risk(policy: ToolPolicy): ToolRisk {
  if (readsOnly(policy.effect)) return "read";
  return deletes(policy.effect) ? "delete" : "change";
}

/** The tool's name for the user, in the HUD's language: its label, else its summary, else its name. */
export function toolTitle(policy: ToolPolicy): string {
  const lang = language();
  return toolLabel(policy.label, lang)?.text ?? policy.summary?.[lang] ?? policy.summary?.en ?? policy.name;
}

/** What the tool does with no rule of its own: it asks when its effect asks. */
export function defaultLevel(policy: ToolPolicy): ToolLevel {
  return policy.effect.ask === "never" ? "always" : "ask";
}

const STRENGTH: Record<Decision, number> = { allow: 0, ask: 1, deny: 2 };

const LEVEL: Record<Decision, ToolLevel> = { allow: "always", ask: "ask", deny: "never" };

/**
 * The tool's permission: its rule (`deny` over `ask` over `allow`, as the
 * gate reads them), else its default. A tool asked each time stays
 * « Demander » whatever an `allow` rule says, as the gate does; `deny` still
 * refuses it.
 */
export function level(settings: PermissionSettings, policy: ToolPolicy): ToolLevel {
  const effects = settings.rules.filter((rule) => rule.tool === policy.name).map((rule) => rule.effect);
  const strongest = effects.sort((a, b) => STRENGTH[b] - STRENGTH[a])[0];
  const fromRule = strongest === undefined ? defaultLevel(policy) : LEVEL[strongest];
  return policy.effect.ask === "each-time" && fromRule !== "never" ? "ask" : fromRule;
}

const EFFECT: Record<ToolLevel, Decision> = { always: "allow", ask: "ask", never: "deny" };

/**
 * `settings` with the tool at `wanted`: its rules replaced by one, or by
 * none when its default already does `wanted`.
 */
export function withLevel(settings: PermissionSettings, policy: ToolPolicy, wanted: ToolLevel): PermissionSettings {
  const rules = settings.rules.filter((rule) => rule.tool !== policy.name);
  if (wanted !== defaultLevel(policy)) {
    rules.push({ tool: policy.name, effect: EFFECT[wanted] });
  }
  return { ...settings, rules };
}

/** `settings` with every tool of `policies` at « Demander ». */
export function allAsked(settings: PermissionSettings, policies: readonly ToolPolicy[]): PermissionSettings {
  return policies.reduce((current, policy) => withLevel(current, policy, "ask"), settings);
}

/** The line of one tool. */
export interface ToolLine {
  policy: ToolPolicy;
  title: string;
  risk: ToolRisk;
  riskText: string;
  level: ToolLevel;
}

export function toolLines(settings: PermissionSettings, policies: readonly ToolPolicy[]): ToolLine[] {
  return policies.map((policy) => {
    const what = risk(policy);
    return {
      policy,
      title: toolTitle(policy),
      risk: what,
      riskText: texts.functions.risks[what],
      level: level(settings, policy),
    };
  });
}
