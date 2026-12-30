# ADR-0201: A note is searched by its text

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-799
- Supersedes: the search of point 3 of [ADR-0139](ADR-0139-notes-plugin.md)

## Context

A search split the query into words, dropped a list of French elided words, and kept the notes holding all the others. When none did, the answer told the model what to call next. The developer decided on 30 December 2026 to remove such rules, with no replacement and no measure.

## Decision

1. **`notes.list { query }` keeps the notes whose text contains the query**, spaces around it aside, whatever the case and the accents (`œ` reads `oe`, `æ` reads `ae`).
2. **A blank query lists every note.** A listing stays bounded at 50 notes.
3. **A search that finds nothing says so**, with no instruction.

## Consequences

- A note said in other words is not found: another order, a word left out, another apostrophe (`'` and `’` differ), or another spacing: a listing shows a line break as a space, which the search does not read as one.
- The model can still list the notes without a query and pick one.

## Sources

- [`str::contains`](https://doc.rust-lang.org/std/primitive.str.html#method.contains): whether a pattern is part of a string.
