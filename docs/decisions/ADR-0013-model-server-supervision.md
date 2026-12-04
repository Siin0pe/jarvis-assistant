# ADR-0013: Model server supervision

- Status: Accepted; the `unsafe` job object code superseded by [ADR-0017](ADR-0017-reuse-libraries-for-sse-and-processes.md); the kill guarantee on Linux and macOS stated by [ADR-0020](ADR-0020-llama-server-kill-on-linux-and-macos.md)
- Date: 2026-12-03
- Tickets: JAR-5, JAR-43, JAR-6

## Context

ADR-0002 runs `llama-server` as a child process of the core, on 127.0.0.1. The spec (§6.3, ENF-05) asks for a cold start under 60 s on its reference machine, a restart after a crash without losing the session, and a profile switch without restarting Jarvis. It gives no number for the restarts, the health checks or the start timeout, and says nothing about other programs reaching the local port.

## Decision

1. **A `jarvis-model` crate** holds `LlamaServerManager`, the implementation of the `ModelServer` trait, as in the spec's layout (§6.4). The core depends only on the trait. JAR-6 adds the chat client (`LlamaClient`) to the same crate. `ProfileManager` (JAR-43) lives in `jarvis-core`.
2. **Launch.** A profile is refused unless `local` is true, its `baseUrl` is exactly `http://127.0.0.1:<port>`, and `model` / `mmproj` are plain file names present in `<data>/models/`. A port already in use is refused, so another server cannot answer `/health` in place of ours. Arguments: `--host 127.0.0.1 --port <port> --model … [--mmproj …] --jinja --ctx-size <ctxSize> --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --no-webui`. GPU layers are left to llama-server's defaults (`-ngl auto`, `--fit on`), which do what §6.3 asks: every layer on the GPU when it fits, partial offload otherwise.
3. **A random API key at every launch** (32 bytes from the OS), passed through the `LLAMA_API_KEY` environment variable, never on the command line (readable by other processes), never on disk or in logs. Any program of the machine, or a web page, could otherwise use the model on 127.0.0.1. `/health` stays public. The trait gains `endpoint()` (base URL and key) for JAR-6, and `ModelEndpoint`'s `Debug` hides the key.
4. **Supervision numbers**, decided with the user on 2026-12-03 (`Timings::default`):

   | Setting | Value | Why |
   |---|---|---|
   | Start timeout | 120 s | The spec's 60 s is a target on a 16 GB GPU; slower machines must not fail a start that would succeed. The HUD shows `starting` meanwhile |
   | Checks while loading | every 500 ms | |
   | Checks once ready | every 10 s | Negligible against ENF-02 |
   | Failed checks before a restart | 3 in a row | One slow answer only reports `degraded` |
   | Restarts before `down` | 3 | Same rule as plugins (§6.4) |
   | Restart count reset | after 10 min without trouble | Three crashes in a week must not give up |

   A crash is seen at once from the process exit. After `down`, the core tells the user with a notice; a new `start` (settings, voice) tries again.
5. **The trait publishes every change** (`health_updates()`, a latest-value channel like `VoiceLink::levels`), including the ones the server makes by itself, so the core can relay `model.health`. The trait is not serialized: `PROTOCOL_VERSION` is unchanged.
6. **Windows** (ADR-0001, `#[cfg(windows)]` module): no console window (`CREATE_NO_WINDOW`), and every llama-server process joins a job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, so it dies with Jarvis even when Jarvis is killed or crashes, instead of holding the GPU memory. tokio's `kill_on_drop` only covers a clean drop.

## Consequences

- The supervision is tested without llama-server or a GPU through the `Launcher` trait and a fake server; one test against the real server is ignored unless `JARVIS_LLAMA_SERVER` and `JARVIS_TEST_MODEL` are set.
- A profile switch stops one server and starts the other; the session stays in the core (ADR-0002). A start still loading can be cancelled by `stop` or another `start`: the load runs in the supervision task, not under the manager's lock.
- The job object needs `unsafe` Win32 calls, confined to `process/windows.rs`.
- llama-server's output is read but not logged: logs must never hold user content, and whether its default verbosity prints prompts is unchecked. Only its last error line is kept, as the crash reason. The S1 spike (JAR-41) checks its output; logging it can then be reconsidered.

## Sources

- [llama-server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md), read on 2026-12-03: `/health` (503 while loading, 200 when ready, public), `--api-key` / `LLAMA_API_KEY`, `-ngl` (default `auto`), `--fit` (default `on`), `-fa` (default `auto`), `-ctk` / `-ctv` (default `f16`), `--no-webui`.
- [JOBOBJECT_BASIC_LIMIT_INFORMATION](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information): `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
- [tokio `Child::wait`](https://docs.rs/tokio/latest/tokio/process/struct.Child.html#method.wait): cancel safe.
- Project specification, §6.3, §6.4, §6.8, ENF-02, ENF-05.
