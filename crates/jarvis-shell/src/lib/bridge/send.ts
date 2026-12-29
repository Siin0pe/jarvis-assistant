// The HUD's one way to send a command to the core: every screen
// calls `send`. The other Tauri commands are no message to the core: the
// feed's (`feed.ts`) and a pasted image's (`fullscreen/answer/clipboard.ts`).
//
// The core answers every command it can read with a `CommandOutcome`, a
// refusal included (`{ status: "rejected", error }`): screens read the
// outcome, they never treat a resolved promise as a success. The promise
// rejects only when the command never reached a service: outside Tauri, or
// a command the core cannot read, which is a bug of the HUD.

import { invoke } from "@tauri-apps/api/core";

import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";

/** Sends a command to the core and resolves with its answer. */
export type Send = (command: Command) => Promise<CommandOutcome>;

/** Calls a Tauri command by name, as `invoke` does. */
export type Invoke = (name: string, args: { command: Command }) => Promise<CommandOutcome>;

/** The Tauri command of the shell that routes every command (`bridge.rs`). */
export const COMMAND = "command";

/** A `send` over `call`: Tauri's `invoke` in the app, a fake in tests. */
export function sender(call: Invoke): Send {
  return (command) => call(COMMAND, { command });
}

/** Sends `command` to the core through Tauri. */
export const send: Send = sender((name, args) => invoke<CommandOutcome>(name, args));
