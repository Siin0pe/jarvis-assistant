// How the core's notices pile up (JAR-148): a few at most, the newest by
// the orb, the oldest of them folded to one line, and a count of those past
// them. The core decides which notices are open (`notice`, `notice.closed`);
// this only lays out the list it gave.

import type { Notice } from "../protocol/Notice";

/** Notices shown at once; the older ones are counted, not shown. */
export const NOTICES_SHOWN = 3;

/** The notices as the stack shows them. */
export interface NoticeStack {
  /** Open notices past the ones shown, the oldest. */
  hidden: number;
  /** The oldest notice shown, folded to one line; `null` with one notice. */
  folded: Notice | null;
  /** The others shown in full, oldest first: the newest is last. */
  open: Notice[];
}

/** Lays out `notices`, oldest first as the store keeps them. */
export function stackOf(notices: readonly Notice[]): NoticeStack {
  const kept = notices.slice(Math.max(0, notices.length - NOTICES_SHOWN));
  const hidden = notices.length - kept.length;
  if (kept.length < 2) return { hidden, folded: null, open: kept };
  return { hidden, folded: kept[0], open: kept.slice(1) };
}
