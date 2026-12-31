# ADR-0182: The reminders check what the user said

- Status: Proposed, decision 1 amended by [ADR-0191](ADR-0191-hears-request-capability.md); « backs no claim of an action » superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-29
- Ticket: JAR-715
- Amends: [ADR-0046](ADR-0046-plugin-servers-client.md) (a tool call's `_meta` to `jarvis.reminders` also carries `jarvis/said`), on the model of [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md)

## Context

A model writes a day the user never said, another number or unit for a delay, or the end of a timer it worked out itself (JAR-526). The core checked this before running a reminder call, then the plugin read the same words again to count the date: about 5,000 lines, the unit, number and day lists twice, and reminder rules in a core that holds no business feature.

## Decision

1. **The core sends the user's words to `jarvis.reminders`, and to no other plugin or connection**, on each call of the model: `_meta["jarvis/said"]` (`MCP_META_SAID`), a list of `SaidTurn`, the newest first: the message without the names of attached files, the last text of Jarvis before it, the questions it answers, and whether a reminder tool ran for it. The model's arguments and the HUD wire do not change. The names of the changing tools and the plugin's id stay in the core for this.
2. **The plugin holds every check** (`plugins/reminders/src/given.rs`), before its own rules: day, delay number and unit, change of a running timer. `said_length` moves into the plugin.
3. **A call with `daySaid` or `timeSaid` and no words is refused.** The reminders window sends neither.
4. **The plugin writes the time added, taken off or given whole**, from the user's words, instead of refusing the call for the model to write it again. It does the same for a day that counts from another one (« la veille »), and for the day and hour the model left out of a request that says both in one go: told to call again, it did not.
5. **The same time is added once a turn to a reminder**, by `_meta["jarvis/turnId"]`, checked and recorded under the reminders' lock, kept in memory only.

## Amendment: the model gives codes, the plugin counts the date (JAR-708)

`reminders.create` and `reminders.update` no longer ask the model for `at`. They take `day` under the code `reminders.list` already reads (`today`, `tomorrow`, `+3`, `thursday`, `2026-12-31`) and `time` as `15:00` or an ISO 8601 duration (`PT10M`); one function reads the code for the three tools (`day_code.rs`), and `at` stays for the window. A code holds in any language, so no word list is added. A repeat on chosen weekdays starts on one of them. A date stands as written, so a past one is refused, and a duration is refused beside words that give a day or an hour. The word checks of decisions 2 to 4 still stand over the codes: a list goes only once a measure shows it is not needed. The trade-off: a request the model translates wrong cannot be told apart, and Jarvis says the date kept.

## Consequences

- Each check exists once. A new phrasing changes the plugin alone.
- A refusal now comes after the permission gate. The plugin marks it `_meta["jarvis/unrun"]` (`MCP_META_UNRUN`): the call stays a failed one for the user and, as before the gate, backs no claim of an action. The core reads the mark on a failed result of `jarvis.reminders` alone (`SaidResult`).
- A restart of the plugin forgets the times added in the turn.
- The words reach a plugin process: it keeps and logs none.

## Alternatives considered

- **Merge the files and keep the checks in the core.** The core would still hold reminder rules.
- **Trust `timeSaid` and `daySaid` without the user's words.** The model invents « demain ».
- **A length field the model fills.** It counts and converts wrong.

## Sources

- `crates/jarvis-core/src/agent/said.rs`, `crates/jarvis-protocol/src/said.rs`, `plugins/reminders/src/given.rs`.
