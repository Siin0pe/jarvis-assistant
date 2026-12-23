// What the user asked in a turn, as the full screen shows it above the answer.

import type { UserInput } from "../../protocol/UserInput";

/** The paths of the files attached to the request; none but for a typed one. */
export function filesOf(input: UserInput): readonly string[] {
  return input.source === "text" ? (input.attachments ?? []) : [];
}

/** What the user asked, as they said or typed it; `null` for files sent alone, and for a notice, Jarvis's own words. */
export function requestOf(input: UserInput): string | null {
  return input.source === "notice" || input.text === "" ? null : input.text;
}
