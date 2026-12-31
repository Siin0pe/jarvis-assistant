# ADR-0206: the model reads a request's numbers as they are

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-819
- Supersedes: points 2 and 3 of [ADR-0186](ADR-0186-numbers-read-two-ways-rewritten-until-measured.md)

## Context

The core rewrote each number of a request that reads two ways (3.500, 2,500) before the model, in the turn's language, with its own rules on the signs around it. The model did not read what the user had said, and nothing told it.

## Decision

1. **The model reads the request's text as it is**, in the current request and in earlier turns. The rewrite and its tables by language are removed, without replacement or measure.

The calculation stays as in point 1 of ADR-0186: a library works it out. `system.calculate` reads a number as [ADR-0212](ADR-0212-calculation-in-symbols-only.md) says: with a decimal point, refusing neither `3.500` nor `2,500`. No tool, model call or request is added.

## Consequences

- « 2,500 kilos » said in French may be read 2,500: the model may then count with a value a thousand times too large, or the reverse for 3.500.
- A number the model copies into the calculator is counted with a decimal point: « 3.500 » from a French request is 3.5, not 3500. Neither the core nor the calculator guards against it.
- A timer of « 1,500 seconds » or « 3.500 secondes » is refused and nothing is created: the reminders plugin now hears the thousands sign, which it does not read.
- Not measured: how often each model errs.

## Rejected

- **Keeping the rewrite until a measure without an error**, point 3 of ADR-0186: the developer decided to remove it without replacement or measure (2026-12-30).
