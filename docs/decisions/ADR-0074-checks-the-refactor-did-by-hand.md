# ADR-0074: What the refactor checked by hand, and which of it becomes a check

- Status: Accepted (2026-12-20): the crate-graph check is built and all five pending `confirm: true` edges are settled below; the other proposals stay open; the automated check of system `cfg`s superseded by [ADR-0152](ADR-0152-three-ci-checks-removed.md)
- Date: 2026-12-11

## Context

The refactor of project 07 applied a review checklist to every crate (kept outside the repository since JAR-325), and several rules were judged by reading, because no tool checked them. JAR-289 asks for each of them: the tool that would check it, put in place with exceptions that expire (ADR-0041), or the sourced reason not to. The research below read the scripts and configuration of this repository and the tools' documentation named in them; what was not read is said so.

## Decision

| Rule judged by hand | Tool and what was read | Outcome |
|---|---|---|
| A crate depends on another workspace crate only as the architecture draws it (`jarvis-core` on the protocol only; no adapter on the core) | `cargo metadata --no-deps`: each package's `dependencies` carry a `kind` (Cargo reference, « cargo metadata »); `cargo-deny` bans a crate for the whole graph, not an edge between two members (its « bans » section) | **Built**: `.github/scripts/check-crate-graph.mjs` with `check-crate-graph/graph.mjs` (40 entries, each with its reason, development edges apart; **the base is the workspace as found**, and four edges, adapter to adapter or tool to adapter, are marked `confirm: true`: `jarvis-model` → `jarvis-process`, `jarvis-models` → `jarvis-storage`, `jarvis-voice` → `jarvis-models`, `jarvis-bench` → `jarvis-voice`) and `check-crate-graph.test.mjs`, run by the local CI and the two Rust jobs. A new edge fails; an entry whose edge is gone fails. A test shows the mutation « the core depends on the storage » failing |
| No system `cfg` outside a per-system module (ADR-0014) | `check-os-less.mjs` (JAR-290), whose header explains why clippy's `disallowed_macros` and cargo-modules cannot | **Already automated**, nothing to add |
| An outside crate is used only in the module that owns it | `check-crate-responsibilities.mjs` (JAR-272), over the graph of `cargo-modules` 0.28.0 | **Already automated** for the 32 crates of its map (57 entries). Three gaps remain, found by reading the script and left as proposals below |
| Every `tokio::spawn` of a turn keeps its span (`.in_current_span()`, AGENTS.md) | clippy's `disallowed_methods` bans a method by path for the whole crate (`clippy.toml` already uses it for `unbounded_channel`); it cannot tell a task that belongs to a turn from one that does not. Counted on 2026-12-11 with `grep -rnE 'tokio::spawn\(' crates plugins --include=*.rs | grep -vE '/tests/|tests\.rs'`: 36 `tokio::spawn` sites outside the tests (`spawn_blocking` and `thread::spawn` not counted), against 8 occurrences of `in_current_span` or `.instrument(` under the same filter; how many of the 36 belong to a turn is not verified | **Not automated, proposal**: a `spawn` wrapper of `jarvis-core` that takes the span, and a `disallowed_methods` entry for `tokio::spawn` in the crates that run turns, with `#[expect(…, reason)]` where a task belongs to no turn. A change of approach, not made here |
| The HUD displays, it does not decide | The HUD's tooling is `svelte-check` and `vitest` (`crates/jarvis-shell/package.json`); neither limits imports. A restricted-imports rule would need ESLint or a dependency-graph tool, a new library | **Not researched in depth** (the documentation of those tools was not read here): proposal for a ticket of its own |
| A move changes only `use`, `mod`, visibility and formatting (JAR-292) | `git diff --color-moved` and the multiset of normalised lines, run by the reviewer; a script would need the base revision of each file | **Not automated**: the proof needs the pull request's base and a judgement about what a re-wrap is; AGENTS.md now says how to prove it |
| A rustdoc link resolves after a split | `cargo doc` with warnings denied in the Rust jobs | **Already automated** (it caught `crate::Child` in #313) |

Proposals, none made here:

1. `check-crate-responsibilities`: (a) a `PURE` list of the modules of rules that import no outside crate at all, with the same expiring exceptions; (b) `rmcp` in the map, owned by `jarvis-plugins`; (c) whether `std::fs` and `std::net` count as « outside » for the rules of `jarvis-core` (`profiles/custom.rs` calls `std::fs`; the script does not read the standard library, `--no-sysroot`).
2. The `spawn` wrapper and its `disallowed_methods` entry, with the 36 `tokio::spawn` sites sorted into those of a turn and the others.
3. A HUD boundary check, after reading the documentation of the candidate tools.

### Why the responsibilities check reads the module graph

No existing tool limits an outside crate to some modules:

- clippy's `disallowed_types` and `disallowed_methods` are set by a type or method path and apply to the whole crate, with no module condition (Clippy's lint list, `disallowed_types`; `clippy.toml` has no per-module setting).
- `cargo deny`'s `bans` denies a crate for the whole dependency graph, not a module (cargo-deny, « bans »).
- `archunit` 0.0.6 restricts the external crates a file depends on (`depend_on_external_modules`, its README), but its subject is a file, not a module, so the map would name file globs kept in step with the modules by hand. It runs as a `cargo test` in each package and reports an empty selector, not an allowed crate that no longer appears, which ADR-0041 requires.
- `cargo-layers` 0.1.0 lists in `[package.metadata.layers] restrict` the paths only some modules may name. It reads one package's library or its only binary (README, « What the check reads ») where this workspace has packages with both, it sets rules only for modules the crate root declares, it reports no rule that no longer applies, and it refuses a module declared with `#[path]` (`Error::PathAttribute` in its `src/lib.rs`), which `jarvis-voice`'s `priority` uses.

`check-crate-responsibilities.mjs` reads the graph of `cargo-modules` instead, attributes each `uses` edge to the module that holds the item, and fails on an entry no use matches.

## Consequences

- **All five `confirm: true` edges settled (2026-12-20)**:
  - `jarvis-models` → `jarvis-storage`: removed (`jarvis-models` resolves `JARVIS_DATA_DIR` / `dirs::data_local_dir()` directly in its CLI binary, matching `jarvis-cli`).
  - `jarvis-voice` → `jarvis-models`: decoupled through the `VoiceModels` port and `VoiceEngine` in `jarvis-protocol`, implemented by `jarvis-models::ManifestVoiceModels` and wired by `jarvis-shell` and `jarvis-bench` (`jarvis-models` stays a dev-dependency of `jarvis-voice` for tests only).
  - `jarvis-model` → `jarvis-process`: confirmed as shared OS child-process supervision infrastructure (alongside `jarvis-plugins`).
  - `jarvis-bench` → `jarvis-voice` and `jarvis-bench` → `jarvis-models`: confirmed because `jarvis-bench` is a development composition root that assembles the real adapters to measure them.
- The crate graph can no longer drift: AGENTS.md's « Ports and adapters » now names the check and `docs/architecture.md` draws the same graph, so a dependency is changed in three places on purpose.
- A new dependency between workspace crates needs an entry and a reason, as a new exception does elsewhere (ADR-0041).
- The proposals add checks, none removes one.

## Sources

- Cargo reference, « cargo metadata » (`packages[].dependencies[].kind`); `cargo-deny` book, « bans ».
- Clippy lint list, `disallowed_methods`, `disallowed_types`, `disallowed_macros`; this repository's `clippy.toml`.
- `.github/scripts/check-os-less.mjs` and `check-crate-responsibilities.mjs`, headers; `archunit` and `cargo-layers`, READMEs and source.
- ADR-0014, ADR-0041, AGENTS.md « Ports and adapters ».
