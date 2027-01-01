# ADR-0232: A malformed call is answered, as often as it happens

- Status: Proposed; supersedes the "one new try per turn" guard of point 3 of [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), the same guard in [ADR-0003](ADR-0003-custom-agent-loop.md) and the single new try of point 2 of [ADR-0112](ADR-0112-ids-come-from-a-tool.md)
- Date: 2027-01-01
- Ticket: JAR-885

## Context

An answer with a malformed call was asked again once, unseen, and a second one failed the turn. The spec (§6.2) gives that single try. The maintainers decided on 2026-12-30 that such catch-ups are removed with no replacement and no measure.

## Decision

1. **Each call of a malformed answer gets an error result with the reason**, as often as it happens in a turn. None of its calls runs. This covers an unknown tool, arguments that are not a JSON object and an id no tool result holds (ADR-0112).
2. **The 12 tool steps bound it**: such an answer counts as a step, then the model says what it did, without tools.
3. **The history sent back stays readable by the model server's template**: arguments that are not a JSON object are sent as `{}`.

## Consequences

- A malformed call costs one more step.
- A model that keeps writing malformed calls runs up to 12 steps before it answers, where the turn failed at the second.

## Sources

- JAR-885; the audit of 29/12, point R34.
- Project specification, §6.2.
