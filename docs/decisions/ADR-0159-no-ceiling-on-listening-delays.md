# ADR-0159: No model ceiling on listening delays; identifier check kept

- Status: Proposed
- Date: 2026-12-26
- Tickets: JAR-615 (points 24 and 32)
- Supersedes: point 2 (the model's delay ceiling) of [ADR-0055](ADR-0055-listening-settings-asked.md); confirms [ADR-0112](ADR-0112-ids-come-from-a-tool.md)

## Context

Two points of the 24 December 2026 audit touch permissions and listening settings (JAR-615):

1. **Listening delay ceiling (point 32).** [ADR-0055](ADR-0055-listening-settings-asked.md) capped the listening delays the model may ask for (`idleTimeoutMs`, `followUpMs`, `autoPauseMs`) at ten times their defaults (80 s, 200 s, 600 s). Since then, [ADR-0083](ADR-0083-rest-and-pause-on-request.md) introduced a non-configurable 5-minute conversation end (`SESSION_END`) that closes the conversation and stops listening without an exchange regardless of any delay, and every sensitive setting change already opens a confirmation card showing the value in seconds. Keeping a separate model-only ceiling duplicated validation and stopped the change notice from offering a spoken undo when the user had set a longer delay on the settings screen.
2. **Identifier check on tool arguments (point 24).** The audit proposed removing the core's check that an identifier argument came from a tool result of the turn (`agent::tool_ids::checked`, [ADR-0112](ADR-0112-ids-come-from-a-tool.md)), on the assumption that plugins refuse unknown ids. In `jarvis.notes`, however, note identifiers are sequential (`n1`, `n2`, `plugins/notes/src/note.rs`), so a made-up id names an existing note, and `notes.update` has no confirmation reason and therefore runs without a card by default ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)). Exempting reminders alone would add code and let earlier turns' tool arguments (`agent/prompt/past_turn.rs`) supply stale ids; removing `ids` from reminders would also drop the reminder's name from its cancellation card (`agent/tool_ids.rs`, `permissions/named_card.rs`).

## Decision

1. **Remove the model's ceiling on listening delays**: `idleTimeoutMs`, `followUpMs` and `autoPauseMs` carry no separate model-only upper bound. `settings.get` no longer sends `atMost`, and the change notice always offers to ask Jarvis to restore the previous value.
2. **Refuse zero and values past the wire/storage integer limit before any card**: `CoreSettings::check` refuses `0` (`SettingsError::NoDelay`) and any delay above `2^53 - 1` (`9,007,199,254,740,991`, `SettingsError::DelayTooLarge`), and `settings_tool::change` runs `CoreSettings::check` before the permission gate opens a card. The `2^53 - 1` bound is the JSON/JavaScript IEEE 754 safe integer limit (`docs/rules/code.md`, also strictly within `config.toml`'s signed 64-bit TOML integer range), not a product ceiling: without it, an approved delay past `2^53 - 1` would round in the HUD (a value near `i64::MAX` rounds past `i64::MAX` and makes every later `settings.update` fail) and a delay past `i64::MAX` would make every later `ConfigStore::save_settings` call fail. Listening timer arming (`ListenController::arm`) also guards `Instant::checked_add` so a huge delay cannot panic on systems whose monotonic clock overflows earlier than `2^53 - 1` ms.
3. **Keep every other guard on listening settings**: point 1 of [ADR-0055](ADR-0055-listening-settings-asked.md) still holds (a confirmation card each time, never « always », in every validation mode, showing the value in seconds); after text from outside in the same turn, « oui » is taken on screen only ([ADR-0030](ADR-0030-untrusted-sources-on-the-card.md), [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)); otherwise a spoken « oui » requires the announcement to be spoken whole ([ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md)); and five minutes without an exchange still close the conversation and stop listening ([ADR-0083](ADR-0083-rest-and-pause-on-request.md)).
4. **Keep `agent::tool_ids::checked` unchanged (point 24)**: no code is removed from [ADR-0112](ADR-0112-ids-come-from-a-tool.md)'s identifier check, for notes or for reminders.

## Consequences

- Approving a card with a long listening delay can keep a listening window open up to the 5-minute conversation end ([ADR-0083](ADR-0083-rest-and-pause-on-request.md)), where the old ceiling refused the model earlier.
- `settings_tool` drops `check_ceiling`, `ceiling_ms` becomes a `delay: bool` display marker, and the change notice drops its ceiling branch.
- Neither `settings.set` nor `settings.update` can store a delay that JSON in the HUD cannot round-trip without rounding or that `config.toml` cannot serialize, and arming a huge delay cannot panic the listening timers.
- `notes.update` stays guarded against a guessed sequential id (`n1`, `n2`) overwriting a real note without a card, and cancellation cards keep naming the reminder.

## Sources

- [ADR-0055](ADR-0055-listening-settings-asked.md), [ADR-0083](ADR-0083-rest-and-pause-on-request.md), [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), [ADR-0112](ADR-0112-ids-come-from-a-tool.md), [ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md).
- TOML v1.0.0 / v1.1.0 Integer specification (64-bit signed integers).
