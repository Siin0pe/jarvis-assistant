# ADR-0230: The model words every answer, the receipt shows the recorded date

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-849
- Supersedes [ADR-0166](ADR-0166-answer-written-by-a-plugin.md) and the once-a-turn count of [ADR-0229](ADR-0229-no-plugin-receives-the-users-words.md) (point 3)
- Completes [ADR-0132](ADR-0132-receipt-after-each-action.md)

## Context

The reminders' results told the model what to say and which tool to call next, and the plugin's own sentences replaced the model's. The model reads a result and words the answer itself. The maintainers decided on 2026-12-30 to remove the replacement with no substitute and no measure.

## Decision

1. **No plugin writes the answer.** `jarvis/answer` and `ToolResult.answer` are removed, with the loop's path that said these words in place of the model's.
2. **A result gives facts, an error its reason.** The reminders give the recorded date, the text and the state; a listing of some days says which, and counts the reminders that ring on others. No result and no error says what to answer or which tool to call.
3. **The receipt shows the recorded date.** `reminders.create`, `update` and `snooze` give it, each language's own, in `_meta["jarvis/recorded"]` (a `Localized`, `ToolResult.recorded`). The core adds it to the receipt of a built-in plugin with trusted output, cleaned as a name is, and empties the field before the result is published. The date is written by ICU4X from CLDR, with its day, today's included.
4. **Time added twice is added twice.** `reminders.update` no longer refuses the same change in one turn: two additions asked for are two additions.

## Consequences

- The model may say a wrong date or day. The receipt shows the right one.
- A model that repeats an addition by mistake adds the time twice. Each `reminders.update` result gives the new end, so no two match and only the limit of 12 tool steps per turn bounds it.
- A listing has no receipt, so only the model tells its dates.
- A turn with reminders asks the model once less.
- `PROTOCOL_VERSION` is 106. A published reminders package that still writes `jarvis/answer` has it ignored.

## Sources

- JAR-849.
- `jarvis_core::agent::run::plan`, `plugins/reminders/src/recorded.rs`, `crates/jarvis-core/tests/it/receipts.rs`.
