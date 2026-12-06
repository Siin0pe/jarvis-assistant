# AGENTS.md

Instructions for AI coding agents working on this repository. Humans: start with [README.md](README.md).

Jarvis is a local, voice-driven desktop assistant for Windows, Linux and macOS: a Rust core, an agent loop talking to a local llama-server, an offline voice chain, a Tauri 2 + Svelte 5 HUD, and built-in plugins that are MCP servers.

## Before you write code

1. Read the Linear ticket (team JAR) and the project specification sections it cites (§x, EF-xx, ENF-xx). The spec is not in this repository: ask for it if a requirement is unclear, never guess a number.
2. Read [docs/decisions/](docs/decisions/) (the ADRs) and the section of [docs/architecture.md](docs/architecture.md) for the part you touch. ADRs are binding.
3. Open leads in [docs/research/](docs/research/) are **not** decisions: prototype before relying on them.

## Commands

Run from the repository root. All must pass with **zero warnings** before you push.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo nextest run --workspace --all-features   # tests, as CI runs them; also regenerates the TypeScript bindings
cargo test --doc --workspace --all-features     # doctests (nextest does not run them)
cargo doc --workspace --no-deps --all-features
npm run check                           # svelte-check on the HUD
npm run tauri dev                       # run the app
cargo llvm-cov nextest --workspace --all-features --open   # optional: coverage report, informative only
```

Requirements and every other command: [docs/setup.md](docs/setup.md).

## Checklist for every change

Go through it for the change and for the code it touches, before you push. A reviewer will. Each item points to the rules below that it sums up.

- **Safe**: input from the model, the webview, a file or a plugin is parsed into types with `deny_unknown_fields`; a security check fails closed on what it did not see, and compares paths canonical and case-insensitive; no secret, token or user content in a log; no `unwrap`/`expect` outside tests; a stored value Jarvis cannot read is an error.
- **Concurrent**: no blocking I/O on an async thread or under a lock; no lock held across a wait someone may cancel; every queue bounded, with what happens when it is full; every spawned task has an owner, a span when it belongs to a turn, and a guard when it owes an end event; order kept where commands depend on each other.
- **Fast**: nothing copied that grows; nothing redone per event that can be built once; no polling where a notification exists; no allocation in the audio callback.
- **A library before code**: search crates.io and docs.rs before writing a parser, a protocol, an OS wrapper or a concurrency primitive. Check the crate is stable and maintained, its `rust-version` against the MSRV, its licenses and those of its features (`cargo deny check`), and read its source for the guarantee you rely on (cancel safety, error instead of panic, kill on close).
- **Ports and adapters**: `jarvis-core` holds use cases and depends on `jarvis-protocol` only; a need of the core is a trait in the protocol, implemented by an adapter crate (`jarvis-model`, `jarvis-storage`, `jarvis-voice`) and wired in the shell (`Jarvis::assemble`). Code for one system sits in a module per system.
- **DDD**: names come from the specification's language; a module is named after its domain role, never after a type; a rule lives with the data it protects (a type that cannot hold an invalid value, not callers that check it); one part reaches another only through a port, a command or an event.
- **Numbers**: from the table below or the specification; a missing one is asked for, with a published default as the proposal and its source.
- **Researched**: when unsure of a behavior, a default or a practice, search the web and the crate's source, and cite it (ADR, rule, doc comment). Never from memory.
- **Proven**: every fix has a test, named, that a mutation of the fix makes fail, run on the system where the bug was (WSL for Linux), and the whole local CI passes ([Commands](#commands)).
- **Recorded**: `docs/architecture.md`, the ADRs and this file change in the same pull request; a lesson becomes a rule below.

## Rules that were broken before

Each rule below was violated by generated code once. Check your change against all of them.

**Add to this list yourself, without being asked.** In the same change, add one line here when you:

- fix a bug or a mistake, yours or someone else's;
- are corrected by a review or by the human;
- drop an approach that did not work;
- hit behavior that surprised you: a crate default, a lint that differs between versions, a compiler error with a non-obvious fix.

The line says what to do, then what went wrong. A longer before/after goes in [docs/code-examples.md](docs/code-examples.md). Skip it when a tool already catches the mistake (compiler, clippy, CI), and merge it into an existing rule when one covers it.

- **The core holds no business features** (spec §5, principle 1): orchestration, agent engine, permissions and plugin hosting only. Features such as reminders, mail or agenda go in a plugin under `plugins/`.
- **Use the spec's numbers, never your own.** If you write a timeout, a budget or a latency in code or docs, it must match the table below. If a value is missing there, ask.
- **"Always allow" covers one precise argument value**, never a whole tool that asks for confirmation ([ADR-0010](docs/decisions/ADR-0010-announce-steps-and-validation-levels.md)). Protected folders are refused in every mode, with no way around it ([ADR-0007](docs/decisions/ADR-0007-permission-gate-and-tool-inputs.md)).
- **Never edit an accepted ADR.** A changed decision gets a new ADR that supersedes the old one, and the old one's status says what is superseded.
- **No fake data or invented API behavior.** Verify crate features and versions on docs.rs or the crate's README before using them. Check a crate's defaults in its source before adding a setting or reporting one as missing (rusqlite already sets a 5 s busy timeout). Before stating how the repository is configured, check every source: `main` is protected by a ruleset **and** by branch protection.
- **A write that must survive a crash** goes to a temporary file with a unique name (`tempfile::NamedTempFile`), then `sync_all()`, then `persist`. Without `sync_all()`, a power loss can leave an empty file; with a fixed temporary name, two saves at once lost a file. Windows still refuses two renames over the same file at once: the file's owner serializes its saves ([example](docs/code-examples.md#files-on-disk)).
- **Record one key of a file the user edits, never the whole parsed struct**: `profile.select` and `voice.output` rewrote `config.toml` from `Config`, dropping the user's comments and writing every default the file left out, so a later default would never reach it (found in review, JAR-102). `ConfigStore` edits the key with `toml_edit` after checking the whole file still parses ([ADR-0026](docs/decisions/ADR-0026-voice-output-kept-in-config.md)).
- **Search the ADRs for a value before changing it**: `voice_output: false` in the composition root was ADR-0022's decision, and reading the setting instead made every sentence log a `NoVoice` warning (found in review); a new ADR superseded it.
- **A stored value Jarvis cannot read is an error, never a default.** An unknown enum value or a negative timestamp in the database returns an error; it is not silently turned into `Request` or `0`. Same for files a feature needs: a plugin's unreadable skills folder was turned into "no skills" with a warning, and the plugin ran half-enabled; it is now refused, and so is a plugin with one unreadable or empty skill file (it was skipped with a warning). Review every `unwrap_or*`, `.ok()` and `unwrap_or_default()` for this.
- **When a test fails, find which side is wrong** before changing anything: never bend the test to fit the code, nor the code to fit a wrong test.
- **A fact that changes is updated everywhere.** A new crate goes in the workspace `members` (and in `[workspace.dependencies]` once another crate inherits it), the README layout and the crate table of `docs/architecture.md`; a bumped `PROTOCOL_VERSION` or a renamed field is searched with `grep` across `docs/`, `README.md` and `AGENTS.md`. A dependency whose last use moved out is removed: `thiserror` stayed in `jarvis-core` after its errors moved to the protocol (check with `cargo tree -p <crate>`).
- **Check file length before you finish**: a file past about 500 lines is split as soon as it gets there (see [Module layout](#module-layout)), not in a later change.
- **Doc links survive a move**: link with a full path (`[`Turn`](jarvis_protocol::Turn)`, `crate::StorageError::Io`), and never to a private item; `cargo doc` with `-D warnings` fails otherwise.
- **Clippy differs between versions**: CI runs the latest stable, other contributors may run an older one. A proper noun that `doc_markdown` flags (`SQLite`) goes in `doc-valid-idents` in `clippy.toml`, not in backticks.
- **A port takes the contract's types, never an implementation's**: shared traits and their types go in `jarvis-protocol`. The agent loop's `ChatModel` first used `jarvis-model`'s types and its adapter lived in the core, so `jarvis-core` depended on `jarvis-model` and `reqwest` ([ADR-0015](docs/decisions/ADR-0015-agent-loop-ports-and-guards.md), [example](docs/code-examples.md#ports-and-adapters)).
- **Never copy a value that grows at each step**: build it once, add to it, and move what is not needed any more. The agent loop copied the whole conversation, images included, at each of up to 13 steps of a turn ([example](docs/code-examples.md#iterators-copies-and-moves)).
- **Never hold a lock across a wait that someone may need to cancel**: spawn the work, keep only its cancel token behind the lock, and race every wait of the task with that token (a health check outside `select!` kept `stop` waiting 10 s). `LlamaServerManager::start` held its mutex while the model loaded (up to 120 s), so `stop` and a profile switch had to wait ([example](docs/code-examples.md#async)). `set_voice_output` held its record lock across `tts.stop()` and the disk write, so cutting the voice could wait for a slow disk (found in review): apply the change first, then record the value in use. One exception, by design: the orchestrator's lock is held while an interrupted turn ends (bounded by the engine's 200 ms), so two turns never overlap ([ADR-0016](docs/decisions/ADR-0016-orchestrator-and-event-bus.md)).
- **A test fake keeps the trait's contract, cancel safety included**: the fake `ServerProcess::wait` polled a oneshot again after `select!` dropped it mid-call, tokio panicked in the supervision task, and a test failed 3 times in 5. Clear a finished receiver or handle in the poll it completes. A fake engine sends nothing after its cancel token fires (the `Engine` contract): build a race test inside the contract, with a fake that holds a call open. A fake that logs what it does checks the cancel token and writes its entry under the same lock: the fake audio output logged a sentence before checking `stop`, so a test asserting that nothing plays once `stop` returned could see a sentence that never sounded (JAR-101).
- **Check a request before any side effect it causes**: `profile.select` ended the running turn before finding out that the profile did not exist, so a mistyped name cut the answer in progress (found in review). Validate, then act.
- **A cancelled task checks its token before every side effect it starts**, not only at its waits: one delta completed two sentences and the second was spoken after « stop »; stop the voice again once the task has ended ([example](docs/code-examples.md#async)).
- **A test asserts a measure's value, not only its presence**: `first_word_ms.is_some()` let a wrong origin (the turn's start instead of the end of speech) pass; give the input a known offset and check the range. A mutation must reach the running code: a strong `Arc` cloned in `listen()` and dropped at its end proved nothing; move it into the task. A race test holds the first operation open (`MockSettingsStore::hold_next_save`): with an instant fake store, twenty `voice.output` at once passed with the orchestrator's lock removed (JAR-102). A timing limit sits between what the bug gives and what working code gives, far from both: `plays_one_sentence_right_after_another` allowed half the 150 ms the bug leaves, and a loaded macOS runner measured 76.7 ms with working code; it allows 120 ms.
- **A task that owes an end event gets a guard on its `JoinHandle`**: a panic in the turn's task would have left the HUD waiting for a `turn.ended` that never came. Await the task in a second task and handle `JoinError::is_panic()` (cancel the work, publish the end); `futures`' `catch_unwind` is meant for executors and needs `AssertUnwindSafe`.
- **Wait for an effect before dropping its owner in a test**: a test dropped the orchestrator right after emitting a barge-in, and the listener, holding it weakly, ended without handling it, as designed. Wait for the effect (a count), then drop.
- **Never await a passing state on a `watch` channel**: it keeps only the latest value, so a fast restart replaced `starting` with `ready` and a test waited 5 s for nothing. Wait for something that cannot be missed (a count), then for the final state.
- **Set an environment variable for one test in a child process**: re-run the test binary (`std::env::current_exe()` with `--exact <test>`) with the variable set, never `std::env::set_var` (`unsafe` in edition 2024, and a race with the other tests). The silent session bus test of `secrets.rs` does it; its first fake bus collected `UnixListener::incoming()` into a `Vec` and panicked on `capacity overflow` (an endless iterator), so loop on `accept()`.
- **Run `cmd /C` with one word per argument**: a single argument with spaces is quoted in a way `cmd` misreads, and the command silently did nothing.
- **Prove a process was killed by its timing, not its exit code**: a process killed by closing its Windows job object reported success (code 0), and a test asserting a failure code failed on correct code.
- **Count Windows processes with `sysinfo`, never a PowerShell per check**, and mark a test's process with the whole process id: `Get-CimInstance` started a PowerShell each time and took up to 4 s under load, of a 10 s window; and Windows process ids are multiples of 4, so a marker of `pid % 10000` had 2,500 values and two runs at once got the same one (JAR-74). Check a new dependency's `rust-version` against the MSRV before using it: `sysinfo` 0.39 and later need Rust 1.95, so the test uses 0.38.
- **Parse a format or wrap an OS API with its reference crate, never by hand**: search crates.io and docs.rs before writing a parser or FFI. The SSE decoder missed multi-line `data:` and CR endings (`sse-stream` follows the WHATWG spec); the `unsafe` job object code assigned the process after it started (`process-wrap` starts it suspended); see [ADR-0017](docs/decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md). Read the library's source for the guarantees you rely on (cancel safety, kill on close). The hand-written Markdown filter for the voice missed quotes, images, `<https://…>` addresses, escapes and HTML; `pulldown-cmark` (the parser rustdoc uses) handles them. Small wrappers (`strip_markdown`, `markdown-strip`) were unmaintained or 0.1. The permission gate's hand-written path resolver checked a dangling link's own path, so a link to a file to create in a protected folder passed; `soft-canonicalize` follows it to its target (JAR-8).
- **`#[serde(deny_unknown_fields)]` does not cover a unit variant of an internally tagged enum**: `{"view":"fullscreen","page":"x"}` parsed as `Fullscreen` (serde 1.0.229, tested). Parse model input into a flat arguments struct with `deny_unknown_fields`, then map it to the protocol enum (`jarvis-core/src/ui_show.rs`); a hand-written list of allowed fields was tried first and duplicated the enum's camelCase names.
- **Cancel on drop with `CancellationToken::drop_guard()`**, not a hand-written `impl Drop`: the guard also cancels a turn left behind by a panic. Disarm it to cancel explicitly (`guard.disarm().cancel()`).
- **Declare no feature on a `[workspace.dependencies]` entry that crates narrow**: a member's `features` add to the workspace's (Cargo reference, « Inheriting a dependency from a workspace »). `tokio = { features = ["full"] }` at the workspace made every crate's list useless and hid a bug: the `mock` feature used `tokio::select!` without `tokio/macros`. Check a crate alone with `cargo check -p <crate> --lib` (with and without its features): a workspace build unifies features and hides a missing one.
- **Run blocking I/O off the async threads and outside any lock**: `ProfileStore` and `PermissionStore` write files, and resolving a path reads the file system; the permission gate first resolved and saved inside its async review, under the settings' lock, so the disk held an async thread and every writer. Copy what the work needs (`Arc`s), run it with `spawn_blocking`, then take the lock only to check and apply; save one at a time, each of the latest state (JAR-8). A short call inside an async fn counts too: `jarvis-models` created folders, renamed and read its marker with `std::fs` on a tokio thread; `tokio::fs` runs such a call on the blocking pool (JAR-120). A `Drop` never blocks either, since an async task may drop the value: `Speaker::drop` joined its threads and would have held a tokio thread until a synthesis ended; it only signals, and a `shutdown(self)` documented as blocking waits (JAR-121).
- **Plain data shared between tasks goes behind `parking_lot::Mutex` or `RwLock`**, never `std::sync`'s: the standard ones poison on panic, and the code had 13 `lock().unwrap_or_else(PoisonError::into_inner)` with a helper and a comment each ([ADR-0018](docs/decisions/ADR-0018-profile-manager.md)). Data held across an `.await` still uses `tokio::sync::Mutex`. State read at every step and changed rarely is an `arc_swap::ArcSwap` snapshot: a reader loads it without a lock and keeps a consistent copy across its waits; a writer copies, changes and stores it under a mutex (the permission gate, JAR-8).
- **Stop the work when nobody reads its result**: a turn whose stream was dropped went on asking the model and running tools, its events thrown away by `let _ = events.send(…)`. A failed send is a stop (`Stop::Interrupted`), as a cancel. Write any other ignored `Result` explicitly (`if send(…).is_err() { debug!(…) }`), never `let _ =`.
- **A CI cache key that changes leaves its old entry behind**: `Swatinem/rust-cache` keys on the manifests, lockfile and toolchain, and nothing deletes a superseded key; each Cargo manifest change on `main` added about 4.6 GB, and the repository passed GitHub's 10 GB limit. Measure a new cache with `gh api repos/{owner}/{repo}/actions/caches`; `.github/workflows/cache-cleanup.yml` keeps the newest entry per job and system (JAR-50).
- **A YAML parser drops comments**: compare the raw lines when a check depends on an inline comment such as the action version (`uses: owner/action@sha # v7`).
- **Dry-run a dependency bot's configuration on this repository before relying on it** (`renovate --platform=local --dry-run=lookup`, with Node 24.22+): Renovate reads the locked versions of an npm workspace under the workspace's own `node_modules/`, not the root's hoisted ones, so it would never have moved `@tauri-apps/*` with the `tauri` crate; `rangeStrategy: "bump"` fixed it ([ADR-0019](docs/decisions/ADR-0019-renovate-dependency-updates.md)). With an older Node, run it as `npx -p node@24 -p renovate@<version> -- renovate …`. A rule that sets `groupName` after a preset that also sets `groupSlug` (`group:allNonMajor`) keeps the preset's slug: set both, or the group shares the preset's branch ([ADR-0021](docs/decisions/ADR-0021-quieter-renovate.md)).
- **Test a file rotation with a rotated file held open on Windows**: an antivirus or the indexer can keep a fresh file open for a moment, and Windows then refuses its rename or deletion (os error 32). `file-rotate` 0.9 kept its list of files in memory, lost track after such a failure and panicked in the log writer thread on the next rotation (`assertion failed: old_path.exists()`), so every later line was lost; it failed CI once in a while. `rolling-file`, which renames by fixed names and keeps no list, replaced it; the test holds a file open with `share_mode(FILE_SHARE_READ)`. Write to the rotating file directly in such a test, not through the logger: dropping `tracing-appender`'s `WorkerGuard` waits about 1.1 s at most for its thread, and under load the first version of the test read the files while lines were still being written (it failed 120 times out of 120 in parallel).
- **Kill a Unix process group yourself on drop**: `process-wrap`'s `KillOnDrop` only sets tokio's `kill_on_drop`, which kills the leader, and its `ProcessGroupChild` kills the group on `start_kill` but has no `Drop`. `PR_SET_PDEATHSIG` fires when the *thread* that started the child exits, not the process: a child started from a tokio worker or blocking thread can be killed while Jarvis runs, so start it from a thread that lives as long as Jarvis (`jarvis-model/src/process/linux.rs`).
- **Declare a workspace dependency only when a crate inherits it**: `cargo::unused_workspace_dependencies` only warns and `-D warnings` does not apply to it, so green CI hid `jarvis-model` and `jarvis-storage` sitting unused in `[workspace.dependencies]` since #7 and #10; the CI's Rust job denies the lint for one `cargo fetch`. It is not in `Cargo.toml`: Rust 1.92, the MSRV, does not know `[lints.cargo]` and warned `unused manifest key` in every crate.
- **A task spawned during a turn stays in the turn's span** (`.in_current_span()`, or `.instrument(span)`): `tokio::spawn` starts a task with no span, so the agent loop's lines and its tools' lacked the `turn_id` (ENF-10); the orchestrator calls `Engine::run_turn` inside the `turn` span and the loop spawns with `.in_current_span()`.
- **Tauri's `run` never returns**: `App::run` (and `Builder::run`) end the process with `std::process::exit`, so nothing is dropped after it and the log writer lost its last lines. Build the app and call `run_return`, drop the log guard, then exit with its code.
- **A command from the HUD or the CLI carries only what the user can say themselves**: `turn.submit` took any `UserInput`, so a webview could send a `notice` (read back to the model as Jarvis's own words) or an `action` in a plugin's name without `tool.run`'s check. It carries text only; the core builds voice, action and notice. Put `deny_unknown_fields` on every enum and struct parsed from outside, nested ones included (`UserInput`, `PipeFrame` lacked it). Fill the defaults of a file where the file is read, never with `#[serde(default)]` on a protocol type: on `CoreSettings` it would have let a `settings.update` that left out a field reset it silently; `jarvis-storage` overlays `config.toml`'s keys on the defaults instead (JAR-105).
- **Kill a Unix process group once more right after its leader is reaped**, and still wait when `killpg` fails with `ESRCH` or `EPERM`: once `wait` reaped llama-server, tokio forgets its id, so `kill` and the drop skipped the group and a process it started survived; and macOS refuses (`EPERM`) to signal a group whose only member is a zombie, so `kill` failed before waiting. POSIX does not reuse a group id while the group has a member; `process-wrap`'s group child keeps the id (`jarvis-model/src/process/unix.rs`).
- **A span whose fields every line needs must survive the log filter**: the `turn` span was an `info_span!`, so `RUST_LOG=warn` dropped it, and `jarvis_model=debug` too (a filter that names a target adds no default level, tracing-subscriber 0.3.23), and the warnings of a turn lost their `turn_id` while the tests, capturing at `trace`, saw nothing. It is an `error_span!(TURN_SPAN, …)` and the logger enables it whatever the filter; test a log guarantee under a `warn` filter and a target-only one.
- **Page with a cursor on a unique key, in the listing order**: `history.list` paged by `before_ms` alone, so a session sharing the last listed one's millisecond was skipped; it now pages after an (`updatedAtMs`, `sessionId`) pair, compared as `ORDER BY updated_at_ms DESC, id` sorts. A doc comment says what the code does: `history.list` claimed to search requests and answers while storage searches only the first request's preview.
- **Keep untrusted output in its own field, never folded into a message that gets logged**: llama-server's last error line was appended to its exit reason, which reached a `warn!`, the `info!` of `?health` and the profile switch's error, though ADR-0013 says its output is never logged. `ProcessExit` keeps the status (logged) apart from the line (only in the HUD's `down` reason), and a log line names the state, not its `Debug`.
- **A test that captures logs with `set_default` keeps a second subscriber alive** (`crates/jarvis-model/tests/support/logs.rs`): with a single subscriber, tracing-core 0.1.36 asks only the default of the thread that first reaches a log line, so a line first reached by another test's thread was cached as unwanted and never captured (4 runs in 5).
- **A test value must differ from the machine running the test**: the prompt's system name was tested with `windows`, so on Windows the test passed even with the core reading `std::env::consts::OS` itself; it uses `freebsd`, which no machine of the project runs (JAR-61). Likewise, once the clock is injected every time of a test comes from it: the first word test took its end of speech from the real clock while the orchestrator used the fixed one, and measured 0 ms; it now gives `NOW_MS - 1_000` and checks exactly 1,000 ms.
- **Prove a test fix on the test itself**: run the fixed test by its name, on the system where it failed (WSL for Linux), with a mutation that breaks what it checks; a summary line (`test result: ok`) proved nothing, and an old test that passed on Windows only reached CI (JAR-61). The mutation makes the test fail, never hang: the first test of the shortcuts' bounded queue waited forever for a release once the queue was unbounded (JAR-108); hold only the operation the test is about.
- **Start the model health relay before a command can arrive**: the orchestrator accepts a turn while it knows no model health (`None` is not `Stopped`), so without `relay_model_health` a typed request went to a stopped model; `Jarvis::start` relays first, then starts the model ([ADR-0022](docs/decisions/ADR-0022-composition-root.md)).
- **Check the license of what a crate's features pull in, not only the crate's**: `bzip2` 0.6 defaults to the pure Rust `libbz2-rs-sys` (license `bzip2-1.0.6`) and `reqwest`'s `rustls` feature brings `aws-lc-rs` (ISC), neither allowed by `deny.toml`; `jarvis-models` builds `bzip2-sys` from source (`static`) and uses `native-tls` (JAR-82). Run `cargo deny check licenses` after adding a dependency.
- **Build rubato's FFT resampler with `FixedSync::Both`**: with `FixedSync::Input`, a block that is not a multiple of `rate / gcd(rate, 16 kHz)` (441 at 22.05 kHz) leaves frames waiting inside rubato beyond `output_delay()`, and 22.05 kHz lost 480 samples instead of 160; a hand-written rounding was tried first and copied rubato's own arithmetic. `Both` rounds the block up itself (`capture/resample.rs`). Its delay is exact only for even FFT sizes (44.1 kHz is 0.2 sample off), so test a tone's frequency and level, not its phase.
- **Compare a path with a protected folder or a deny rule case-insensitively** (`unicase`, globset's `case_insensitive`): Windows and macOS ignore case, and `soft-canonicalize` keeps the given case for a path to create, existing folders included, so `.SSH\authorized_keys` passed a protected `.ssh` (JAR-8). Prove a security check with the real adapter, not only with a fake: the fake resolver could not show it.
- **Read a Windows system folder from the Known Folders API** (`known-folders`), never from an environment variable: `SystemRoot` or `ProgramFiles` are set by whatever starts Jarvis, and the first protected folder list trusted them, with hard-coded `C:\` fallbacks (JAR-8).
- **A security check fails closed on what it did not see, and checks a rule where it applies**: a path argument the call left out was skipped (`continue`), so a tool falling back on a folder of its own choice escaped the protected folders; and « allow » on a whole confirmed tool was checked only by `permission.update`, while `permissions.toml` is read before the plugins' policies exist, so the file could hold one. The call is now refused, and the rule is checked against the policy at each call (JAR-8, found by a reviewer).
- **Bound every queue a client fills by not reading**: the event bus gave each subscriber an unbounded channel, so a frozen HUD or an idle CLI would grow Jarvis's memory without limit; one `tokio::sync::broadcast` keeps 1,024 events and tells a late subscriber `Lagged(n)` ([ADR-0027](docs/decisions/ADR-0027-bounded-event-bus.md)). A queue fed from a thread that must not wait (a shortcut press) is a bounded `mpsc::channel` with `try_send`, and a press past it is dropped and logged: the shortcuts' queue was unbounded (JAR-108). Say what happens when it is full, in the doc of its capacity.
- **Make a start failure visible without a console, and refuse a `RUST_LOG` word that is not a level**: a release build on Windows (`windows_subsystem = "windows"`) has no stderr, so an error before the logger existed left no trace; `main` shows it in a native message box (`rfd`), and a panic hook installed after `logs::init` logs panics (Tauri panics in `run_return` when it cannot create its window). `EnvFilter` reads a bare word such as `debg` as a target with every level and then drops the `info` default, so nothing was logged; `logs::filter` refuses it.
- **Give a native library to its build script yourself in CI, checked by SHA-256** (`.github/actions/sherpa-onnx`, ADR-0025): `sherpa-onnx-sys` downloads into `target/` with no checksum and reuses any `lib/` folder there, and rust-cache keeps the folders of unknown `target/` folders but deletes their files, so a restored cache linked against an empty folder. `jarvis-voice`'s build script fails in CI without `SHERPA_ONNX_LIB_DIR`.
- **Read a library's release notes before porting code written for an older major**: Kobi's Piper voice ran on sherpa-onnx 1.13, which phonemized with espeak-ng; sherpa-onnx 2.0 removed espeak-ng (its CHANGELOG, #4055) and ignores `data_dir`, so the same code cannot speak, and its replacement, the `piper-phonemize` crate, is GPL-3.0-or-later, refused by `deny.toml` (JAR-100).
- **Read sherpa-onnx's speech detector frame by frame, and drop its segments**: its `VoiceActivityDetector` queues each finished segment with its audio until someone pops it, so a detector read only through `detected()` would grow without end (its source, 2.0.3); `SileroVad` clears the queue after each frame, as `SpeechDetector` keeps its own history. Its C API (2.0.3) hides Silero's `neg_threshold`: speech goes on above `threshold - 0.15` (`silero-vad-model.cc`), a value we cannot set.
- **Link native libraries built with Rust's C runtime**: the Windows sherpa-onnx libraries of the build script's download use the static one (`MT`) and the linker warned LNK4098; CI takes the `MD` archive. `/NODEFAULTLIB:libcmt` for every Windows binary (`.cargo/config.toml`) left `__chkstk` unresolved in `jarvis-shell`; only `jarvis-voice`'s own binaries get it, for local builds.
- **An instruction in the system prompt agrees with what the core does with the answer**: asking the model to answer in a typed request's language would have had it read by the voice of `Turn::lang`, the setting's language (found in review, JAR-116). The prompt says `Answer in {lang}`, the turn's language.
- **Check a library's limits on the values you give it**: `num2words` 1.2 holds about 40 significant digits and spells a longer number rounded, with no error; `jarvis-bench` spells only what fits in a `u64` and keeps longer numbers as digits. And `serde_json` does not round-trip every `f64` without its `float_roundtrip` feature: a test compares a report read back by its exact fields, not the whole struct.
- **Check a global shortcut library's Linux backend before trusting its `Ok`**: `global-hotkey` 0.8, under `tauri-plugin-global-shortcut` 2.4.1, speaks X11 only; without an X server its thread ends and every `register` still returns `Ok`, and through XWayland a shortcut fires only while an X11 window has the focus. The shell finds a Wayland session (`XDG_SESSION_TYPE`, `WAYLAND_DISPLAY`) or a missing X server (`DISPLAY`) itself and logs that the shortcuts are off (JAR-108).
- **A bench measure is an emission's time after the engine's call returns**, on an injected clock: `kobi-bench` stamped it before the call, so the engine's own time was missing from the delays. `ManualClock` and the fake engine's simulated cost make the delays and the real-time factor of a test exact (JAR-83).

## Numbers from the specification

| What | Value | Source |
|---|---|---|
| First word heard | < 1.5 s median, < 3 s 90th percentile | ENF-01 |
| Idle resources | GPU < 2 %, CPU < 3 % | ENF-02 |
| Turn interruption (barge-in, "stop") | < 200 ms | §6.2 |
| Speech stops after `tts.stop()` or barge-in | < 100 ms | §6.1 |
| Silence after « Jarvis » alone, then back to rest | 8 s (`idleTimeoutMs`) | §6.1; decided 2026-12-05 (JAR-15) |
| Listening after Jarvis spoke, without the wake word | 20 s (`followUpMs`) | decided 2026-12-05 (JAR-15) |
| Conversation paused after silence | 1 min (`autoPauseMs`) | EF-28; decided 2026-12-05 (JAR-15) |
| Agent loop | 12 steps max, 30 s per tool, one retry on a malformed call | §6.2 |
| System prompt | ≤ 2,000 tokens | §6.2 |
| Token count of the system prompt budget test | 1 token per 3 bytes of UTF-8, no tokenizer | decided 2026-12-05 (JAR-116) |
| Context | 32,768 tokens, history summarized past 24,000 | §6.3 |
| Model cold start | < 60 s | §6.3 |
| Model server start | `/health` every 500 ms while loading, 120 s at most, `starting` shown meanwhile | ADR-0013 |
| Model server health | `/health` every 10 s; 3 failed checks in a row or a crash: restart; 3 restarts, then `down`; count reset after 10 min without trouble | ADR-0013 |
| Crashed plugin | restarted 3 times, then disabled with a notice | §6.4 |
| HUD animation | ≤ 30 fps, frozen when hidden | §6.5 |
| Telemetry tick | every 1 s, only while the HUD is visible | §6.7 |
| Log rotation | 10 MB, JSON Lines, 5 files kept (the one being written included) | §6.6; files kept decided by the user, 2026-12-04 |
| Test time limit (nextest) | 30 s per test, then killed; 150 s for the ignored real llama-server test (ADR-0013's 120 s start + 30 s) | decided by the user, 2026-12-04; exception JAR-72 |
| Secret Service connection (Linux) | 5 s, then an error | decided by the user, 2026-12-04 (JAR-63) |
| Events kept for a subscriber that falls behind | 1,024, then `Lagged(n)` | decided by the user, 2026-12-05, from NATS's .NET default ([ADR-0027](docs/decisions/ADR-0027-bounded-event-bus.md)) |
| Shortcut presses waiting for the core | 1,024, then a new press is dropped and logged | chosen 2026-12-06 from QEMU's keyboard queue limit (CVE-2017-8379), at the user's request to follow published practice (`PRESSES_KEPT`, JAR-108) |
| Model download | 30 s to connect, 60 s without a byte received; no limit on the whole download; no automatic retry after a timeout (the next run resumes) | decided 2026-12-05 (JAR-82) |

## Code rules

- Shared types, events, commands and traits live in `crates/jarvis-protocol`. They derive `serde` and `ts-rs`; `cargo test` regenerates `crates/jarvis-shell/src/lib/protocol/`. **Commit the regenerated files** with the Rust change ([ADR-0006](docs/decisions/ADR-0006-typescript-bindings-ts-rs.md)).
- IDs are strings. No integer above 2^53 in anything serialized.
- Every serialized field of `jarvis-protocol` is `camelCase`: `#[serde(rename_all = "camelCase")]` on structs, `rename_all_fields = "camelCase"` on enums. `crates/jarvis-protocol/build.rs` fails the build otherwise, with no exception (the plugin manifest included).
- Input from the model and from the webview is untrusted: parse it into typed structs with `#[serde(deny_unknown_fields)]`, canonicalize paths before checking them, and execute exactly the value that was approved ([ADR-0007](docs/decisions/ADR-0007-permission-gate-and-tool-inputs.md)).
- Never render model or tool data with Svelte's `{@html}`.
- OS-specific code sits behind a trait, in a `#[cfg(windows)]` / `#[cfg(target_os = "linux")]` / `#[cfg(target_os = "macos")]` submodule per system; business code never names a system. Windows is the reference platform; Linux and macOS build and pass the Rust checks, with the gaps listed in [ADR-0014](docs/decisions/ADR-0014-windows-linux-macos.md). Keep all three compiling.
- No `unwrap()` / `expect()` outside tests; every `#[allow]` has a `reason = "..."` (clippy `allow_attributes_without_reason`), never a comment; every public item is documented.
- Errors: `thiserror` in libraries, `anyhow` in binaries; logging with `tracing`.
- Dependencies: stable releases only ([ADR-0008](docs/decisions/ADR-0008-dependency-version-policy.md)). Tauri: the `tauri` crate, `@tauri-apps/api` and `@tauri-apps/cli` share the same major.minor; an `@tauri-apps/plugin-*` package matches its `tauri-plugin-*` crate exactly; `tauri-build` is left to Cargo ([ADR-0011](docs/decisions/ADR-0011-tauri-version-alignment.md)). CI checks it.
- All repository content (code, comments, docs, commit messages) is in English.
- Logs and events of a turn carry its `turn_id` (ENF-10); never log secrets, tokens, or file and mail contents.
- Every new behavior and every bug fix gets a test that fails without the change.
- Storage goes through `crates/jarvis-storage`: no SQL elsewhere, secrets only in the system credential store (`Secrets::system()`), and a released database migration is never edited, a new one is appended ([ADR-0012](docs/decisions/ADR-0012-local-storage.md)).

Worked examples of each rule (errors, docs, ts-rs types, untrusted input, logs, tests, Tauri, Svelte): [docs/code-examples.md](docs/code-examples.md). Read the matching section before writing that kind of code.

## Tauri and HUD rules

- Keep an explicit CSP in `tauri.conf.json`; never set `"csp": null` to silence an error. Keep `"capabilities"` listed, and give a new Tauri plugin only the permission it needs, never a wildcard ([Tauri security](https://v2.tauri.app/security/)).
- The HUD only displays: state comes from core events, actions go back as commands. No business logic in Svelte ([ADR-0005](docs/decisions/ADR-0005-hud-svelte-vite.md)).
- Svelte 5 runes (`$state`, `$derived`, `$effect`); TypeScript strict; import protocol types from `src/lib/protocol/`, never redeclare them.
- Accessibility (ENF-07): real `<button>` / `<a href>` / labelled `<input>`, everything reachable with the keyboard, text contrast ≥ 4.5:1, `prefers-reduced-motion` respected.

## Official references

Code follows these sources. When unsure how to write something, look it up there, not in memory or in a blog.

| Topic | Reference |
|---|---|
| Idioms, errors, tests | [The Rust Book](https://doc.rust-lang.org/book/): [ch. 9, `Result` vs `panic!`](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html), [ch. 11, test organization](https://doc.rust-lang.org/book/ch11-03-test-organization.html) |
| Public API design | [Rust API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html) |
| Standard library | [std docs](https://doc.rust-lang.org/std/) |
| Lints | [Clippy lint list](https://rust-lang.github.io/rust-clippy/stable/index.html) |
| Crates (serde, tokio, thiserror, ts-rs, rmcp…) | Their page on [docs.rs](https://docs.rs/) and their README, for the version in `Cargo.lock` |
| Tauri, Svelte, Vite | [v2.tauri.app](https://v2.tauri.app/), [svelte.dev/docs](https://svelte.dev/docs), [vite.dev](https://vite.dev/guide/) |

API Guidelines items this repository applies:

- **C-GOOD-ERR**: error messages are lowercase, without trailing punctuation (std convention).
- **C-FAILURE**: a public function returning `Result` has an `# Errors` section; one that can panic has a `# Panics` section (enforced by clippy).
- **C-COMMON-TRAITS** and **C-DEBUG**: public types derive `Debug`, `Clone`, `PartialEq`; fieldless enums also `Copy`, `Eq`, `Hash`.
- **C-SERDE**: data types derive `Serialize` / `Deserialize`.
- **C-CASE**, **C-GETTER**, **C-CONV**: RFC 430 casing; no `get_` prefix; `as_` / `to_` / `into_` conversions.
- **C-CUSTOM-TYPE**: an argument whose meaning is not obvious gets an enum or a struct, not a `bool` or an `Option`. A `bool` stays fine for an on/off setter whose name says it (`set_nodelay(bool)` in std).
- **C-CRATE-DOC** and **C-EXAMPLE**: a library crate's root doc has an example that compiles and runs as a doctest.
- Tests: unit tests in a `#[cfg(test)] mod tests` in the same file; contract tests across the public API in `tests/`.

## Module layout

- One module per domain, named after what it holds: a type goes where someone would look for it (a notice is not a setting).
- Split a file when it mixes domains, or when it passes about 500 lines: move the logic (validation, parsing) into a child module, for example `plugin.rs` + `plugin/validate.rs`.
- File style `foo.rs` + `foo/bar.rs`, never `mod.rs`. Test helpers shared by several test files: `tests/support/<name>.rs`, included with `#[path]` ([example](docs/code-examples.md#tests)).
- A child module never imports its parent's items: state or settings shared by several children go in a sibling module (`manager/state.rs`, `manager/config.rs` in `jarvis-model`), so no two modules depend on each other. Exception: `impl` blocks of the parent's type split by domain (`database/history.rs`), which must name their type.
- A use case never depends on an adapter crate: `jarvis-core` defines a port, the adapter crate implements it, the application wires them (`ChatModel` for `jarvis-model`; the session and memory stores for `jarvis-storage`, JAR-9 / JAR-10).
- Re-export the public types at the crate root with `pub use` in `lib.rs`, so moving a type between modules changes no caller and no generated binding.
- Split by domain or role, never by type: a file holds what belongs together, not one struct or function each. A small module is right when it names a role readers look for: `ports.rs` for what a part needs from outside (`agent/ports.rs`, `orchestrator/ports.rs`), `config.rs` and `state.rs` for what siblings share. A helper used by one module stays in that module. `orchestrator/ports.rs`, one trait, was once folded into `orchestrator.rs` on a literal reading of the old « no module for a single small item »: it broke the `ports.rs` convention and removed the place where the session port of JAR-9 goes, and was put back.

## Git workflow

Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)):

- Branch from up-to-date `main`: `feat/jar-N`, `fix/jar-N`, `docs/…`, `chore/…`. Never a username or Linear's generated branch name.
- Pull request to `main`, squash merge.
- One ticket, one pull request: follow-up work goes to the open PR's branch, never to a second PR.
- Commit and push only when the human asks for it.
- Commits: short [Conventional Commits](https://www.conventionalcommits.org/), footer `Refs: JAR-N` or `Fixes: JAR-N`. No AI co-author or "generated with" lines.
- In the PR, update the status of what you built in `docs/architecture.md` ("planned" → "built").
- Never commit secrets (`.env`, keys, tokens).
