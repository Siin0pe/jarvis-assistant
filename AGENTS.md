# AGENTS.md

Instructions for agents; humans start with [README.md](README.md).

Jarvis is a local, voice-driven desktop assistant: Windows (reference) and Linux in CI, macOS portable ([ADR-0069](docs/decisions/ADR-0069-macos-out-of-ci.md)). It has a Rust core, an agent loop with a local llama-server, an offline voice chain, a Tauri 2 + Svelte 5 HUD and MCP server plugins.

## Before you write code

1. Read the Linear ticket (team JAR) and the spec sections it cites (§x, EF-xx, ENF-xx); never guess a number.
2. Read [docs/decisions/](docs/decisions/) (binding) and the part of [docs/architecture.md](docs/architecture.md) you touch.
3. Open leads in [docs/research/](docs/research/) are not decisions: prototype first.
4. **Read [docs/rules/agent-work.md](docs/rules/agent-work.md)**, then review your diff ([review-before-showing](.claude/skills/review-before-showing/SKILL.md), [Rust Book checklist](.claude/skills/rust-book-review/SKILL.md)).

## Checks are never bypassed

The compiler, clippy, CI scripts and `pre-push` hook keep this repository safe: weakening one to pass breaks the change, it does not fix it.

- **Never skip a check**: no `--no-verify` push or commit, no step removed or made optional in `.github/workflows/`, `.githooks/` or `.github/scripts/local-ci.mjs`, no test hidden with `#[ignore]` ([tests.md](docs/rules/tests.md)). Fix a failing check; install a missing tool.
- **Never weaken a check without the maintainers' explicit agreement in the pull request or the conversation**: no lowered lint, removed protocol rule, new exception entry or downgraded `cargo deny` diagnostic ([.github/AGENTS.md](.github/AGENTS.md)).
- **An exception says why, and goes when it stops applying**: `#[expect(lint, reason = "…")]`, never `#[allow]`; lists fail on an unused entry, and safety or concurrency lints keep their agreement ([.github/AGENTS.md](.github/AGENTS.md)).
- **Report a check you could not run** as not run, never as passed.

## Commands

From the root, `npm run ci` (`.github/scripts/local-ci.mjs`) runs every CI source check; a missing tool fails and says how to install it ([docs/setup.md](docs/setup.md)). All must pass with zero warnings before you push.

```sh
npm run ci                              # the whole local CI, in CI's order
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo nextest run --workspace --all-features
npm test -w jarvis-shell                # HUD tests and theme contrast
npm run tauri dev                       # run the app
```

## Checklist for every change

Five invariants no tool holds, each detailed in the file it names:

- **Untrusted input**: model, webview, file or plugin input is parsed into typed structs with `deny_unknown_fields`; security checks fail closed ([security.md](docs/rules/security.md)).
- **Ports and adapters**: `jarvis-core` depends on `jarvis-protocol` only; a core need is a protocol trait, implemented by an adapter and wired in `Jarvis::assemble` ([code.md](docs/rules/code.md)).
- **No secret or user content in a log** ([security.md](docs/rules/security.md)).
- **A test that fails without the fix** holds every new behaviour and bug fix ([tests.md](docs/rules/tests.md)).
- **Sourced numbers**: thresholds, sizes and speeds come from the spec or [numbers.md](docs/rules/numbers.md), never memory.

## Where the rules are

Each rule lives once in its zone or theme file; open them **before coding**. A `CLAUDE.md` imports the `AGENTS.md` beside it; this table indexes every rule file.

| You touch… | Read |
|---|---|
| Code, tasks, PRs | [code.md](docs/rules/code.md), [agent-work.md](docs/rules/agent-work.md) |
| Locks, queues, cancel | [concurrency.md](docs/rules/concurrency.md) |
| Tests, fakes, measures | [tests.md](docs/rules/tests.md) |
| Security, permissions | [security.md](docs/rules/security.md) |
| CI, lints, release, exceptions | [.github/AGENTS.md](.github/AGENTS.md) |
| Dependencies | [dependencies.md](docs/rules/dependencies.md) |
| ADRs, docs, numbers | [docs/AGENTS.md](docs/AGENTS.md), [numbers.md](docs/rules/numbers.md) |
| Protocol, bindings | [protocol/AGENTS.md](crates/jarvis-protocol/AGENTS.md) |
| Shell, HUD, Tauri | [shell/AGENTS.md](crates/jarvis-shell/AGENTS.md), [src](crates/jarvis-shell/src/AGENTS.md), [src-tauri](crates/jarvis-shell/src-tauri/AGENTS.md) |
| Voice, core, models | [voice](crates/jarvis-voice/AGENTS.md), [core](crates/jarvis-core/AGENTS.md), [model](crates/jarvis-model/AGENTS.md), [models](crates/jarvis-models/AGENTS.md) |
| Storage, processes, bench | [storage](crates/jarvis-storage/AGENTS.md), [process](crates/jarvis-process/AGENTS.md), [bench](crates/jarvis-bench/AGENTS.md) |
| Plugins, plugin host | [plugins](plugins/AGENTS.md), [host](crates/jarvis-plugins/AGENTS.md) |

The design of each part is in [docs/architecture.md](docs/architecture.md), an index of one file per part.

## How rules are kept

A rule says what to do, why and which code, type, check or test holds it, in the present tense; no incident, ticket or date. It keeps its title. A lesson becomes a type, lint or check first, then a rule in the zone or theme file of its family ([agent-work.md](docs/rules/agent-work.md)), then a pattern in [docs/code-examples.md](docs/code-examples.md). An example path starts with `foo` or `x` (`foo.rs`, `x/windows.rs`); a run-time file is not written in backticks.

`node .github/scripts/check-agent-docs.mjs` fails on a duplicate title, link or ADR, a broken reference or cited path, a missing `CLAUDE.md`, a bullet over 500 characters, a file over its byte ceiling, the root over 6 KiB or a chain over 32 KiB.

## Git workflow

Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)): branch from up-to-date `main` as `feat/jar-N`, `fix/jar-N`, `docs/…` or `chore/…`; one ticket, one pull request to `main`, squash merge. Commits are short [Conventional Commits](https://www.conventionalcommits.org/) with footer `Refs: JAR-N` or `Fixes: JAR-N`, no AI co-author or "generated with" line. Update what you built in `docs/architecture/` ("planned" → "built"). Never commit secrets (`.env`, keys, tokens).
