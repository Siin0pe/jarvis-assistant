// What the HUD reads of `autostart.get` and `autostart.set` (JAR-189). The
// core says whether Jarvis starts with the computer, and whether to ask.

import type { Send } from "../bridge/send";
import type { Autostart } from "../protocol/Autostart";
import type { Command } from "../protocol/Command";

/** The core's answer, or why there is none. */
export type AutostartAnswer =
  | { kind: "ready"; autostart: Autostart }
  /** This build starts with no computer (a development build), or no core. */
  | { kind: "unavailable" }
  /** The system's start entry cannot be read or changed. */
  | { kind: "failed" }
  /** The core could not be reached. */
  | { kind: "unreachable" };

/** Sends `command`, one of the two, and reads its answer. */
export async function askAutostart(send: Send, command: Command): Promise<AutostartAnswer> {
  try {
    const outcome = await send(command);
    if (outcome.status === "autostart") return { kind: "ready", autostart: outcome.autostart };
    if (outcome.status === "rejected" && outcome.error.code === "unavailable") return { kind: "unavailable" };
    return { kind: "failed" };
  } catch {
    return { kind: "unreachable" };
  }
}
