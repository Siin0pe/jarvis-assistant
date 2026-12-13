// What the user asked in a turn, as the full screen shows it above the answer.

import type { UserInput } from "../../protocol/UserInput";

/** What the user asked, as they said or typed it; a notice is Jarvis's own words. */
export function requestOf(input: UserInput): string | null {
  return input.source === "notice" ? null : input.text;
}
