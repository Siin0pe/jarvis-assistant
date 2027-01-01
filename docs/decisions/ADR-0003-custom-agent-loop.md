# ADR-0003: Custom agent loop in Rust

- Status: Accepted; the one retry on a malformed call superseded by [ADR-0232](ADR-0232-a-malformed-call-is-answered-like-any-other.md)
- Date: 2026-12-03
- Tickets: JAR-6

## Context

The agent loop sends the request to the model, runs the tools it asks for, sends the results back, and repeats until the final answer. It could come from an agent framework (for example `rig`) or be written in the core.

## Decision

We write the loop ourselves (`AgentLoop` in `jarvis-core`), behind the `Engine` trait, against llama-server's OpenAI-compatible API.

## Consequences

- No proprietary or pre-1.0 framework in the critical path (`rig` is pre-1.0).
- Short system prompt, so a faster first word on the local model.
- Full control over the tool-call format of the chosen model.
- We own the guards: 12 steps at most, 30 s per tool, one retry on a malformed call, cancellation on barge-in (spec §6.2).
- The `Engine` trait keeps the door open to another implementation if the L0 spike shows the need.

## Sources

- Project specification, §6.2.
