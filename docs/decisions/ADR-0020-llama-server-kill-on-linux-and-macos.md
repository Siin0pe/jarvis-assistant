# ADR-0020: Killing llama-server on Linux and macOS

- Status: Accepted
- Date: 2026-12-04
- Tickets: JAR-49, JAR-71
- Supersedes: the llama-server process item of [ADR-0014](ADR-0014-windows-linux-macos.md)'s state of the port, and its statement that the launcher tests run on Windows only

## Context

[ADR-0013](ADR-0013-model-server-supervision.md) asks that llama-server never outlive Jarvis: it
holds the model in VRAM. On Windows a job object kills llama-server and every process it starts,
even after a crash of Jarvis ([ADR-0017](ADR-0017-reuse-libraries-for-sse-and-processes.md)).
[ADR-0014](ADR-0014-windows-linux-macos.md) recorded that on Linux and macOS only llama-server
itself was killed, when its handle was dropped or killed, that it outlived a crashed Jarvis, and
that the launcher tests ran on Windows only. JAR-49 ported the guarantee; no ADR recorded it.

Unix has no job object. tokio's `kill_on_drop`, which `process-wrap`'s `KillOnDrop` sets, kills
the child alone, not what it started. Linux can ask the kernel to send a signal to a child when
its parent dies (`PR_SET_PDEATHSIG`, [prctl(2)]), but the signal is tied to the *thread* that
started the child, not to the process. macOS has no equivalent.

## Decision

`SystemLauncher` (`crates/jarvis-model/src/process.rs`) keeps starting llama-server through
`process-wrap` with `KillOnDrop`, and adds per system:

1. **Linux and macOS** (`process/unix.rs`): llama-server leads its own process group
   (`ProcessGroup::leader()`). Dropping the process handle, or `ServerProcess::kill`, sends
   `SIGKILL` to the whole group, so llama-server and every process it started die. `process-wrap`
   kills the group on `start_kill` but not on drop, so the handle's `Drop` does it.
2. **Linux** (`process/linux.rs`): `process-wrap`'s `PropagateThreadDeath` sets
   `PR_SET_PDEATHSIG` to `SIGKILL` in the child, then checks that the starting thread still runs,
   so a child whose parent died before the setting took effect fails to start. The kernel then
   kills llama-server when Jarvis dies, even when Jarvis is killed or crashes. Because the signal
   follows the starting thread, llama-server is started from one dedicated thread
   (`llama-server-starter`), created on the first start and living as long as Jarvis; a tokio
   worker or blocking-pool thread may end long before Jarvis. A panic during a start becomes that
   start's error instead of ending the thread, and a start whose caller stopped waiting is killed.
   The signal is not inherited: a process llama-server started would outlive a crashed Jarvis;
   llama-server starts none.
3. **macOS: degraded, documented, never promised.** The system has no way to kill a child when its
   parent dies. Dropping or killing the handle kills the group, as on Linux, but after a killed or
   crashed Jarvis llama-server keeps running, and keeps its memory, until it is killed by hand.
4. Windows' `CREATE_NO_WINDOW` has no equivalent on Linux and macOS: a program started there opens
   no window, and its output goes to the pipes Jarvis reads.
5. **Launcher tests per system**: the Windows tests use `cmd`; on Linux and macOS, tests with `sh`
   check the exit code, the API key and the last error line, `kill`, and that dropping the process
   kills its whole group. On Linux, two more check that llama-server dies when the Jarvis that
   started it is killed with `SIGKILL`, and that it outlives the thread that called `launch`.

## Consequences

- llama-server dies with Jarvis on Windows and Linux, crash included. On macOS it dies with a
  normal stop of Jarvis only; the gap is stated in `SystemLauncher`'s documentation and in
  [docs/architecture.md](../architecture.md).
- Being in its own group, llama-server no longer gets a Ctrl+C typed in the terminal that started
  Jarvis; Jarvis stops it.
- Jarvis holds one more thread on Linux, idle between starts.
- [ADR-0013](ADR-0013-model-server-supervision.md)'s guarantee now holds on Linux; on macOS, only
  without a crash of Jarvis.
- Elsewhere in ADR-0014's state of the port: since JAR-60 the application uses `jarvis-storage`
  (it installs the logger through `jarvis_storage::logs`); `Secrets::system()` is still not
  constructed at startup.

## Sources

- [prctl(2)], `PR_SET_PDEATHSIG`.
- [`process-wrap` 11.0.0 on docs.rs](https://docs.rs/process-wrap/11.0.0/process_wrap/), its
  `ProcessGroup`, `KillOnDrop` and `PropagateThreadDeath` wrappers.
- [JAR-49](https://linear.app/siin0pe/issue/JAR-49), pull request #23.

[prctl(2)]: https://man7.org/linux/man-pages/man2/prctl.2.html
