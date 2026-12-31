# ADR-0154: Recent exchanges on the right of the full screen and `session.changed`

- Status: Superseded by [ADR-0214](ADR-0214-past-exchanges-read-in-the-history.md)
- Date: 2026-12-25
- Ticket: JAR-571
- Completes: [ADR-0039](ADR-0039-session-manager.md) (sessions), [ADR-0045](ADR-0045-hud-event-feed.md) (HUD event feed)

## Context

The full screen shows only the current request and answer at the bottom; reading what was just exchanged requires leaving the full screen for the history view. Calling `history.get` after every turn would copy the entire growing session, while keeping the list purely in the HUD without a core event would leave stale exchanges on screen when the open conversation is closed, resumed or deleted.

## Decision

1. **Built from the snapshot and `turn.ended`.** The HUD initialises its list of answered exchanges from the snapshot's open `Session`, appends each finished turn whose answer is non-empty on `turn.ended` (deduplicated by `turnId`), and excludes the turn currently shown at the bottom. Rebuilding from a snapshot replaces the list whole, never merging.
2. **`session.changed` on every replacement of the open session.** The core publishes `Event::SessionChanged { exchanges: Vec<Exchange> }` (`session.changed`) with `Exchange { turnId, request, answer }` — at most `RECENT_EXCHANGES_MAX` (5, proposed) newest finished turns with a non-empty answer, oldest first — under the shared session lock whenever the open session is replaced (`close_session`, `history.resume`, `history.delete` of the open session, and reopening it when deletion fails). `turn.ended` is published under the same lock so it always precedes `session.changed`. Deleting a past (non-open) session publishes nothing.
3. **Never forwarded to plugin widgets or logged.** `session.changed` carries conversation text and is for the HUD only: `event_scope("session.changed")` returns `None`, so plugin manifests cannot subscribe to it even with the `conversation` permission.
4. **Right column priority and narrow windows.** Confirmation cards (`turn.permission`) and notices (open notices or a downloaded update ready) always hide the recent exchanges zone, handle included. The Activity panel hides the list automatically; hovering or focusing the « Derniers échanges » handle recalls the exchanges in place of Activity. Below 1,152 px (`links.ts`, where side panels touch the central core), the list never appears automatically and recalls on an opaque ground (`--color-surface`, [ADR-0163](ADR-0163-hud-visual-signature.md)).
5. **Idle fade and reduced motion.** The list shows up to 5 exchanges in discreet plain text (1 line for the request, 2 for the answer, Markdown marks hidden, scrollable vertically) with « Tout l'historique » opening the history screen. After 1 minute without a turn or voice (`IDLE_HIDE_MS`, EF-28's return to rest without an exchange), it fades out over 0.25 s (`--duration-word`, instant with reduced motion); hover or focus suspends the timer and recalls the list.
6. **Protocol version 69.** `Exchange`, `RECENT_EXCHANGES_MAX` and `Event::SessionChanged` are added to `jarvis-protocol`; no database migration is needed.

## Consequences

- Reading the last few turns requires neither leaving the full screen nor copying the whole conversation on every turn.
- A deleted or closed conversation disappears from the right column immediately, and a failed delete restores it.
- No plugin widget can receive `session.changed`.
- The 5-exchange bound is proposed and awaits product validation (`docs/rules/numbers.md`).

## Sources

- LangChain `ConversationBufferWindowMemory` default `k = 5`: <https://reference.langchain.com/python/langchain-classic/memory/buffer_window/ConversationBufferWindowMemory/k>
- Specification EF-28: 1 minute return to rest without an exchange (`docs/rules/numbers.md`)
