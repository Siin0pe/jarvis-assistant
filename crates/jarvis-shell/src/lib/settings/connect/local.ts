// What the form of a local MCP server holds, and the `connection.add_local`
// it sends (ADR-0238). A command the core cannot read gets no answer, so what
// would not be read is told here first, with the bounds of `numbers.md`.

import type { Command } from "../../protocol/Command";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import type { ConnectionId } from "../../protocol/ConnectionId";
import { connectionText } from "../connections";

const ENV_MAX = 32;
const ENV_VALUE_MAX = 1280;
const PROGRAM_MAX_BYTES = 2048;

export interface Variable {
  name: string;
  value: string;
}

/** The form as typed: one argument per line, no line of shell is read. */
export interface LocalDraft {
  name: string;
  command: string;
  args: string;
  env: Variable[];
}

export const emptyDraft = (): LocalDraft => ({ name: "", command: "", args: "", env: [] });

export type AddLocal = Extract<Command, { type: "connection.add_local" }>;

/** A field the core would not take. */
export type FieldProblem = "bad_env_name" | "duplicate_env" | "env_value_too_long" | "too_many_env" | "program_too_long";

/** Why the program was not added. */
export type LocalProblem =
  | { kind: FieldProblem }
  | { kind: "exists"; connectionId: ConnectionId }
  /** `null`: the core could not read the command. */
  | { kind: "refused"; outcome: CommandOutcome | null };

/** Whether the name and the program are written. */
export function isFilled(draft: LocalDraft): boolean {
  return connectionText(draft.name) !== null && draft.command.trim() !== "";
}

/** The command of a filled form, else the field the core would not take. */
export function readDraft(draft: LocalDraft): { command: AddLocal } | { problem: FieldProblem } {
  const command = draft.command.trim();
  const args = draft.args.split(/\r?\n/).filter((line) => line.trim() !== "");
  const bytes = new TextEncoder().encode(command + args.join("")).length;
  if (bytes > PROGRAM_MAX_BYTES) return { problem: "program_too_long" };
  const env = draft.env
    .map(({ name, value }) => ({ name: name.trim(), value }))
    .filter(({ name, value }) => name !== "" || value !== "");
  if (env.length > ENV_MAX) return { problem: "too_many_env" };
  if (env.some(({ name }) => !/^[A-Za-z_][A-Za-z0-9_]*$/.test(name))) return { problem: "bad_env_name" };
  if (new Set(env.map(({ name }) => name)).size !== env.length) return { problem: "duplicate_env" };
  if (env.some(({ value }) => value.length > ENV_VALUE_MAX)) return { problem: "env_value_too_long" };
  return { command: { type: "connection.add_local", name: draft.name.trim(), command, args, env } };
}
