// Pure rules for the open conversation's recent answered exchanges: read from
// a snapshot's session, extended on `turn.ended` without duplicating a turn by
// `turnId`, and filtered to exclude the turn currently shown at the bottom of
// the full screen.

import { fileName } from "../file-name";
import { filesOf } from "../fullscreen/answer/request";
import type { Exchange } from "../protocol/Exchange";
import type { Session } from "../protocol/Session";
import type { Turn } from "../protocol/Turn";
import type { TurnId } from "../protocol/TurnId";
import type { UserInput } from "../protocol/UserInput";
import { RECENT_EXCHANGES_KEPT, RECENT_EXCHANGES_MAX } from "./state";

/** What the user asked, or the names of the files sent alone; `null` for a notice spoken by Jarvis. */
export function exchangeRequest(input: UserInput): string | null {
  if (input.source === "notice") return null;
  return input.text || filesOf(input).map(fileName).join(", ");
}

/** Whether a turn has finished (done, interrupted or failed). */
function isFinal(status: Turn["status"]): boolean {
  return status === "done" || status === "interrupted" || status === "failed";
}

/**
 * The most recent answered turns of `session`, oldest first, bounded to
 * `RECENT_EXCHANGES_KEPT`.
 */
export function exchangesFromSession(session: Session | null): Exchange[] {
  if (session === null) return [];
  const out: Exchange[] = [];
  for (const turn of session.turns) {
    if (!isFinal(turn.status) || turn.output.trim() === "") continue;
    out.push({ turnId: turn.id, request: exchangeRequest(turn.input), answer: turn.output, lang: turn.lang });
  }
  return out.slice(-RECENT_EXCHANGES_KEPT);
}

/**
 * Adds or updates `exchange` by `turnId`, keeping at most
 * `RECENT_EXCHANGES_KEPT` newest exchanges. Deduplicating by `turnId` ensures
 * a turn already present in a snapshot is never listed twice.
 */
export function recordExchange(list: readonly Exchange[], exchange: Exchange): Exchange[] {
  const next = list.filter((item) => item.turnId !== exchange.turnId);
  next.push(exchange);
  return next.slice(-RECENT_EXCHANGES_KEPT);
}

/**
 * The exchanges shown on the right of the full screen: at most
 * `RECENT_EXCHANGES_MAX` newest answered exchanges, excluding the turn
 * currently shown at the bottom.
 */
export function visibleExchanges(exchanges: readonly Exchange[], currentTurnId: TurnId | null): Exchange[] {
  const filtered = currentTurnId === null ? exchanges : exchanges.filter((item) => item.turnId !== currentTurnId);
  return filtered.slice(-RECENT_EXCHANGES_MAX);
}
