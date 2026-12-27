# ADR-0168: Parallel adjacent reads in a plan

- Status: Proposed; supersedes the "one at a time" rule of point 3 of [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md)
- Date: 2026-12-27
- Tickets: JAR-656

## Context

Under [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) (point 3), every allowed call of a model answer's plan ran one at a time, in order. When a user asks Jarvis to check several sources at once—for example the agenda and recent e-mails, or two web pages—running each read sequentially adds their latencies together even though they do not mutate shared state.

At the same time, calls that change state must keep their order relative to one another and to surrounding reads: a read placed after a modification must observe the modified state, not the state before it. In addition, the turn relay (`orchestrator/turn.rs`) previously bound `EngineEvent::ToolSlow` to the single `last_call`, assuming only one tool ran at a time.

## Decision

1. **Adjacent allowed reads in a plan run together in the turn's task.** After the permission gate reviews the whole plan as before, `run_plan` (`crates/jarvis-core/src/agent/run/plan.rs`) groups consecutive allowed calls for which `PlanGate::changes_nothing` is true (`ToolAccess::Reads`, `ToolAccess::ReadsShallow` and `ToolAccess::ChangesNothing` from the tool's manifest, never its name) into a batch and runs them concurrently in the turn's task via `futures::future::try_join_all`, with no detached `tokio::spawn`. Core tools and tools with an unknown effect always return false from `changes_nothing` and stay alone.
2. **Every other call acts as a barrier.** A modification (`ToolAccess::Changes`), a core tool, a tool with an unknown effect, or a refused call runs or is recorded alone: it waits for preceding reads to finish, and following reads wait for it. Two modifications never run concurrently.
3. **Gate review and order of results stay unchanged.** `PlanGate::review` still reviews the whole plan first and only allowed calls run. For each batch, `EngineEvent::ToolResult`, the model's `ChatMessage::Tool` messages, returned images, plugin-written answers (`PlanWords`) and `untrusted_sources` (ADR-0030) are published and recorded in the plan's call order, regardless of which read finished first.
4. **Per-call timeouts and whole-batch cancellation.** Each read keeps its own 30 s `TOOL_TIMEOUT` (spec §6.2); a read that fails or times out does not prevent sibling reads from returning their results. Because all reads run in the turn's task and share its `CancellationToken`, a « stop » or barge-in cancels and drops all running reads together within 200 ms (spec §6.2).
5. **No separate concurrency cap beyond the plan.** No artificial cap is added beyond the plan's calls (no published source backs a fixed number such as 10). Plugins with their own rate limit enforce it across concurrent calls: `jarvis.websearch` keeps its 2 s `Pace` between requests to its search engine (`plugins/websearch/src/pace.rs`).
6. **`EngineEvent::ToolSlow` carries `call_id`.** `EngineEvent::ToolSlow { call_id: ToolCallId, text: String }` (`crates/jarvis-protocol/src/traits.rs`) tags each slow wait sentence with its call id, so `Relay` closes a slow call's wait notice only on that call's own `ToolResult` instead of `last_call`. `EngineEvent` stays internal to the core process (`PROTOCOL_VERSION` is unchanged), and [ADR-0108](ADR-0108-slow-tool-says-its-wait.md)'s rule of at most one spoken wait announcement per turn stands.

## Consequences

- A plan that checks several read-only sources completes in the time of the slowest read rather than their sum, while keeping deterministic result, message and `untrusted_sources` ordering.
- A write or core tool between reads still sees the preceding reads finished and completes before subsequent reads begin.
- Running reads with `try_join_all` inside the turn's task keeps every log line inside the turn's `tracing` span (ENF-10) and leaves no background task behind on cancellation.
- `PENDING_CALLS_KEPT` in [docs/rules/numbers.md](../rules/numbers.md) now reflects that changes run one at a time while adjacent reads run together.

## Sources

- Project specification, §6.2 (turn interruption < 200 ms, 30 s per tool), ENF-10.
- [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) (point 3, "one at a time" superseded here).
- [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md) (`untrusted_sources`), [ADR-0108](ADR-0108-slow-tool-says-its-wait.md) (`ToolSlow`), [ADR-0116](ADR-0116-tool-access-and-parsed-rules.md) (`ToolAccess` / `ToolEffect`), [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md) (wait announcement dismissal).
