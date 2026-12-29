// The programs installed on the computer the window knows (ADR-0181): choosing
// one fills the form of a local program, its command as written here and no
// package version pinned. Only the window reads this list, never the model.

import type { ConnectionInfo } from "../../protocol/ConnectionInfo";
import type { LocalDraft } from "./local";

/** The servers, in the order they are offered. */
const PROGRAMS = [
  // https://github.com/microsoft/playwright-mcp
  { id: "playwright", name: "Playwright", command: "npx", args: ["-y", "@playwright/mcp"] },
  // https://github.com/modelcontextprotocol/servers/tree/main/src/git
  { id: "git", name: "Git", command: "uvx", args: ["mcp-server-git"] },
] as const;

export type KnownProgram = (typeof PROGRAMS)[number];
export type ProgramId = KnownProgram["id"];

/**
 * The programs whose name holds `query`; all of them when it is empty. Another
 * word (« web », a publisher) stays a name to search for (ADR-0103).
 */
export function matchingPrograms(query: string): KnownProgram[] {
  const wanted = query.trim().toLowerCase();
  return PROGRAMS.filter((program) => program.name.toLowerCase().includes(wanted));
}

/** The connection already running this program, which the core would refuse to add again. */
export function addedProgram(connections: readonly ConnectionInfo[], program: KnownProgram): ConnectionInfo | null {
  const args = JSON.stringify(program.args);
  return (
    connections.find(
      ({ connection }) =>
        connection.kind === "local" && connection.command === program.command && JSON.stringify(connection.args) === args,
    ) ?? null
  );
}

/** The form filled with this program. */
export function programDraft(program: KnownProgram): LocalDraft {
  return { name: program.name, command: program.command, args: program.args.join("\n"), env: [] };
}
