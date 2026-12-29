# ADR-0046: The plugins' MCP servers are reached through a port, with rmcp in an adapter crate

- Status: Proposed, amended by [ADR-0169](ADR-0169-turn-language-in-tool-call-meta.md) and [ADR-0182](ADR-0182-reminders-check-what-the-user-said.md)
- Date: 2026-12-07
- Tickets: JAR-173 (parent JAR-7)

## Context

A plugin's engine side is an MCP server, a child process reached over stdio with `rmcp` ([ADR-0004](ADR-0004-built-in-plugins-as-mcp-servers.md)). The spec puts the `ToolRegistry` and the `PluginHost` in the core (§6.2, DCD), and the agent loop already reaches the tools through the core's `ToolExecutor` port ([ADR-0015](ADR-0015-agent-loop-ports-and-guards.md)). The core starts no process and reads no file ([ADR-0023](ADR-0023-core-without-system-access.md)), and depends on `jarvis-protocol` only.

`jarvis-model` already starts `llama-server` so that it dies with Jarvis, with its whole tree, on each system (job object, process group, `PR_SET_PDEATHSIG`; ADR-0013, ADR-0020, AGENTS.md). A plugin's server needs the same, with its standard input and output as pipes.

`rmcp` 3.12 (Apache-2.0, Rust 1.88) has a child process transport, `TokioChildProcess`, on `process-wrap`; its drop only kills the leader, which AGENTS.md's rule « Kill a Unix process group yourself on drop » found unsafe. Its defaults pull `chrono`, which RUSTSEC-2026-0543 keeps out of the build (rmcp's README, « Building without chrono »).

## Decision

1. **A port in the protocol**, `McpLauncher` and `McpSession` (`jarvis-protocol/src/mcp.rs`): start a plugin's server and list its tools; call a tool with the turn's id in `_meta["jarvis/turnId"]`, a cancel telling the server (`notifications/cancelled`); learn when the server stopped (`ProcessExit`, its status apart from its last error line, which is never logged); stop it. A plugin's notices reach the core through a bounded `mpsc::Sender` the core gives at start: the client sends with `try_send` and drops and logs a notice past it ([ADR-0029](ADR-0029-bounded-engine-queues.md)).
2. **An adapter crate, `jarvis-plugins`**, implements the port with `rmcp`'s client over the `(stdout, stdin)` pair (`transport-async-rw`), not its child process transport. One task per server watches the process and the connection: whichever ends first, it kills what is left, then publishes the `ProcessExit`; dropping the session stops the server. A dropped `tools/call` future sends `notifications/cancelled` (rmcp's `AbandonedRequestGuard`). `rmcp` comes without its default features in the workspace; each crate lists its own (`client`, `transport-async-rw` here; `server`, `transport-io` for a plugin).
3. **`jarvis-process`**, a crate of its own, holds the child processes that die with Jarvis, moved from `jarvis-model` unchanged: `jarvis-model`'s `SystemLauncher` and `jarvis-plugins` both start their child with it, `Pipes::Drained` for llama-server, `Pipes::Stdio` for an MCP server.
4. **A plugin's words never reach the logs.** rmcp 3.12 logs every notification it receives at `info` (a notice's text included), its peer's error messages at `warn` and each request at `debug`: the logger lets only its `error` lines through, whatever `RUST_LOG` says (`jarvis-storage`'s `quiet_mcp`). An rmcp error is logged, and given as a `failed` reason, by its kind or JSON-RPC code (`jarvis-plugins`' `describe`), never its message; the model still reads the plugin's answer.
5. **A test plugin, `plugins/echo`** (`jarvis-echo`, never shipped): its integration tests run `jarvis-plugins` against it as a real child process (tools, turn id, cancel, notice, crash with its last error line, stop).
6. **The core's `ToolRegistry` and `PluginHost`** (JAR-174): the registry implements `ToolExecutor` over `McpLauncher` and tells the host when a server stops on its own; a stop the host asked for is told apart there, by the host's own token, so the adapter reports the real exit status. The host starts each enabled plugin on its own task, watched for a panic, restarts it three times after a crash or a start that fails or takes more than `PLUGIN_START_LIMIT` (30 s, proposed), then gives it up with a notice. The application wires `StdioLauncher` (JAR-175).

## Consequences

- `jarvis-core` stays without process code and without `rmcp`: its tests use a fake `McpLauncher`.
- `jarvis-model` lost `process-wrap` and `libc`; its process tests still run through `SystemLauncher`, now on `jarvis-process`.
- The launcher sets no time limit on a start; the core's host does (`PLUGIN_START_LIMIT`).
- A tool's progress notifications are not relayed yet (`EngineEvent::ToolProgress` has no source).

## Sources

- [rmcp 3.12.1](https://docs.rs/rmcp/3.12.1): `ServiceExt::serve_with_ct`, `Peer::call_tool` (cancel on drop), `ClientHandler::on_custom_notification`; README « Building without chrono ».
- Project specification §6.4 and §6.7; spec v2 §6.4 (notices, `_meta["jarvis/turnId"]`).
