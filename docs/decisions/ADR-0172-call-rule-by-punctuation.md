# ADR-0172: The call to Jarvis is read by punctuation

- Status: Proposed; the sounds of the half-heard name of point 2 removed by [ADR-0174](ADR-0174-remove-half-heard-name-lists.md); superseded by [ADR-0197](ADR-0197-the-name-heard-is-enough.md)
- Date: 2026-12-28
- Ticket: JAR-733
- Amends: point 2 of [ADR-0080](ADR-0080-wake-by-transcript.md) and point 3 of [ADR-0094](ADR-0094-name-boosted-and-heard.md)

## Context

The call rule `Addressing` (JAR-95, [ADR-0080](ADR-0080-wake-by-transcript.md)) read whether a transcript calls Jarvis or speaks of him with hand-written word lists in French and English: request openers, mention words before and after the name, negations, auxiliaries, subjects and second-person pronouns, with exceptions one by one. Each new turn of phrase needed a word added to a list, and the rule could not say why a name was a call beyond the lists. EF-25 still asks that someone who speaks of Jarvis opens no turn.

## Decision

1. **A call is the name set apart by punctuation.** On the left, since the end of the previous sentence every word is an interjection (any spelling of « oui » or « non » included), or the text before the name ends with a comma. On the right, the text ends or its next character is `.`, `?`, `!`, `…`, `,`, `;` or `:`. Otherwise `Addressing` is `NotACall`. The enum has two variants, `Call { request }` and `NotACall`; mention and doubt merge. The sentence start is computed when the name ends its sentence too, so « Il est tard ? Jarvis. » is a call.
2. **Only the grammatical vocabulary kept** is the interjections, the greetings that become the request when the name stands alone, and the sounds of the half-heard name (`HEARD_ONSETS`, `HEARD_ALONE_ONSETS`, `GLUED`, [ADR-0094](ADR-0094-name-boosted-and-heard.md)). The mention, request-opener, negation, auxiliary, subject and second-person lists are removed; the half-heard name counts only glued, said alone, or followed by a comma. « Est-ce que Jarvis, … » is no longer a case of its own. The request is built as before; `REQUEST_CHARS_AT_HEAD` (400 characters) applies when only interjections or nothing stand before the name in its sentence, `REQUEST_CHARS` (200) otherwise.
3. **No data changes.** The rule stays a pure function read by the listening thread and the bench.
4. **The merge is conditioned on the measure.** The same transcripts read by the previous and the new rule, on the user's recordings (counts only) and on the synthetic corpus of [wake-by-transcript.md](../research/wake-by-transcript.md), must give no fewer wakes on calls and no more false wakes; the bench's traps are compared clip by clip with `main`'s classification. Until it is made, the measure stays in [wake-by-transcript.md](../research/wake-by-transcript.md).

## Consequences

- Expected losses: calls after the name without punctuation (« Jarvis quelle heure… », « Travis quelle heure… »), « Merci Jarvis », « Est-ce que Jarvis, … ».
- No word list of grammar remains to maintain; a new misread turn of phrase is a test in `tests/wake_address.rs`.
- The bench's trap classification follows the rule (`TrapKind::of`), so its counts move with the punctuation rule.

## Sources

- `crates/jarvis-voice/src/wake/address.rs`, `crates/jarvis-voice/src/wake/address/lexicon.rs`, `crates/jarvis-voice/tests/wake_address.rs`.
- `crates/jarvis-bench/src/recordings/score.rs`.
- [ADR-0080](ADR-0080-wake-by-transcript.md), [ADR-0094](ADR-0094-name-boosted-and-heard.md).
