# ADR-0212: a calculation is written in figures and symbols only

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-831
- Supersedes: the word table of point 1 of [ADR-0186](ADR-0186-numbers-read-two-ways-rewritten-until-measured.md), and the refusal of `3.500` in its consequences

## Context

`system.calculate` translated French and English words into the symbols `calculette` reads, and a regex refused a number such as `3.500` or `2,500` as copied from the user.

## Decision

1. **`calculette` is given the expression as written, with no word table; only an added time, `+ 2:35`, is still written `+ 2 h 35 min`.** A word is refused with its reason, « unknown word: of ». The tool's description asks for signs and unit symbols.
2. **A number is read with a decimal point**, without the refusal of `3.500` and `2,500`.

Both are removed without replacement or measure (developer, 2026-12-30). The library still does the counting, and `system.duration` and `system.when` keep their fields.

## Consequences

- A calculation written in words is refused, even where the model used to write it: « 80 kg to pounds », « 3 fois 2 », « 3 x 2 », « € », « $ », « £ ».
- « 3.500 » copied from a French request is counted as 3.5, and « 2,500 » as 2500.
- Not measured: how often each model writes words, or copies such a number.

## Rejected

- **Typed steps with numbers and units**: a new form of input, outside the ticket.
