# ADR-0223: An answer is never judged by its words

- Status: Proposed; supersedes the second try of a claimed action or refusal of [ADR-0087](ADR-0087-s1-language-models-measured.md), the claim of point 2 of [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md), the second try and the claim of point 3 of [ADR-0126](ADR-0126-attached-files.md), point 6 of [ADR-0147](ADR-0147-open-windows.md), the claim phrases in the consequences of [ADR-0158](ADR-0158-music-through-the-systems-media-controls.md), « backs no claim of an action » in [ADR-0182](ADR-0182-reminders-check-what-the-user-said.md), « A claimed action is cut » in point 5 of [ADR-0155](ADR-0155-answer-awaited-by-a-plugin.md) and claim detection in point 3 of [ADR-0171](ADR-0171-remove-keyword-guesses.md) and « it may be asked again » in the consequences of [ADR-0222](ADR-0222-model-opens-attached-files.md)
- Date: 2026-12-31
- Ticket: JAR-879

## Context

Lists of phrases read each answer with no tool call. One that said it acted, would act or could not see a screen or a file was cut and asked again, out of sight, then sometimes replaced by « Je ne l'ai pas encore fait. ». The lists missed other wordings and denied right answers.

## Decision

1. **No answer is cut, asked again or replaced because of its words.** The turn ends on the step that calls no tool. The lists and the second try they started are removed, with no replacement.
2. **The receipt says what was done** (ADR-0132): an action has one, an answer that ran nothing has none.
3. **The answer a plugin waits for keeps its second try** (ADR-0155): it rests on the missing call, not on words.
4. The 12 steps, the stop on repetition, the permissions, the cards and the checks on addresses are unchanged.

## Consequences

- A « c'est fait » with no action is no longer caught.
- What the model writes before the turn's first call is shown and said, an announcement included. After a tool ran, the rule of ADR-0118 still holds.
- Not measured: how often an answer claims an action that did not run.

## Sources

- JAR-879; audit of 29 December 2026, L2a and L2c.
