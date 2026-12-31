# ADR-0222: The model opens attached files itself

- Status: Proposed; supersedes points 3 and 4 of [ADR-0126](ADR-0126-attached-files.md) and the last sentence of its point 11; the note on files opened earlier, kept here, is dropped by [ADR-0226](ADR-0226-general-rules-only-in-the-prompt.md); « it may be asked again » in its consequences superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-31
- Ticket: JAR-871

## Context

The core opened every attached file before the model read the request, with the first tool by name whose manifest listed its kind. It added one of six instructions to the request, refused to open an attached image again, and took the tools out when the model insisted. The developer asked for these to be removed, with no replacement and no measure.

## Decision

1. **The core opens no attached file.** The request holds what the user wrote and a list of the files, each with its path and its type (the extension of its name), as JSON and with no instruction. Files sent alone are that list alone.
2. **The model calls the tool it wants**, judged by the gate like any other call. What a file holds is the result of that call, never the user's words, and its output is text from outside (ADR-0030). The list is still not taken for the user's words (`agent/given.rs`).
3. **Opening an image again is a call like any other**, within the 12 steps and the stop on repetition.
4. **What only served the opening goes**: the message Jarvis said for an image nobody could open, and the reading of an answer as one that tells about files the core opened (its quotes and its « j'ai ouvert »).

## Consequences

- The model may forget to open an attached file, and answer beside it.
- An image is one step away: the request holds no picture until the model asks for it.
- With a model that has no vision projector, Jarvis no longer says that it cannot see an attached image, and a call that returns one may fail the turn, as a screen capture does.
- An answer that tells a change read in a file (« le document a été modifié ») is checked like any answer after a read: it may be asked again.
- Reading a long file in parts, and the note that has the files of an earlier request opened again, are unchanged.
- The extensions a manifest lists in `opens` no longer choose anything: the list only says that the tool's path argument names the file a call reads.
