# ADR-0229: No plugin receives the user's words

- Status: Proposed; the once-a-turn count of point 3 is superseded by [ADR-0230](ADR-0230-the-model-words-every-answer.md)
- Date: 2026-12-31
- Ticket: JAR-848
- Supersedes [ADR-0182](ADR-0182-reminders-check-what-the-user-said.md) and [ADR-0191](ADR-0191-hears-request-capability.md)

## Context

The core sent the user's words to the reminders plugin, whose name the manifest validation held, and the plugin checked and rewrote the model's arguments with word lists. The lists read some languages only, and the model already gives the day and the time as codes (JAR-708). The maintainers decided on 2026-12-30 that lists, catch-ups and corrections are removed with no replacement and no measure.

## Decision

1. **A tool call carries the model's arguments and typed `_meta` fields, never the user's words.** No manifest field asks for them: `hearsRequest` is refused as unknown. `jarvis/said` and `jarvis/unrun` are removed (`a_call_carries_no_word_of_the_user`, `no_tool_can_ask_for_the_users_words`).
2. **The reminders take fields only.** `reminders.create` takes `day`, `time`, `text`, `repeat`, `days` and `timeZone`; `daySaid` and `timeSaid` are gone, and the plugin's word lists with them.
3. **Time added or taken off is a code.** `reminders.update` takes `time` as `+PT5M` or `-PT5M`, which moves the end the reminder has. The same change counts once a turn, by `jarvis/turnId`.
4. **The checks left read fields and stored data**: a missing `time`, or `day` for a monthly or yearly reminder, a past date, time added to a reminder that repeats or has rung, a ringing postponed before it rang.
5. **The reminders file keeps its format.** Every saved reminder and timer is read as before (`every_reminder_and_timer_of_a_saved_file_is_kept`).

## Consequences

- A day, an hour or a length the model makes up is no longer stopped by the user's words. Jarvis says the date kept, so the error is heard.
- A timer is no longer told apart from a reminder: a new one does not say which others still run, and a duration may restart one that has rung.
- A repeat the user asked for and the model left out creates a one-time reminder.
