# ADR-0015: Agent loop ports and guards

- Status: Accepted; point 4 (unreadable skills) extended to each skill file by [ADR-0018](ADR-0018-profile-manager.md); the reading of the skills folder moved out of the core by [ADR-0023](ADR-0023-core-without-system-access.md); the session given by value in `TurnContext` replaced by the past turns, shared, by [ADR-0039](ADR-0039-session-manager.md); the "one at a time" rule of point 3 superseded by [ADR-0168](ADR-0168-parallel-adjacent-reads-in-a-plan.md); the "one new try per turn" guard of point 3 superseded by [ADR-0232](ADR-0232-a-malformed-call-is-answered-like-any-other.md)
- Date: 2026-12-04
- Tickets: JAR-46, JAR-44, JAR-7, JAR-8

## Context

The agent loop (`AgentLoop`, ADR-0003) needs the model, the plugins' tools (JAR-7) and the permission gate (JAR-8). The tools and the gate do not exist yet, and the model client lives in `jarvis-model` (ADR-0013). Spec §5, principle 2, asks the core to depend on interfaces only. The spec gives the loop's guards (12 steps, 30 s per tool, one retry on a malformed call) without saying what happens at the limits.

## Decision

1. **The chat contract lives in `jarvis-protocol`**: the `ChatModel` and `AnswerStream` traits and their types (`ChatRequest`, `ChatMessage`, `ChatEvent`, `ChatFinish`, `RequestedToolCall`, `FinishReason`, `ChatError`), like `Engine` and `ModelServer`. They stay inside the core process: not serialized, not exported to the HUD (as `EngineEvent` and `ModelEndpoint`). `jarvis-model` implements it (`LocalModel`: `LlamaClient` at the address of the `ModelServer`). **`jarvis-core` depends on `jarvis-protocol` only, never on `jarvis-model`**; the application wires them together.
2. **Two ports in `jarvis-core`** (`agent/ports.rs`) for parts of the core itself: `ToolExecutor` (list, call, register and unregister the plugins' tools; JAR-7) and `PlanGate` (review the calls of one answer together, ADR-0010; JAR-8). The loop is tested with doubles; there is no "allow all" gate in the code.
3. **Guards**, decided with the user on 2026-12-03:
   - after **12 tool steps**, one last request **without tools** asks the model to say what it did and what is left;
   - **one new try per turn** after a malformed call (unknown tool, arguments that are not a JSON object): the error goes back to the model; a second malformed answer in the same turn fails the turn. None of a malformed answer's calls runs, not even the valid ones, since the plan is incomplete;
   - the calls of one answer are **reviewed together, then run in order, one at a time**; each has 30 s;
   - a call the gate leaves out of its answer is refused, never run.
4. **Core tools**: `load_skill` joins `ui.show` in `CORE_TOOLS`. A plugin tool with a core tool's name is ignored. A plugin whose skills folder cannot be read is refused (`EngineError::Skills`), before any of its servers starts: never enabled half-way.
5. **Interruption**: every wait of a turn (tool list, model request, stream, gate, tool call, skill file) is raced with the turn's cancel token; the stream then ends with `Done { Interrupted }` and nothing after it (tested under 200 ms, spec §6.2).

6. **Dependency direction**, checked with `cargo metadata`: every crate depends on `jarvis-protocol`, which depends on no crate of the project; no cycle between crates or sibling modules. Use cases (`jarvis-core`) express their needs as ports; adapters (`jarvis-model`, `jarvis-storage`) implement the contracts; the application wires them. Shared state of several child modules lives in a sibling module, never in the parent (`jarvis-model`'s `manager/state.rs` and `manager/config.rs`). The one parent-child use left is `jarvis-storage`'s `database/history.rs` and `database/memory.rs`: `impl Database` blocks split by domain, which must name their type.
7. **The domain is not separated from its wire format**, on purpose. `jarvis-protocol` types derive `serde` and `ts-rs`: these derives add no I/O and no runtime coupling, and ADR-0006 asks for one definition per type, shared by the HUD, the CLI, the database and the core. A separate domain crate would duplicate about sixty types and their conversions, and they would drift. `jarvis-protocol` is the shared kernel of the contexts; revisit if a type's stored or sent shape has to differ from its domain shape.

## Consequences

- JAR-7 and JAR-8 implement the two ports without changing the loop; JAR-47 wires `AgentLoop`, `LocalModel`, the registry and the gate.
- `jarvis-core` builds without `reqwest` or the HTTP client.
- `jarvis-model`'s public API lost the chat types, now imported from `jarvis-protocol`.
- Tool images go to the model as a user message after the tool messages: chat tool messages carry text only.
- `jarvis-core` will reach `jarvis-storage` the same way: the session and memory stores (JAR-9, JAR-10) are ports of the core that `jarvis-storage` implements, never a dependency of the core on SQLite.
- Open: the system prompt's token count and a guard for it (S1, JAR-41); a voice-output flag in `TurnContext` if written answers need formatting.

## Sources

- Project specification, §5 (principle 2), §6.2.
- [ADR-0003](ADR-0003-custom-agent-loop.md), [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), [ADR-0013](ADR-0013-model-server-supervision.md).
- The Rust Book, ch. 18.2, [Using Trait Objects to Abstract over Shared Behavior](https://doc.rust-lang.org/book/ch18-02-trait-objects.html): the loop holds `Arc<dyn ChatModel>`, `Arc<dyn ToolExecutor>` and `Arc<dyn PlanGate>`.
