// A plugin's tools in « Fonctions »: what each does (read, change, delete)
// and its permission (« Toujours », « Demander », « Jamais »). A tool's
// permission is a rule with no argument in `permission.settings`
// (ADR-0084); without one the validation mode decides, and the page shows
// what it does. Pure: the page sends what these return with
// `permission.update`, and the core checks it.

import type { Decision } from "../protocol/Decision";
import type { PermissionRule } from "../protocol/PermissionRule";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import type { ValidationMode } from "../protocol/ValidationMode";
import { texts } from "../texts";
import type { ToolLevel, ToolRisk } from "../texts/plugins";

/** The levels, in the order the page offers them. */
export const LEVELS: readonly ToolLevel[] = ["always", "ask", "never"];

/** What the tool does: it only reads, deletes, or changes something. */
export function risk(policy: ToolPolicy): ToolRisk {
  if (policy.readOnly) return "read";
  return policy.confirm === "delete_file" ? "delete" : "change";
}

/** The tool's name for the user: its French label, else its summary, else its name. */
export function toolTitle(policy: ToolPolicy): string {
  return policy.label?.fr ?? policy.summary?.fr ?? policy.name;
}

/**
 * Whether `mode` alone asks before the tool, as the core's gate does: a
 * tool with a reason to confirm from `sensitive` on, one that changes
 * something from `actions` on, every tool in `all`.
 */
export function modeAsks(policy: ToolPolicy, mode: ValidationMode): boolean {
  switch (mode) {
    case "off":
      return false;
    case "sensitive":
      return policy.confirm !== null;
    case "actions":
      return policy.confirm !== null || !policy.readOnly;
    case "all":
      return true;
  }
}

/** What the tool does with no rule of its own. */
function byMode(policy: ToolPolicy, mode: ValidationMode): ToolLevel {
  return modeAsks(policy, mode) ? "ask" : "always";
}

function isWhole(rule: PermissionRule, tool: string): boolean {
  return rule.tool === tool && rule.argument === null && rule.pattern === null;
}

const STRENGTH: Record<Decision, number> = { allow: 0, ask: 1, deny: 2 };

/**
 * The tool's permission: its rule with no argument (`deny` over `ask` over
 * `allow`, as the gate reads them), else what the mode does. The core
 * counts an `allow` on a tool that asks for confirmation for nothing.
 */
export function level(settings: PermissionSettings, policy: ToolPolicy): ToolLevel {
  const effects = settings.rules.filter((rule) => isWhole(rule, policy.name)).map((rule) => rule.effect);
  const strongest = effects.sort((a, b) => STRENGTH[b] - STRENGTH[a])[0];
  if (strongest === "deny") return "never";
  if (strongest === "ask") return "ask";
  if (strongest === "allow" && policy.confirm === null) return "always";
  return byMode(policy, settings.validation);
}

/**
 * Whether the page offers `wanted` for the tool: « Toujours » never on a
 * tool that asks for confirmation (ADR-0007), unless the mode already lets
 * it run.
 */
export function offers(settings: PermissionSettings, policy: ToolPolicy, wanted: ToolLevel): boolean {
  return wanted !== "always" || policy.confirm === null || !modeAsks(policy, settings.validation);
}

const EFFECT: Record<ToolLevel, Decision> = { always: "allow", ask: "ask", never: "deny" };

/**
 * `settings` with the tool at `wanted`: its rules with no argument
 * replaced by one, or by none when the mode already does `wanted`. Rules
 * on a precise value stay.
 */
export function withLevel(settings: PermissionSettings, policy: ToolPolicy, wanted: ToolLevel): PermissionSettings {
  const rules = settings.rules.filter((rule) => !isWhole(rule, policy.name));
  if (wanted !== byMode(policy, settings.validation)) {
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
