// The keyboard entry's rules (JAR-143): which key press opens the field,
// and what a refusal of the core says to the user.

import type { CommandOutcome } from "../../protocol/CommandOutcome";
import { texts } from "../../texts";

/** The parts of a key press the entry reads. */
export type KeyPress = Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey" | "isComposing" | "target"> & {
  getModifierState(key: string): boolean;
};

/**
 * Whether a key press types a character into the window, to open the
 * field with: a printable key, not a shortcut (AltGr counts as typing),
 * not Space (it presses the focused button), and not inside a control
 * that takes keys itself.
 */
export function isTyping(event: KeyPress): boolean {
  if (event.isComposing || event.key.length !== 1 || event.key === " ") return false;
  const altGr = event.getModifierState("AltGraph");
  if (!altGr && (event.ctrlKey || event.altKey)) return false;
  if (event.metaKey) return false;
  return !takesKeys(event.target);
}

function takesKeys(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])") !== null;
}

/** What to tell the user when the core refused a command; `null` when it took it. */
export function refusal(outcome: CommandOutcome): string | null {
  if (outcome.status !== "rejected") return null;
  switch (outcome.error.code) {
    case "model_unavailable":
      return texts.entry.modelUnavailable;
    case "invalid_argument":
      return outcome.error.reason;
    case "unknown_turn":
      // « Arrêter » on a turn that ended meanwhile: nothing left to stop.
      return null;
    default:
      return texts.entry.refused;
  }
}
