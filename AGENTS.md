# AGENTS.md

Instructions for AI coding agents working on this repository. Humans: start with [README.md](README.md).

Jarvis is a local, voice-driven desktop assistant, multi-OS by design: Windows (the reference) and Linux, checked by CI, and macOS kept portable but not checked ([ADR-0069](docs/decisions/ADR-0069-macos-out-of-ci.md)). It holds a Rust core, an agent loop talking to a local llama-server, an offline voice chain, a Tauri 2 + Svelte 5 HUD, and built-in plugins that are MCP servers.


## Before you write code

1. Read the Linear ticket (team JAR) and the project specification sections it cites (§x, EF-xx, ENF-xx). The spec is not in this repository: ask for it if a requirement is unclear, never guess a number.
2. Read [docs/decisions/](docs/decisions/) (the ADRs) and the part of [docs/architecture.md](docs/architecture.md) you touch (an index: one file per part). ADRs are binding.
3. Open leads in [docs/research/](docs/research/) are **not** decisions: prototype before relying on them.
4. **Read [docs/rules/agent-work.md](docs/rules/agent-work.md)**, mandatory for every agent: the ticket and the open pull requests checked first, a change of approach explained first, every proposal with its costs, no personal data outside, and your own diff reviewed before you show it ([review-before-showing](.claude/skills/review-before-showing/SKILL.md), with the [Rust Book checklist](.claude/skills/rust-book-review/SKILL.md)).

## Checks are never bypassed

**Mandatory, for every contributor and every agent, with no exception.** The checks below (the compiler, clippy, the build scripts, the CI scripts, the `pre-push` hook) are what keeps this repository safe; an agent that weakens one to make its change pass has broken the change, not fixed it.

- **Never skip a check**: no `git push --no-verify` or `git commit --no-verify`, no step removed or made optional in `.github/workflows/`, `.githooks/` or `.github/scripts/local-ci.mjs`, no test marked `#[ignore]` to make a run pass. A failing check is fixed; a missing tool is installed (the message names it).
- **Never weaken a check without the maintainers' explicit agreement in the pull request or the conversation**: a lint level lowered or removed (`Cargo.toml`'s `[workspace.lints]`, `clippy.toml`), a rule removed from `crates/jarvis-protocol/build.rs`, a new entry in an exception list (`ALLOWED` of `check-module-cycles.mjs`, `check-file-length.mjs` and `check-prereleases.mjs`, `DEFAULTS_ALLOWED` of the protocol's `build.rs`, `deny.toml`'s `ignore`, `exceptions` and `skip`), or a `cargo deny` diagnostic downgraded. The entry's reason says why the exception holds, and cites the ADR or rule that settles it. Without it, stop and ask.
- **An exception says why, and goes when it stops applying**: `#[expect(lint, reason = "…")]`, never `#[allow]` (clippy `allow_attributes`), so a suppression that suppresses nothing fails the build (`unfulfilled_lint_expectations`); every exception list above fails the same way on an entry that matches nothing. Never `#[expect]` a lint that guards safety or concurrency (`unwrap_used`, `expect_used` outside tests, `disallowed_methods`, `disallowed_types`, `let_underscore_*`, `map_err_ignore`) without the maintainers' agreement. **The rule covers inner attributes too** (`#![expect]` in a test file), although `allow_attributes` only reports outer ones, so a stale file-level exception is caught the same way. What stays `#![allow]` is a `dead_code` in a `tests/support/` module that several test binaries include, each using a different part (an `#![expect]` would be unfulfilled in the one that uses all of it), and five test files whose code is gated by system (`jarvis-process`'s, `profile_add`), where the lint may fire on another system only.
- **Report a check you could not run** (a system you do not have, a tool that cannot install) as not run, never as passed.


## Commands

Run from the repository root. All must pass with **zero warnings** before you push: `npm run ci` (`.github/scripts/local-ci.mjs`) runs every one of them in order, and the `pre-push` hook runs it on each `git push` (`npm install` points git at `.githooks/`).

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo nextest run --workspace --all-features   # tests, as CI runs them; also regenerates the TypeScript bindings
cargo nextest run --workspace --all-features --run-ignored only -E 'package(jarvis-voice) and not binary(stt_model) and not binary(short_words_model) and not binary(pocket_model) and not binary(wake_transcript_model)'   # voice model tests (needs sherpa-onnx.mjs)
cargo test --doc --workspace --all-features     # doctests (nextest does not run them)
cargo doc --workspace --no-deps --all-features
npm run check                           # svelte-check on the HUD
npm test -w jarvis-shell                # the HUD: vitest (components in happy-dom), then the contrast of its two themes
npm run test:bench -w jarvis-shell      # rules of the HUD capture bench's list and of the keyboard walk
npm run build                           # build the HUD
npm run screens -w jarvis-shell        # HUD captures, side by side with the mockups, and GIFs (not in CI)
node .github/scripts/check-module-cycles.mjs   # no module cycle in any library or binary (needs cargo-modules, see docs/setup.md)
node .github/scripts/check-crate-responsibilities.mjs   # each outside crate stays in the module that owns it
node .github/scripts/check-crate-graph.mjs   # a workspace crate depends only on the crates its entry allows
node .github/scripts/check-file-length.mjs     # no Rust file past 800 lines
node --test ".github/scripts/**/*.test.mjs"     # tests of the CI scripts
node .github/scripts/check-unused-dependencies.mjs   # no unused dependency (needs cargo-machete)
node .github/scripts/check-features.mjs        # each feature builds alone (needs cargo-hack)
cargo deny --all-features check -D advisory-not-detected -D license-exception-not-encountered -D unmatched-skip -D unnecessary-skip
npm run ci                              # all of the above, in order, as the pre-push hook runs them
npm run tauri dev                       # run the app
cargo llvm-cov nextest --workspace --all-features --open   # optional: coverage report, informative only
```

Requirements and every other command: [docs/setup.md](docs/setup.md).


## Checklist for every change

Go through it for the change and for the code it touches, before you push. A reviewer will. Each item sums up rules kept in the files of the [index](#where-the-rules-are).

- **Safe**: input from the model, the webview, a file or a plugin is parsed into types with `deny_unknown_fields`; a security check fails closed on what it did not see, and compares paths canonical and case-insensitive; no secret, token or user content in a log; no `unwrap`/`expect` outside tests; a stored value Jarvis cannot read is an error.
- **Concurrent**: no blocking I/O on an async thread or under a lock; no lock held across a wait someone may cancel; every queue bounded, with what happens when it is full; every spawned task has an owner, a span when it belongs to a turn, and a guard when it owes an end event; order kept where commands depend on each other.
- **Fast**: nothing copied that grows; nothing redone per event that can be built once; no polling where a notification exists; no allocation in the audio callback.
- **A library before code**: search crates.io and docs.rs before writing a parser, a protocol, an OS wrapper or a concurrency primitive. Check the crate is stable and maintained, its `rust-version` against the MSRV, its licenses and those of its features (`cargo deny check`), and read its source for the guarantee you rely on (cancel safety, error instead of panic, kill on close).
- **Ports and adapters**: `jarvis-core` holds use cases and depends on `jarvis-protocol` only; a need of the core is a trait in the protocol, implemented by an adapter crate (`jarvis-model`, `jarvis-storage`, `jarvis-voice`) and wired in the shell (`Jarvis::assemble`). Code for one system sits in a module per system. `node .github/scripts/check-crate-graph.mjs` fails on a dependency between workspace crates that its list does not allow, and on an entry that matches no dependency (the graph is in `docs/architecture/overview.md`).
- **DDD**: names come from the specification's language; a module is named after its domain role, never after a type; a rule lives with the data it protects (a type that cannot hold an invalid value, not callers that check it); one part reaches another only through a port, a command or an event.
- **Numbers**: from [docs/rules/numbers.md](docs/rules/numbers.md) or the specification; a missing one is asked for, with a published default as the proposal and its source.
- **Researched**: when unsure of a behaviour, a default or a practice, search the web and the crate's source, and cite it (ADR, rule, doc comment). Never from memory.
- **Proven**: every fix has a test, named, that a mutation of the fix makes fail, run on the system where the bug was (WSL for Linux), and the whole local CI passes ([Commands](#commands)).
- **Recorded**: the part of `docs/architecture/`, the ADRs and the rule files describe the code as it is, in the same pull request; a lesson becomes a check, a type or a rule ([how](#how-rules-are-kept)).


## Where the rules are

Every rule is written once, in the file of its zone or theme. Open the file for the zone you work in and for each theme your change touches **before you write code**. A `CLAUDE.md` beside an `AGENTS.md` imports it, so a tool that loads nested instruction files reads it when you work in that folder; do not count on it, open the file. [docs/rules/README.md](docs/rules/README.md) lists the files and says where a new rule goes.

| You touch… | Read |
|---|---|
| Any code | [Code rules and module layout](docs/rules/code.md) |
| Any task: a ticket, a pull request, a proposal, a review of your own diff | [How an agent works](docs/rules/agent-work.md) |
| A lock, a queue, a task, a timeout, a cancellation | [Concurrency and cancellation](docs/rules/concurrency.md) |
| A test, a fake, a measure | [Tests](docs/rules/tests.md) |
| Input from the model, the webview, a file or a plugin; a permission; a path | [Security and untrusted input](docs/rules/security.md) |
| A stored value, a default, a file the user edits | [Stored data, defaults and files](docs/rules/data-and-config.md) |
| CI, a lint, a dependency, a doc, a commit | [Checks, CI, dependencies, documentation](docs/rules/build-and-docs.md) |
| A duration, a threshold, a size, a speed | [Numbers and the reference machine](docs/rules/numbers.md) |
| A library or a tool you are unsure of | [Official references](docs/rules/references.md) |
| The HUD (Svelte, TypeScript), Tauri, the window, the tray | [crates/jarvis-shell/AGENTS.md](crates/jarvis-shell/AGENTS.md) |
| The voice chain (capture, AEC, wake word, recognition, synthesis) | [crates/jarvis-voice/AGENTS.md](crates/jarvis-voice/AGENTS.md) |
| The core (orchestrator, listening, events, permissions, agent loop) | [crates/jarvis-core/AGENTS.md](crates/jarvis-core/AGENTS.md) |
| The model server | [crates/jarvis-model/AGENTS.md](crates/jarvis-model/AGENTS.md) |
| Installed models, `models.lock` | [crates/jarvis-models/AGENTS.md](crates/jarvis-models/AGENTS.md) |
| Storage (SQLite, FTS5, files of the configuration) | [crates/jarvis-storage/AGENTS.md](crates/jarvis-storage/AGENTS.md) |
| Child processes | [crates/jarvis-process/AGENTS.md](crates/jarvis-process/AGENTS.md) |
| The bench | [crates/jarvis-bench/AGENTS.md](crates/jarvis-bench/AGENTS.md) |
| Plugins and MCP servers | [plugins/AGENTS.md](plugins/AGENTS.md) |

The design of each part is in [docs/architecture.md](docs/architecture.md), an index of one file per part.

## How rules are kept

A rule says what to do and why it holds, in the present tense, and names the code, type, check or test that holds it. The story of a fix belongs in its commit and its pull request, not in a rule.

When a change teaches something (a bug fixed, a review correction, an approach that does not work, a crate default or a lint that behaves unexpectedly), keep the lesson in the same change, in this order:

1. a type that cannot hold the wrong value, a lint or a check, so a tool refuses the mistake;
2. otherwise a rule in the file of its zone or theme ([where](docs/rules/README.md#adding-a-rule)), merged into the rule of its family when one exists;
3. a longer pattern goes in [docs/code-examples.md](docs/code-examples.md), as right code, or as wrong code labelled as wrong with the hazard it carries.

`node .github/scripts/check-agent-docs.mjs` fails on a rule written twice.

## Git workflow

Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)):

- Branch from up-to-date `main`: `feat/jar-N`, `fix/jar-N`, `docs/…`, `chore/…`. Never a username or Linear's generated branch name.
- Pull request to `main`, squash merge.
- One ticket, one pull request: follow-up work goes to the open PR's branch, never to a second PR.
- Commit and push only when asked.
- Commits: short [Conventional Commits](https://www.conventionalcommits.org/), footer `Refs: JAR-N` or `Fixes: JAR-N`. No AI co-author or "generated with" lines.
- In the PR, update the status of what you built in its part of `docs/architecture/` ("planned" → "built").
- Never commit secrets (`.env`, keys, tokens).
