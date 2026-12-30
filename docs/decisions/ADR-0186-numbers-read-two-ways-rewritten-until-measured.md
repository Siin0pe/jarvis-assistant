# ADR-0186: A number that reads two ways stays rewritten before the model until a measure shows it is not needed

- Status: Proposed; the word table of point 1 and the refusal of `3.500` superseded by [ADR-0212](ADR-0212-calculation-in-symbols-only.md)
- Status: Proposed; points 2 and 3 superseded by [ADR-0206](ADR-0206-the-model-reads-a-request-as-it-is.md)
- Date: 2026-12-29
- Ticket: JAR-744
- Supersedes: point 7 of [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md)

## Context

The core rewrites each number of a request that reads two ways (`prompt/numbers.rs`, JAR-567), with its own rules on the signs around it. It is a special case in the core, kept or removed on evidence. The error it prevents has been seen: given the right result by the tool, the model still answered 2,500,000 g for « 2,500 kilos » asked in French. No measure on the current models of the catalogue shows that it is gone.

The rewrite was written in point 7 of ADR-0092, beside the calculation it serves. This ADR takes over that point as it stands after [ADR-0171](ADR-0171-remove-keyword-guesses.md) (point 1), and settles the rewrite on its own (points 2 and 3).

## Decision

1. **A calculation is worked out by a library, never by the model** (JAR-567): `system.calculate` hands it to [`calculette`](https://github.com/umzyy77/calculette) (MIT or Apache-2.0), written for Jarvis and kept outside it. Its numbers are fractions, and a root or a sine carries how far it may be from the true value, so a digit it is not sure of is never shown; « = » is exact or rounded as asked, « ≈ » leaves digits out. It knows no language, only the symbols of the SI, ISO 80000, ISO 8601, ISO 4217 and UCUM: the French and English words the model writes are a table here (`calculate/words.rs`), `437 km / 5 heures`, `3h45 * 2`, `2349 + 20%`, and so are the sentences of its errors (`calculate/refusal.rs`). It refuses what reads in two ways, with how to write it: `100 / 5 kg`, `sin(30)`, `20 °C * 2`. A time of day is a place on a circle of 24 hours: `23:40 to 7:15` is 7 h 35 min, `22:15 + 9 h` is « 07:15 the next day », and `7:15 - 23:40`, which goes back in time, is refused with both readings and their results. The time between two times of day has its own tool, `system.duration { start, end, pauseMinutes, times, perHour }`: in an expression the model took 21:15 from 6:00 and lost the night, while fields leave no sign to misplace and need no word of any language (tried in French, English, Spanish and German). When a thing begins or ends has another, `system.when { asked, known, lasts }`: `asked`, said first, keeps the model from taking the hour of getting up for the start of the night, and one tool for both was called less. Its length, depth and sizes are limited, so no calculation hangs. It has no currency rate and says so. The model writes a decimal point, `1.035`, except when it copies the user's thousands: a number such as `3.500` or `2,500` is refused by `calculate.rs`. Published libraries were compared on the same calculations and left out: `fend-core` 1.5.9 needs ten rules against its silent misreadings (`2349,90 * 2` is 469,980, `sin 30` is in radians) and rounds 10.008 to 11; `link-calculator` 0.24.1 reads `sin 30` in radians and converts currencies at a rate written in its code; `cpc` answers 5,516,978 to `2349 - 35% of 2349` and panics on `1 / 0`; `rink-core` and `numbat` do not read `17.5% of 2349.90`; `evalexpr` has an AGPL license and no units.
2. **The core writes a number that reads two ways one way before the model reads the request** (`prompt/numbers.rs`), in the current request and in earlier turns: in French, 3.500 as 3500 and 2,500 as 2,5; in English, 3.500 as 3.5 and 2,500 as 2500. Decimals that end in no zero (`8,125` in French, `8.125` in English) stay as written. It is kept until a measure as in point 3 has no error: without it, the model may take 2,500 kilos in French for two thousand five hundred, and the reverse.
3. **It is removed only after a measure without a single error** (proposed). The rewrite taken off in a local build, each of Qwen3.5-4B, Qwen3.5-9B, Qwen3.8-27B, Qwen4-35B-A3B and Muse-Glimmer-1.5-30B gets 4 typed requests, 10 times each, in a new conversation: « 2,500 kilos en grammes » (2 500 g) and « 3.500 fois 2 » (7 000) with Jarvis in French, « 2,500 kilos in grams » (2,500,000 g) and « 3.500 times 2 » (7) in English. One error, or a model not measured, keeps the rewrite, and the result is written in a new ADR.

## Consequences

- Where the number is rewritten, the model does not see it as the user wrote it; the request shown and stored keeps it.
- The model still reads it as written where a sign other than `(`, `«` or `"` comes before it (`€2,500`, `-2,500`), where `-`, `/`, `_`, `@`, `:` or a digit follows it in the same word (`2,500/kg`), in the request that goes with the parts of a long file (`agent/run/long_file.rs`), and in a recalled memory (`prompt/this_request.rs`).
- Another sign that reads two ways is added to `prompt/numbers.rs` and its tables by language.
- The refusal of `3.500` by `system.calculate` (`calculate.rs`) stays, whatever the measure says.
- Not measured: how often each current model errs without the rewrite. The measure of point 3 covers neither a number of an earlier turn or of a recalled memory, nor a model the user brings.

## Sources

- JAR-744, JAR-567.
- [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), [ADR-0171](ADR-0171-remove-keyword-guesses.md).
