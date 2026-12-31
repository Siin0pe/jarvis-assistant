# ADR-0220: The notes of a long file's parts are kept as written

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-804
- Supersedes: point 4 of [ADR-0179](ADR-0179-long-file-read-in-parts.md)

## Context

The core kept a line the model wrote about a part only when the part held its numbers and two thirds of its runs of three words. This score of likeness, tuned on an earlier small model, decided which notes the answer rests on, and dropped a good rewording without a trace. The developer decided on 30 December to remove it without a replacement or a measure.

## Decision

1. **The core keeps what the model wrote about a part as written**: no line is judged by its likeness to the part. The score and its settings (`RUN`, `LINES_MAX`) are removed.
2. **The room of a part still bounds it** (`long_file/notes.rs`): what is past it is cut, at a line when it can be, the copied sentences staying before what the part is about. A line the model did not finish is left out.
3. **What the part is about is the first line under `ABOUT:`**. A line without that name counts as a copied sentence.
4. **A line with an e-mail address that the part does not name is left out** (`given/people.rs`): the notes are a tool's result, where an address passes for one a tool found, and a call may then use it.

## Consequences

- A note the model made up can pass, and the answer can rest on it.

## Sources

- JAR-804; audit of 29 December 2026, R26.
