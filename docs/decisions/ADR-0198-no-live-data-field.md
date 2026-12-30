# ADR-0198: The manifest has no `liveData` field

- Status: Proposed, supersedes the last sentence of point 3 of [ADR-0171](ADR-0171-remove-keyword-guesses.md)
- Date: 2026-12-30
- Ticket: JAR-807

## Context

[ADR-0171](ADR-0171-remove-keyword-guesses.md) removed the rule that guessed a live figure from the words of a request, and kept the `liveData` manifest policy on the gate and in the protocol. No rule reads it since: the manifest declared, and the protocol carried, something nothing used.

## Decision

1. `liveData` leaves the protocol (`ToolPolicy`, `ToolRules`), the core's gate and the shipped manifests.
2. A manifest that still writes it is refused with `ManifestError::RetiredSurface("engine.tools.liveData")`, so its author sees what to remove.
3. The plugin API line stays `1`. `jarvis.websearch`, the only shipped plugin that wrote the field, raises its version.

## Consequences

- A manifest of API 1 that writes `liveData` no longer loads.
- `PROTOCOL_VERSION` is 98.

## Considered and rejected

- **Accepting and ignoring the field**: a declaration nothing uses is refused, not kept silently.
