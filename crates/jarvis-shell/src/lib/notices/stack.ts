// How the core's notices pile up: a few at most, the newest first,
// and a count of the older ones. The core decides which notices are open
// (`notice`, `notice.closed`); this only lays out the list it gave.

import type { Notice } from "../protocol/Notice";

/** Notices shown at once; the older ones are counted, not shown. */
export const NOTICES_SHOWN = 3;

/** The notices as the stack shows them. */
export interface NoticeStack {
  /** Open notices past the ones shown, the oldest. */
  hidden: number;
  /** The notices shown, the newest first. */
  shown: Notice[];
}

/** Lays out `notices`, oldest first as the store keeps them, in `room` places. */
export function stackOf(notices: readonly Notice[], room = NOTICES_SHOWN): NoticeStack {
  const shown = notices.slice(Math.max(0, notices.length - room)).reverse();
  return { hidden: notices.length - shown.length, shown };
}
