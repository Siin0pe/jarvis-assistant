# ADR-0023: The core reads no file, clock or system name

- Status: Accepted
- Date: 2026-12-05
- Tickets: JAR-61
- Extends: [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) (point 4: the skills) and [ADR-0022](ADR-0022-composition-root.md) (what the shell gives the core)

## Context

After JAR-62, three system accesses were left in `jarvis-core`: the system prompt named the system with `std::env::consts::OS`, the orchestrator read the wall clock with `SystemTime::now()` for the session's and turns' times and the prompt's date, and the agent loop read a plugin's `skills/` folder with `tokio::fs` when the plugin was enabled, then each skill file again at each `load_skill`. A test could not fix the time or the system, and the skills tests needed a folder on disk. JAR-61 asks the shell to give the system's name, a clock a test can fix, and the skills read outside the core, without imposing a `SkillRepository`, with abstractions limited to what the core consumes.

## Decision

1. **The system's name** is a field of `OrchestratorConfig` (`os`), passed to the prompt through `TurnContext`. The shell fills it with `std::env::consts::OS`.
2. **The wall clock** is a port of the core, `Clock` (`orchestrator/ports.rs`, one method, `now_ms`), next to `Profiles`: only the core uses it. The shell implements it, `SystemClock`, and gives it to `Orchestrator::new`. The monotonic clock (`Instant`, for the latencies and the bus's timestamps) stays: it measures, it reads no date a test needs to fix.
3. **The skills are data, not a port**: `PluginEngineSpec` carries `skills: Vec<SkillDoc>` (name and Markdown text, `jarvis-protocol`) instead of a folder path. `jarvis_storage::skills::read` reads a `skills/` folder (every `.md` file, sorted by name; an unreadable folder or file is an error, so the plugin is refused whole). The core keeps the skills in memory: `load_skill` reads no file during a turn, and a skill with no text still refuses the plugin (`EngineError::Skills`), a rule of the core. No plugin is enabled yet: the plugin host (JAR-7) reads the folder and registers the plugin with its skills.

`jiff` stays in the core to turn the clock's time into the user's local date: a computation on the time zone database, not a read of the clock.

## Consequences

- `jarvis-core` has no `std::fs`, `tokio::fs`, `SystemTime`, `std::env` or `consts::OS` left; its `tokio` lost the `fs` feature, and `tempfile` left its test dependencies.
- A test fixes the time (`FixedClock`) and the system (`freebsd`, which no machine of the project runs, so a core that read the real system would fail the test on every machine), and gives skills in memory.
- `Orchestrator::new` takes a `Clock`; `PluginEngineSpec` and `TurnContext` change, which are Rust contracts, not serialized types: `PROTOCOL_VERSION` stays.
- The skills of an enabled plugin live in memory, a few kilobytes of Markdown each.

## Sources

- JAR-61 (Linear) and its acceptance criteria.
- [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), [ADR-0018](ADR-0018-profile-manager.md), [ADR-0022](ADR-0022-composition-root.md).
- [`std::env::consts::OS`](https://doc.rust-lang.org/std/env/consts/constant.OS.html): `windows`, `linux`, `macos`, `freebsd`, among others.
