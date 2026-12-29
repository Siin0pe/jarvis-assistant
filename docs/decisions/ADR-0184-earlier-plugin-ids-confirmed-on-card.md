# ADR-0184: Replayed built-in plugin identifiers confirmed on a card

- Status: Proposed
- Date: 2026-12-29
- Ticket: JAR-457
- Amends: [ADR-0112](ADR-0112-ids-come-from-a-tool.md) (point 3), [ADR-0180](ADR-0180-earlier-ids-to-read-again.md) (points 2 and 3); adds an exception to [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md) (« Toujours »)

## Context

« Liste mes rappels », then « décale le rappel du garage à 10 heures »: under [ADR-0112](ADR-0112-ids-come-from-a-tool.md) and [ADR-0180](ADR-0180-earlier-ids-to-read-again.md), a built-in plugin's past call reaches the model as « Done. » alone, so the model had to list the reminders again on every follow-up turn before acting, adding an extra tool step and latency.

Replaying the full result text would reintroduce stale listings that the model copies without re-reading (JAR-494), and letting a change run silently on a replayed identifier risks acting on the wrong object when the list is no longer fresh.

## Decision

1. **Replay only `{id: name}` from `_meta["jarvis/names"]`, never result text.** Built-in plugins already supply typed object names in `_meta["jarvis/names"]` (`ToolResult.names`, ADR-0112). For every successful call of a built-in plugin whose output is not `untrustedOutput` (as in [ADR-0166](ADR-0166-answer-written-by-a-plugin.md)), `AgentLoop` keeps those `{id: name}` pairs in memory keyed by `ToolCallId` (`agent/earlier_ids.rs::CallNames`), pruned to the calls still present in `TurnContext.history` on each turn. Neither the turn protocol nor SQLite storage changes.
2. **Distinct prefix, bounded to 1,000 bytes of whole pairs per call.** When replaying past turns (`agent/prompt/past_turn.rs`), a built-in plugin's remembered pairs are formatted with a prefix distinct from ADR-0180's online-account prefix (`EARLIER_NAMED`), keeping all whole valid-id pairs that fit in `MAX_ARGUMENTS` (1,000 bytes of JSON). Past turns dropped by the context budget leave with their replayed pairs. Online accounts stay unchanged on ADR-0180 (read-only ids).
3. **Exact JSON key matching for replayed identifiers.** Because an object's name is free text, `agent/tool_ids.rs` recognises a built-in plugin's replayed identifier strictly by exact key presence in the parsed `{id: name}` JSON object (`earlier_ids::has_named_id`), never by `contains_word` across the whole tool message.
4. **Modifying with an earlier identifier always asks a confirmation card naming the object (`PermissionReason::EarlierId`).** A read (`looks_up`) using a replayed identifier runs normally. A modification whose identifier came only from an earlier request is passed to the gate in `PlanFacts.earlier_ids`; `permissions/untrusted.rs::ask_for_earlier_ids` forces a confirmation card with `PermissionReason::EarlierId` (`this_time_only`, `stays_on_the_computer`, `AlwaysOffer::Never`), even when the tool is set to « Toujours » (exception to ADR-0084; « Jamais » stays refused in `assess`, and a stronger one-shot or off-computer reason stays intact). `seen.names` keeps only the latest replayed name per `(plugin, id)` so a later rename replaces an older one instead of erasing it, and current-turn names always take precedence. An identifier also read in the current turn is not marked earlier and forces no card.
5. **Reminders creation, update and snooze also name their reminder.** `reminders.create`, `reminders.update` and `reminders.snooze` return `_meta["jarvis/names"]` with `{ id: text }`, matching `notes.add` and `notes.update`, so a follow-up request can act on a newly created or renamed reminder without re-listing.

## Consequences

- « Modifie le rappel de tout à l'heure » or « décale le rappel du garage » acts in one step with a confirmation card naming the reminder, without re-listing.
- Untrusted outputs (`system.programs`, web pages, files, mails) and failed calls are never replayed.
- Resuming a saved conversation from a previous launch has no in-memory names, so the model lists again as before.
- `PROTOCOL_VERSION` goes to 91 (`PermissionReason::EarlierId` / `"earlier_id"`), with an explanatory note on the HUD approval card.
- Adding a new built-in plugin that returns `_meta["jarvis/names"]` requires zero core changes.

## Considered and rejected

- **Replaying the full tool result text.** Stale dates, times and lists would be repeated as current facts (JAR-494), and free text cannot be parsed reliably (`plugins/AGENTS.md`).
- **Keeping built-in plugin replayed ids read-only.** Follow-up edits to reminders or notes would still have to list again on every turn.
- **Accepting modifications on replayed ids without a card.** A stale or misremembered object could be changed silently when the tool is set to « Toujours ».

## Sources

- [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), [ADR-0112](ADR-0112-ids-come-from-a-tool.md), [ADR-0166](ADR-0166-answer-written-by-a-plugin.md), [ADR-0180](ADR-0180-earlier-ids-to-read-again.md).
- Linear: JAR-457, JAR-494.
