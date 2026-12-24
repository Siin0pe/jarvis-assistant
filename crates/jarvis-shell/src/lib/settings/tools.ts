// A plugin's tools in « Fonctions »: what each does (read, change, delete)
// and its permission (« Toujours », « Demander », « Jamais »), any of the
// three for any tool. A tool's permission is a rule with no argument in
// `permission.settings` (ADR-0084); without one the tool keeps its default,
// « Demander » when it has a reason to confirm, else « Toujours », as the
// core's gate does. Pure: the page sends what these return with
// `permission.update`, and the core checks it.

import type { Decision } from "../protocol/Decision";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { texts } from "../texts";
import type { ToolLevel, ToolRisk } from "../texts/plugins";
import { readsOnly } from "../tool-access";

/** The levels, in the order the page offers them. */
export const LEVELS: readonly ToolLevel[] = ["always", "ask", "never"];

/** What the tool does to the data: it only reads, deletes, or changes something. */
export function risk(policy: ToolPolicy): ToolRisk {
  if (readsOnly(policy.access) || policy.access === "changesNothing") return "read";
  switch (policy.confirm) {
    case "delete_file":
    case "delete_folder":
    case "delete_data":
      return "delete";
    default:
      return "change";
  }
}

/** The tool's name for the user: its French label, else its summary, else its name. */
export function toolTitle(policy: ToolPolicy): string {
  return policy.label?.fr ?? policy.summary?.fr ?? policy.name;
}

/** What the tool does with no rule of its own: it asks when it has a reason to confirm. */
export function defaultLevel(policy: ToolPolicy): ToolLevel {
  return policy.confirm === null ? "always" : "ask";
}

function isWhole(rule: PermissionRule, tool: string): boolean {
  return rule.tool === tool && rule.argument === null && rule.pattern === null;
}

const STRENGTH: Record<Decision, number> = { allow: 0, ask: 1, deny: 2 };

const LEVEL: Record<Decision, ToolLevel> = { allow: "always", ask: "ask", deny: "never" };

/**
 * The tool's permission: its rule with no argument (`deny` over `ask` over
 * `allow`, as the gate reads them), else its default.
 */
export function level(settings: PermissionSettings, policy: ToolPolicy): ToolLevel {
  const effects = settings.rules.filter((rule) => isWhole(rule, policy.name)).map((rule) => rule.effect);
  const strongest = effects.sort((a, b) => STRENGTH[b] - STRENGTH[a])[0];
  return strongest === undefined ? defaultLevel(policy) : LEVEL[strongest];
}

const EFFECT: Record<ToolLevel, Decision> = { always: "allow", ask: "ask", never: "deny" };

/**
 * `settings` with the tool at `wanted`: its rules with no argument
 * replaced by one, or by none when its default already does `wanted`.
 * Rules on a precise value stay.
 */
export function withLevel(settings: PermissionSettings, policy: ToolPolicy, wanted: ToolLevel): PermissionSettings {
  const rules = settings.rules.filter((rule) => !isWhole(rule, policy.name));
  if (wanted !== defaultLevel(policy)) {
    rules.push({ tool: policy.name, argument: null, pattern: null, effect: EFFECT[wanted] });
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
