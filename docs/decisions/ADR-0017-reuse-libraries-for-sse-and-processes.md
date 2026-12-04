# ADR-0017: Libraries for server-sent events and child processes

- Status: Accepted
- Date: 2026-12-04
- Tickets: JAR-58, JAR-44, JAR-5, JAR-39
- Supersedes: the consequence of [ADR-0013](ADR-0013-model-server-supervision.md) that the job object needs `unsafe` Win32 calls in `jarvis-model`

## Context

`jarvis-model` had two pieces written by hand where a maintained library does the job:

- **Server-sent events** (`chat/sse.rs`, JAR-44): the decoder split the body on line feeds and took each `data:` line as one payload. The [WHATWG algorithm](https://html.spec.whatwg.org/multipage/server-sent-events.html#event-stream-interpretation) joins the `data:` lines of one event and accepts CR, LF and CRLF line endings. It worked only because llama-server sends one line per event.
- **Job object** (`process/windows.rs`, JAR-5): `unsafe` Win32 calls created one job for the launcher and assigned each process to it after it started. A process the child started in between could escape the job.

## Decision

1. **`sse-stream`** reads the chat stream (`SseStream` over `reqwest::Body`, no extra reqwest feature). It follows the WHATWG algorithm and is used by `rmcp`'s HTTP transport. `eventsource-stream`, more widespread, had no release since February 2022.
2. **`process-wrap`** starts llama-server (`CommandWrap` with `KillOnDrop`, and on Windows `CreationFlags(CREATE_NO_WINDOW)` and `JobObject`). It starts the process suspended, puts it in a job with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, then resumes it. `rmcp`, the MCP SDK of the plugins, depends on it, and it covers Linux and macOS with process groups (JAR-39). Only the features used are enabled.
3. **One job per process**, owned by the process handle: dropping the handle, or Jarvis exiting, being killed or crashing, kills llama-server and every process it started. ADR-0013's guarantee is unchanged.
4. `jarvis-model` no longer depends on `windows` directly; `CREATE_NO_WINDOW` is a constant checked against Microsoft's [Process Creation Flags](https://learn.microsoft.com/windows/win32/procthread/process-creation-flags).

Kept after checking: the sentence splitter. `sentencex` (Wikimedia) failed 4 of its 6 test cases.

## Consequences

- No `unsafe` code left in `jarvis-model`.
- Both libraries are checked by `cargo-deny`; their guarantees were read in their source before use: `ChildWrapper::wait` stays cancel safe for `select!`, `SseStream` drops an incomplete last event at the end of the stream.
- Tests: an event on several `data:` lines and CR line endings (they failed with the old decoder); dropping the process kills its whole tree (a `ping` started by `cmd` outlived the old `kill_on_drop` alone).
