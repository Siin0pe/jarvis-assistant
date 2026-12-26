// The HUD's small vocabularies of words: a badge's state, how a past
// action ended, and how a past turn ended. Leaves of `texts`, so the text
// fragments and the screens can name them without a cycle.

/** The states a status badge names. */
export type BadgeState = "active" | "ready" | "waiting" | "working" | "error";

/** How an action ended (`receipts.ts`, `history/turns.ts`). */
export type ActionOutcome = "done" | "agreed" | "refused" | "failed" | "pending";

/** How a past turn ended, when it did not end with its whole answer. */
export type TurnEnd = "interrupted" | "failed" | "running";
