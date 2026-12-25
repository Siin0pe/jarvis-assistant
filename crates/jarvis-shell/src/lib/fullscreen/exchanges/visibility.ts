// Pure visibility and idle-timer rules for the full screen's recent exchanges
// (JAR-571, ADR-0154): the right column yields to the confirmation card,
// notices and Activity; hover or focus recalls the exchanges in place of
// Activity (never over a card or notice); below 1,168 px they show only on
// recall on an opaque ground; after 1 minute without a turn or voice they
// fade until recalled or new activity starts.

/** Time without a turn or voice after which recent exchanges fade, in ms (1 min, EF-28). */
export const IDLE_HIDE_MS = 60_000;

/** Inputs deciding whether and how the recent exchanges zone renders. */
export interface ExchangesVisibilityInput {
  /** Whether there is at least one earlier answered exchange to show. */
  hasExchanges: boolean;
  /** Whether a confirmation card or a notice occupies the right column. */
  blocked: boolean;
  /** Whether the Activity panel currently has rows to show. */
  activityShown: boolean;
  /** Whether the window is too narrow for side panels to clear the core (< 1,168 px). */
  narrow: boolean;
  /** Whether a turn is running or Jarvis is speaking (holds the idle fade). */
  active: boolean;
  /** `tsMs` of the last turn start, turn end, voice end, or loaded session exchanges. */
  lastActivityAtMs: number | null;
  /** Current time on the store's clock, in ms. */
  nowMs: number;
  /** Whether pointer hover or keyboard focus is inside the zone or its handle. */
  recalled: boolean;
}

/** How the recent exchanges zone should appear. */
export interface ExchangesVisibility {
  /** Whether the handle (and container) are rendered at all. */
  present: boolean;
  /** Whether the exchanges list is visible (not faded). */
  list: boolean;
  /** Whether the list needs an opaque background (narrow screen or replacing Activity). */
  opaque: boolean;
  /** Whether hover/focus is currently replacing the Activity panel. */
  replacesActivity: boolean;
}

/**
 * Milliseconds remaining before the idle fade, given `lastActivityAtMs` and
 * `nowMs` on the store's clock; 0 when the minute has already elapsed.
 */
export function remainingIdleMs(lastActivityAtMs: number, nowMs: number): number {
  return Math.max(0, IDLE_HIDE_MS - (nowMs - lastActivityAtMs));
}

/** Whether the recent exchanges zone and its list should show for `input`. */
export function exchangesVisibility(input: ExchangesVisibilityInput): ExchangesVisibility {
  if (!input.hasExchanges || input.blocked) {
    return { present: false, list: false, opaque: false, replacesActivity: false };
  }
  const expired =
    !input.active && input.lastActivityAtMs !== null && remainingIdleMs(input.lastActivityAtMs, input.nowMs) === 0;
  const auto = !input.activityShown && !input.narrow && !expired;
  const list = auto || input.recalled;
  const replacesActivity = input.activityShown && input.recalled;
  const opaque = input.narrow || replacesActivity;
  return { present: true, list, opaque, replacesActivity };
}
