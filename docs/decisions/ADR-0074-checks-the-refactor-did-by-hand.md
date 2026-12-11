# ADR-0074: What the refactor checked by hand, and which of it becomes a check

- Status: Proposed (JAR-289; the one check marked « built » is in the same change and passes CI, the rest is for the human to decide)
- Date: 2026-12-11

## Context

The refactor of project 07 applied the review grid (`docs/refactor-grid.md`) to every crate, and several rules were judged by reading, because no tool checked them. JAR-289 asks for each of them: the tool that would check it, put in place with exceptions that expire (ADR-0041), or the sourced reason not to. The research below read the scripts and configuration of this repository and the tools' documentation named in them; what was not read is said so.

## Decision

| Rule judged by hand | Tool and what was read | Outcome |
|---|---|---|
| A crate depends on another workspace crate only as the architecture draws it (`jarvis-core` on the protocol only; no adapter on the core; grid P1, P6, `squares` Q10) | `cargo metadata --no-deps`: each package's `dependencies` carry a `kind` (Cargo reference, « cargo metadata »); `cargo-deny` bans a crate for the whole graph, not an edge between two members (its « bans » section) | **Built**: `.github/scripts/check-crate-graph.mjs` with `check-crate-graph/graph.mjs` (40 entries, each with its reason, development edges apart; **the base is as found, to be confirmed by the human**, and four edges, adapter to adapter or tool to adapter, are marked `confirm: true`: `jarvis-model` → `jarvis-process`, `jarvis-models` → `jarvis-storage`, `jarvis-voice` → `jarvis-models`, `jarvis-bench` → `jarvis-voice`) and `check-crate-graph.test.mjs`, run by the local CI and the two Rust jobs. A new edge fails; an entry whose edge is gone fails. A test shows the mutation « the core depends on the storage » failing |
| No system `cfg` outside a per-system module (ADR-0014) | `check-os-less.mjs` (JAR-290), whose header explains why clippy's `disallowed_macros` and cargo-modules cannot | **Already automated**, nothing to add |
| An outside crate is used only in the module that owns it (`squares` Q3) | `check-crate-responsibilities.mjs` (JAR-272), over the graph of `cargo-modules` 0.28.0 | **Already automated** for the 32 crates of its map (57 entries). Three gaps remain, found by reading the script (grid § 17, Q3) and left as proposals below |
| Every `tokio::spawn` of a turn keeps its span (`.in_current_span()`, AGENTS.md) | clippy's `disallowed_methods` bans a method by path for the whole crate (`clippy.toml` already uses it for `unbounded_channel`); it cannot tell a task that belongs to a turn from one that does not. Counted on 2026-12-11 with `grep -rnE 'tokio::spawn\(' crates plugins --include=*.rs | grep -vE '/tests/|tests\.rs'`: 36 `tokio::spawn` sites outside the tests (`spawn_blocking` and `thread::spawn` not counted), against 8 occurrences of `in_current_span` or `.instrument(` under the same filter; how many of the 36 belong to a turn is not verified | **Not automated, proposal**: a `spawn` wrapper of `jarvis-core` that takes the span, and a `disallowed_methods` entry for `tokio::spawn` in the crates that run turns, with `#[expect(…, reason)]` where a task belongs to no turn. A change of approach: the human decides |
| The HUD displays, it does not decide (grid H5) | The HUD's tooling is `svelte-check` and `vitest` (`crates/jarvis-shell/package.json`); neither limits imports. A restricted-imports rule would need ESLint or a dependency-graph tool, a new library | **Not researched in depth** (the documentation of those tools was not read here): proposal for the human to open as its own ticket |
| A move changes only `use`, `mod`, visibility and formatting (JAR-292) | `git diff --color-moved` and the multiset of normalised lines, run by the reviewer; a script would need the base revision of each file | **Not automated**: the proof needs the pull request's base and a judgement about what a re-wrap is; AGENTS.md now says how to prove it |
| A rustdoc link resolves after a split | `cargo doc` with warnings denied in the Rust jobs | **Already automated** (it caught `crate::Child` in #313) |

Proposals for the human, none made here:

1. `check-crate-responsibilities`: (a) a `PURE` list of the modules of rules that import no outside crate at all, with the same expiring exceptions; (b) `rmcp` in the map, owned by `jarvis-plugins`; (c) whether `std::fs` and `std::net` count as « outside » for the rules of `jarvis-core` (`profiles/custom.rs` calls `std::fs`; the script does not read the standard library, `--no-sysroot`).
2. The `spawn` wrapper and its `disallowed_methods` entry, with the 36 `tokio::spawn` sites sorted into those of a turn and the others.
3. A HUD boundary check, after reading the documentation of the candidate tools.

## Consequences

- The 40 allowed edges are the workspace as found on 2026-12-11, not a design the human chose: the four marked `confirm: true` are for the human to keep, move into the protocol or forbid.
- The crate graph can no longer drift: AGENTS.md's « Ports and adapters » now names the check and `docs/architecture.md` draws the same graph, so a dependency is changed in three places on purpose.
- A new dependency between workspace crates needs an entry and a reason, as a new exception does elsewhere (ADR-0041).
- The proposals add checks, none removes one.

## Sources

- Cargo reference, « cargo metadata » (`packages[].dependencies[].kind`); `cargo-deny` book, « bans ».
- Clippy lint list, `disallowed_methods`, `disallowed_types`, `disallowed_macros`; this repository's `clippy.toml`.
- `.github/scripts/check-os-less.mjs` and `check-crate-responsibilities.mjs`, headers (the tools read for JAR-272 and JAR-290).
- ADR-0014, ADR-0041, AGENTS.md « Ports and adapters », `docs/refactor-grid.md` §§ 4, 5, 17.
