# ADR-0214: Past exchanges are read in the history only

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-826
- Supersedes: [ADR-0154](ADR-0154-recent-exchanges-on-fullscreen.md)

## Context

The full screen listed the last exchanges on its right after each answer, faded after a minute, and could take the place of « Activité ». The validated HUD opens nothing by itself there. The history already lists the conversation in progress once its turn is recorded, and `history.get` returns it as it stands.

## Decision

1. **The full screen shows the current request and answer only.** No list of earlier exchanges, no handle, after an answer, at rest or on hover.
2. **The history is where they are read.** Its icon opens the newest conversation, the exchange just ended included.
3. **What fed the list is removed.** The `session.changed` event, the `Exchange` type, `RECENT_EXCHANGES_MAX` and the HUD's copy of the answered turns go. `PROTOCOL_VERSION` goes to 102. No database migration.

## Consequences

- Reading an earlier exchange takes one click and leaves the full screen.
- The core publishes nothing when the open conversation is replaced.
