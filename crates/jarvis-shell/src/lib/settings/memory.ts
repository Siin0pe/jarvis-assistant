// What the memory section shows: the date of an item as the mockup
// writes it (« Retenu le 28 novembre »), the count of the page against the
// core's total (« 5 souvenirs affichés sur 38 »), and why a command was
// refused. Pure: the section only renders these.

import type { CommandError } from "../protocol/CommandError";
import type { MemoryItem } from "../protocol/MemoryItem";
import { dateFormat } from "../language.svelte";
import { texts } from "../texts";

/**
 * How many memory items one `memory.list` asks for: 30, the history's page,
 * within `HISTORY_PAGE_MAX` (100): the same page for both lists of the HUD.
 * **Proposed** (docs/rules/numbers.md's table).
 */
export const MEMORY_PAGE_SIZE = 30;

// Built once: a formatter costs far more to build than to use.
const dateThisYear = dateFormat({ day: "numeric", month: "long" });
const dateOtherYear = dateFormat({ day: "numeric", month: "long", year: "numeric" });

/** The day of `ms` as the language writes it: « 28 novembre », « 1er novembre 2025 ». */
function dayText(ms: number, nowMs: number): string {
  const sameYear = new Date(ms).getFullYear() === new Date(nowMs).getFullYear();
  return (sameYear ? dateThisYear : dateOtherYear)()
    .formatToParts(ms)
    .map((part) => (part.type === "day" ? texts.history.dayOfMonth(part.value) : part.value))
    .join("");
}

/** When an item was remembered, seen at `nowMs`: « Retenu le 28 novembre ». */
export function rememberedLabel(ms: number, nowMs: number): string {
  return texts.memory.remembered(dayText(ms, nowMs));
}

/** The task heading of a procedure, or `null` for a preference or request. */
export function procedureTask(item: MemoryItem): string | null {
  return item.kind === "procedure" && item.task ? texts.memory.procedureFor(item.task) : null;
}

/** How a screen reader identifies `item` on its Edit and Forget buttons. */
export function itemLabel(item: MemoryItem): string {
  return item.kind === "procedure" && item.task ? texts.memory.procedureLabel(item.task, item.content) : item.content;
}

/** « 5 souvenirs affichés sur 38 »: the items listed, against the core's total. */
export function countLabel(shown: number, total: number): string {
  return texts.memory.shown(shown, total);
}

/** Why `memory.update`, `memory.forget` or `memory.clear` was refused, for the user. */
export function memoryRefusal(error: CommandError): string {
  switch (error.code) {
    case "memory_unavailable":
      return texts.memory.refused.unavailable;
    case "unknown_memory_item":
      return texts.memory.refused.gone;
    case "memory_item_exists":
      return texts.memory.refused.exists;
    // The core's own sentence: the limit the corrected text breaks.
    case "invalid_argument":
      return error.reason;
    default:
      return texts.memory.refused.other;
  }
}

/** Why `settings.update` was refused, for the user. */
export function settingRefusal(error: CommandError): string {
  switch (error.code) {
    case "conflict":
      return texts.memory.conflict;
    case "invalid_argument":
      return texts.memory.refused.invalid;
    default:
      return texts.memory.refused.other;
  }
}
