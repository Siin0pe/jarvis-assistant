// The demo's `send` (JAR-138): answers a command with the outcome written by
// `cargo test` from `jarvis-protocol` (`mock::outcomes`), never by hand, so a
// demo page runs without the core. A command with no scripted answer is
// refused as the core refuses a command no service handles yet. Dev only.

import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { Send } from "../bridge/send";

const loaders = import.meta.glob<CommandOutcome | CommandOutcome[]>("../protocol/fixtures/outcomes/*.json", {
  import: "default",
});

function pathOf(command: Command): string {
  return `../protocol/fixtures/outcomes/${command.type}.json`;
}

/** Refuses `command` as the core refuses a command no service handles yet. */
export const refuseAll: Send = async (command) => ({
  status: "rejected",
  error: { code: "unavailable", command: command.type },
});
/** Calls answered so far, by command type: the next answer of a list. */
const calls = new Map<string, number>();

/** Answers `command` from the fixtures, as the core would. */
export const demoSend: Send = async (command) => {
  const load = loaders[pathOf(command)];
  if (load === undefined) return await refuseAll(command);
  const scripted = await load();
  if (!Array.isArray(scripted)) return scripted;
  const call = calls.get(command.type) ?? 0;
  calls.set(command.type, call + 1);
  return scripted[Math.min(call, scripted.length - 1)];
};
