# ADR-0231: Jarvis says no fixed phrase while it works

- Status: Proposed; supersedes the pause phrase of point 2 of [ADR-0101](ADR-0101-model-pauses-and-stops-itself.md), the wait sentence of point 6 of [ADR-0179](ADR-0179-long-file-read-in-parts.md) and the sentence of `screen.look` in [ADR-0108](ADR-0108-slow-tool-says-its-wait.md)
- Date: 2026-12-31
- Ticket: JAR-883

## Context

The program spoke for the model: « Je me mets en pause. », « C'est un long fichier, je le lis en entier. » and « Je regarde ton écran. ». The maintainers decided on 2026-12-30 that such catch-ups are removed with no replacement and no measure.

## Decision

1. **A pause says no phrase**, asked through `listen.pause` or the short intent request. A `listen.pause` turn ends done, with the model's own words when it wrote some, and the model is not asked again.
2. **A long file read in parts says no wait sentence.** Its step shows the part under way (`tool.progress`). Jarvis still says when it reads only the beginning of a file, or fewer lines than asked.
3. **`screen.look` declares no `slow` sentence.** Its step shows the look on screen. The manifest field stays for a plugin that declares it.

## Consequences

- A long read is silent: a user who does not look at the screen hears nothing until the answer.
- A pause the model words nothing for is only seen on screen.

## Sources

- JAR-883; the audit of 29/12, points R18, R19 and R20.
