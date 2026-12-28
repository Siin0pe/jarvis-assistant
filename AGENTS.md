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

- **Never skip a check**: no `git push --no-verify` or `git commit --no-verify`, no step removed or made optional in `.github/workflows/`, `.githooks/` or `.github/scripts/local-ci.mjs`, no test marked `#[ignore]` to hide a failure (a helper another test runs with `--ignored` is the one case [tests.md](docs/rules/tests.md) documents). A failing check is fixed; a missing tool is installed (the message names it).
- **Never weaken a check without the maintainers' explicit agreement in the pull request or the conversation**: a lint level lowered or removed (`Cargo.toml`'s `[workspace.lints]`, `clippy.toml`), a rule removed from `crates/jarvis-protocol/build.rs`, a new entry in an exception list (`ALLOWED` of `check-module-cycles.mjs`, `check-file-length.mjs` and `check-prereleases.mjs`, `DEFAULTS_ALLOWED` of the protocol's `build.rs`, `deny.toml`'s `ignore`, `exceptions` and `skip`), or a `cargo deny` diagnostic downgraded. The entry's reason says why the exception holds, and cites the ADR or rule that settles it. Without it, stop and ask.
- **An exception says why, and goes when it stops applying**: `#[expect(lint, reason = "…")]`, never `#[allow]` (clippy `allow_attributes`), so a suppression that suppresses nothing fails the build; every exception list above fails the same way on an entry that matches nothing. Never `#[expect]` a lint that guards safety or concurrency (`unwrap_used`, `expect_used` outside tests, `disallowed_methods`, `disallowed_types`, `let_underscore_*`, `map_err_ignore`) without the maintainers' agreement. The rule covers inner attributes too (`#![expect]` in a test file); `#![allow]` remains only for a `dead_code` in a `tests/support/` module shared by several test binaries and for five system-gated test files (`jarvis-process`'s, `profile_add`), where the lint may fire on another system only.
- **Report a check you could not run** (a system you do not have, a tool that cannot install) as not run, never as passed.


## Commands

Run from the repository root. `npm run ci` (`.github/scripts/local-ci.mjs`) runs every step of the CI that checks the source, in order: a missing tool fails the run and names how to install it. [docs/setup.md](docs/setup.md) has the requirements and the other commands. All must pass with zero warnings before you push.

```sh
npm run ci                              # the whole local CI, in CI's order
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo nextest run --workspace --all-features
npm test -w jarvis-shell                # HUD tests and theme contrast
npm run tauri dev                       # run the app
```


## Checklist for every change

Five invariants no tool holds; each names the file that details it:

- **Untrusted input**: input from the model, the webview, a file or a plugin is parsed into typed structs with `deny_unknown_fields`, and a security check fails closed on what it did not see ([security.md](docs/rules/security.md)).
- **Ports and adapters**: `jarvis-core` depends on `jarvis-protocol` only; a need of the core is a trait in the protocol, implemented by an adapter crate (`jarvis-model`, `jarvis-storage`, `jarvis-voice`) and wired in the shell (`Jarvis::assemble`) ([code.md](docs/rules/code.md)).
- **No secret or user content in a log** ([security.md](docs/rules/security.md)).
- **A test that fails without the fix** holds every new behaviour and every bug fix ([tests.md](docs/rules/tests.md)).
- **Sourced numbers**: a duration, threshold, size or speed comes from the specification or [numbers.md](docs/rules/numbers.md), never from memory ([numbers.md](docs/rules/numbers.md)).


## Where the rules are

Every rule is written once, in the file of its zone or theme. Open the file for the zone you work in and for each theme your change touches **before you write code**. A `CLAUDE.md` beside an `AGENTS.md` imports it, so a tool that loads nested instruction files reads it when you work in that folder; do not count on it, open the file. The table below is the index of the rule files.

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

A rule says what to do and why it holds, in the present tense, and names the code, type, check or test that holds it. It keeps its title wherever it lives, so a search by title finds it. The story of a fix belongs in its commit and its pull request, not in a rule: no incident, no ticket number, no date.

When a change teaches something (a bug fixed, a review correction, an approach that does not work, a crate default or a lint that behaves unexpectedly), keep the lesson in the same change, in this order:

1. a type that cannot hold the wrong value, a lint or a check, so a tool refuses the mistake;
2. otherwise a rule in the zone's `AGENTS.md` when it concerns one zone, or in the theme file of what it protects when several zones share it: a lock → [concurrency.md](docs/rules/concurrency.md); a test → [tests.md](docs/rules/tests.md); untrusted input → [security.md](docs/rules/security.md); a stored value → [data-and-config.md](docs/rules/data-and-config.md); CI, a lint, a dependency, a doc → [build-and-docs.md](docs/rules/build-and-docs.md); code layout → [code.md](docs/rules/code.md); a value → [numbers.md](docs/rules/numbers.md). Search the files for the rule before writing it, and merge into the rule of its family when one exists instead of adding a case that produced it;
3. a longer pattern goes in [docs/code-examples.md](docs/code-examples.md), as right code, or as wrong code labelled as wrong with the hazard it carries.

`node .github/scripts/check-agent-docs.mjs` fails on a rule title written twice, a rule file past its byte ceiling, a missing or non-importing `CLAUDE.md` pair, or a broken link or reference to a heading or a rule title.

## Git workflow

Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)):

- Branch from up-to-date `main`: `feat/jar-N`, `fix/jar-N`, `docs/…`, `chore/…`. Never a username or Linear's generated branch name.
- Pull request to `main`, squash merge.
- One ticket, one pull request: follow-up work goes to the open PR's branch, never to a second PR.
- Commit and push only when asked.
- Commits: short [Conventional Commits](https://www.conventionalcommits.org/), footer `Refs: JAR-N` or `Fixes: JAR-N`. No AI co-author or "generated with" lines.
- In the PR, update the status of what you built in its part of `docs/architecture/` ("planned" → "built").
- Never commit secrets (`.env`, keys, tokens).
