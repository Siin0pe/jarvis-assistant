# ADR-0166: A plugin may write the answer to the user

- Status: Superseded by [ADR-0230](ADR-0230-the-model-words-every-answer.md)
- Date: 2026-12-27
- Ticket: JAR-660
- Completes: [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) (the loop's guards), [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md)

## Context

`reminders.list` computes each day right, then the model writes the sentence and sometimes says « demain » of a reminder of today. On random lists, 18 reminders out of 192 were told on the wrong day, and 4 out of 192 with the best wording found (JAR-649). A wording lowers the errors; it cannot remove them while the model copies the date.

## Decision

1. A successful result may hold the answer to the user, in French and in English: `_meta["jarvis/answer"]`, a `Localized`, read into `ToolResult.answer`.
2. The model still reads the result and may call another tool: « décale le rappel du garage » lists, then updates.
3. When it calls nothing more, its text is dropped and the loop says the plugins' words. The model is then asked once more, with these words as the start of its own message: it adds what else the user asked (a joke, the result of another tool), or nothing. If it adds nothing and the dropped text ended on a question, that question is said.
4. The words go out before the end of the dropped text when it writes a second line, as it is then telling a list.
5. What a call that only read wrote is left out once the same plugin is called again: « décale le rappel » says the change, not the list. After a plan that did not wholly succeed, the model answers by itself.
6. The answer of a connection, or of a tool whose output is untrusted, is ignored: an outside server never speaks for Jarvis.
7. Dates are written by ICU4X from CLDR, and a list of days by its list formatter. The hour alone means today and any other day has its full date, so no word for a day is written by hand (ICU's relative dates are in `icu_experimental`, which its authors call unstable). The plugin writes only what CLDR does not give: no reminder, noted, already rung, and how often it rings. Each reminder is a sentence, not an item of a list: the model goes on from a list by adding invented items.
8. `reminders.list` takes a word and days (`text`, `from`, `to`). The model gives a day as a word or a date, and the plugin counts it. A word that no reminder holds, or a day that cannot be read, is ignored, and « no reminder » says the days looked at, and the reminders that ring on other days are counted (« Autres jours : 3. »): every reminder is listed or counted, so days understood wrong never hide one.
9. The date of a new or moved reminder is counted by the plugin too when the user gives a weekday alone (« jeudi »), or another day whose words it all knows (« demain », « dans trois jours », « le 3 janvier », with the names of CLDR): the model wrote a wrong one twice in a row, then told it. It refuses what the words do not say: an earlier day for « décale à 10 heures », one single time for « tous les lundis », and ten minutes from now for a reminder still to come.

`reminders.list`, `create`, `update` and `snooze` write their answer. `create` also tells the reminder like it that exists already and the timers that still run.

## Consequences

- A day, a date or an hour of the list and of a confirmation is the computed one, whatever the model writes.
- What the model adds after the words is its own, and is not checked.
- Each such turn asks the model once more. The dropped text took 0.4 to 1.3 s on the reference model.
- The answer leaves the result before the result is emitted: the history and the HUD do not hold it twice.
- Rejected: a second reading of the user's days by a library (`duckling` 0.4, `whichtime`, `dateoxide`). They depend on `chrono`, which the workspace keeps out, and `duckling` read « après-demain » as « demain ».
- Rejected: dropping what the model adds when it holds a date no tool gave. It would drop right answers too (« et c'est quand Noël ? »).
- Rejected: an argument by which the model says that it lists only to tell. On 36 such requests it said so 21 times.
- Rejected: marks in place of the dates, filled by the loop. The model kept them in 14 answers out of 100.
- Rejected: the days counted by the model (`firstDay: 1`). « Demain » was right, and « jeudi » wrong three times out of three; given as words, 88 requests out of 100 had exactly the right filter.

## Sources

- MCP `_meta`: <https://modelcontextprotocol.io/specification/2025-06-18/basic#meta>
- [`icu_datetime` 2.4](https://docs.rs/icu_datetime/2.4.0/icu_datetime/), [`icu_list` 2.4](https://docs.rs/icu_list/2.4.0/icu_list/), [`icu_experimental` 0.7](https://docs.rs/icu_experimental/0.7.0/icu_experimental/), [`jiff-icu` 1.0](https://docs.rs/jiff-icu/1.0.1/jiff_icu/).
