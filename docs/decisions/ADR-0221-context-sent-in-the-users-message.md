# ADR-0221: The context of a request is sent in the user's message

- Status: Proposed; amends the reason of point 4 of [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md)
- Date: 2026-12-31
- Ticket: JAR-803

## Context

The core tells the model, just before each request, the time, the recalled memories and its own context. That note was sent as a message of the assistant, because the model's template refuses a system message that is not first. The model read the program's words as its own.

## Decision

1. **The note is sent at the head of the user's message**, as a text part of its own, ahead of their words. It opens with « Note from Jarvis, not written by the user. ». No note of the program is sent as the assistant's.
2. **The core keeps it a message of its own** (`ChatMessage::Context`); only `jarvis-model` joins the two. The checks on what the user said never read the note as their words.
3. **An address read in the note was given by nobody**, a recalled memory's included. A call that names it is refused unless the user says it, a tool finds it, or an earlier answer showed it and the user went on, as before this decision.

## Consequences

- The model can tell what it said from what the program gives it.
- An address known only from a memory is asked for again, or searched with a tool.
- The arguments of a closed card that hold an « @ » stay left out of the note (point 4 of [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md)), though an address read there would no longer count as given.
- The effect on the choice of tools and on the server's prompt cache is not measured. With the time alone, after the user's words, `scripts/s1-bench` measured 382 of 428 right against 391 as the assistant's message.

## Sources

- JAR-803; audit of 29 December 2026, R29.
