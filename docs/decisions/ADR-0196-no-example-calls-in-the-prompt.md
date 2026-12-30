# ADR-0196: The system prompt gives no example call and names no plugin tool or service

- Status: Proposed; the clause on a usual folder's name in point 1 superseded by [ADR-0204](ADR-0204-paths-taken-as-written.md)
- Date: 2026-12-30
- Ticket: JAR-890
- Supersedes: the two calls of the system prompt in point 3 of [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md)

## Context

The system prompt named `files.list`, `system.disks`, mails, the agenda and Drive files, and quoted French requests, even with these plugins off. The developer decided on 30 December 2026 to remove them, with no replacement and no measure.

## Decision

1. **The system prompt gives no example call, no example request and no plugin tool or service of its own.** It still says that a path may be a usual folder's name, and names the accounts from the user's state. The core's own tools stay named.
2. **An address refusal names no service and no business object.** It still says that an address is never guessed.
3. **The rest of point 3 of ADR-0092 stays**: the examples in the tool descriptions of the files and system plugins are not changed here.

## Consequences

- A small model may make fewer good calls. Not measured.

## Sources

- JAR-890.
- [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md).
