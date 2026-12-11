# The refactor review grid

This page is the checklist every refactor ticket of the project (`07 · Nettoyage et
refactor` in Linear) applies to its part of the repository. Without a shared grid,
each review judges against different criteria, and a cleanup silently drops a rule
that a past bug paid for.

It is drawn from every rule of [AGENTS.md](../AGENTS.md) — what it asks before code
is written, the checklist, the lessons under « Rules that were broken before », the
code rules, the module layout, the Tauri and HUD rules — and from the
[ADRs](decisions/). Appendix A maps every rule of AGENTS.md to at least one point
below, so a rule cannot be lost.

## How to use it

For each point applied to the code under review, record one of three outcomes:

- **Pass** — the code meets the point. Say what was read or run.
- **Fail** — the code does not. Name the file and line, and open the fix in the
  same ticket (a refactor ticket never leaves a known violation behind silently).
- **Open question** — the rule does not decide the case (a number missing from the
  specification, a behaviour nobody measured). Write the question in this page's
  [open questions](#open-questions) section, or in the ticket; never guess.

A point is judged on evidence, not on memory:

- a **command** run on the branch (the commands below are the repository's own, from
  [docs/setup.md](setup.md) and the [Commands](../AGENTS.md#commands) section);
- a **search** whose pattern is given, run with `grep`/`rg` over the named folder;
- a **read** of the named file, test or ADR, quoted by line.

A point that could not be run is recorded as **not run**, with the reason. Never as
a pass (AGENTS.md, « Checks are never bypassed »; [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md)).

Numbers are not invented here: a value comes from the table « Numbers from the
specification » of AGENTS.md or from the specification itself, and the grid only
says where to check it. When a number is missing, the point is an open question.

## 1. Checks and process

**C1. Every mandatory check runs, with zero warnings, and nothing bypasses it.**
- Ask: does the change pass the whole local CI, with no `--no-verify`, no skipped
  test, no step made optional?
- Check: `npm run ci` (it runs every command of AGENTS.md in order, as the
  `pre-push` hook does); `git log -1 --format=%B`; the CI run of the pull request;
  `git config core.hooksPath` (it must point at `.githooks`).
- Source: AGENTS.md, « Checks are never bypassed »; [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md);
  `.githooks/pre-push`, `.github/scripts/local-ci.mjs`.

**C2. No check is weakened, and every exception says why and expires.**
- Ask: was a lint level lowered or removed, a rule dropped from
  `crates/jarvis-protocol/build.rs`, an entry added to an `ALLOWED` list or to
  `deny.toml`'s `ignore`/`exceptions`, or a `cargo deny` diagnostic downgraded
  without the human's explicit agreement in the conversation?
- Check: `git diff origin/main -- Cargo.toml clippy.toml deny.toml
  crates/jarvis-protocol/build.rs .github/`; search the lists with
  `grep -rn "ALLOWED\|DEFAULTS_ALLOWED\|ignore\|exceptions" Cargo.toml clippy.toml
  deny.toml .github/scripts .github/workflows`; an exception must name the
  agreement and its date in its comment; a stale entry fails its own check
  (`node .github/scripts/check-module-cycles.mjs`,
  `node .github/scripts/check-file-length.mjs`,
  `node .github/scripts/check-prereleases.mjs`,
  `cargo deny --all-features check -D advisory-not-detected
  -D license-exception-not-encountered`); `#[expect(lint, reason = "…")]` is used,
  never `#[allow]` (`grep -rn "#\[allow" crates plugins`; clippy's
  `allow_attributes` and `unfulfilled_lint_expectations`).
- Source: AGENTS.md, « Checks are never bypassed », « Code rules »;
  [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md); `Cargo.toml`
  `[workspace.lints]`, `clippy.toml`.

**C3. A fix is proven by a named test that a mutation makes fail, on the system
where the bug was.**
- Ask: does a test exist, is it named in the pull request, and does the change
  make it fail when the fix is reverted? Was it run where the bug appeared (WSL
  for Linux)?
- Check: `git diff origin/main --stat`; run the test by name
  (`cargo nextest run -p <crate> <test_name>`); revert the fix locally and watch
  it fail; a summary line (`test result: ok`) alone proves nothing.
- Source: AGENTS.md, « Checklist » Proven, « Rules that were broken before »,
  « When a test fails, find which side is wrong », « Prove a test fix on the test
  itself »; [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md).

**C4. Every claim is sourced; nothing is invented.**
- Ask: does the change state a crate feature, a version, a default, a spec number
  or an API behaviour, and does it cite where it comes from?
- Check: read the cited ADR, rule or crate page; verify versions and features on
  [docs.rs](https://docs.rs/) and [crates.io](https://crates.io/) for the locked
  version (`Cargo.lock`), not from memory; a number must match the table of
  AGENTS.md or the specification.
- Source: AGENTS.md, « Before you write code » 1, « Checklist » Numbers and
  Researched, « Rules that were broken before » « No fake data or invented API
  behaviour », « Search the ADRs for a value before changing it »; the « Official
  references » table.

**C5. Documentation, ADRs, architecture and AGENTS.md change in the same pull
request; an accepted ADR is never edited.**
- Ask: does the change move a status in [docs/architecture.md](architecture.md),
  add or supersede an ADR, and record a new lesson in AGENTS.md?
- Check: `git diff origin/main --name-only`; `grep` the changed fact across
  `docs/`, `README.md` and `AGENTS.md`; an accepted ADR's file must be untouched
  (`git diff origin/main -- docs/decisions/`), a changed decision gets a new ADR
  and the old one's status says what is superseded.
- Source: AGENTS.md, « Checklist » Recorded, « Rules that were broken before »
  « Never edit an accepted ADR », « A fact that changes is updated everywhere »;
  [docs/decisions/README.md](decisions/README.md).

**C6. The git workflow is followed.**
- Ask: is the branch `feat/jar-N`, `fix/jar-N`, `docs/…` or `chore/…`, cut from an
  up-to-date `main`; one ticket, one pull request; squash merge; no username or
  Linear-generated branch name?
- Check: `git branch --show-current`, `git log --oneline origin/main..HEAD`,
  `gh pr view` (one ticket, one PR).
- Source: AGENTS.md, « Git workflow »; [ADR-0009](decisions/ADR-0009-trunk-based-development.md).

**C7. A check that could not run is reported as not run.**
- Ask: did the pull request say which command was not run and why, instead of
  reporting a pass?
- Check: read the pull request's check list; a system the contributor lacks, or a
  tool that cannot install, is named.
- Source: AGENTS.md, « Checks are never bypassed », fourth bullet.

**C8. A lesson learned becomes a rule, without being asked.**
- Ask: after a bug, a review correction, a dropped approach or a surprise, did the
  change add one line to « Rules that were broken before » (or merge it into an
  existing rule)?
- Check: `git diff origin/main -- AGENTS.md`; the line says what to do, then what
  went wrong; a longer before/after goes to [docs/code-examples.md](code-examples.md).
- Source: AGENTS.md, « Rules that were broken before », the four « Add to this list
  yourself » bullets.

**C9. A check sees the whole input: new files, raw configuration text, and a graph
it could read.**
- Ask: does the check read only tracked files (`git diff`), miss comments a YAML
  parser drops, or pass on an empty graph?
- Check: read `.github/scripts/*.mjs`; a generated-files check must use
  `git status --porcelain --untracked-files=all`
  (`check-generated-bindings.mjs`); a graph check must refuse a DOT without a
  `digraph` or a multi-module target with no « uses » edge and compare
  `cargo modules --version` with its pin (`check-module-cycles.mjs`); a check that
  depends on an inline comment compares the raw lines.
- Source: AGENTS.md, « Rules that were broken before » « A check that reads `git
  diff` never sees a new file », « A YAML parser drops comments », « A graph check
  fails on a graph it could not read », « Read a check's whole output before
  concluding ».

**C10. Build artifacts belong to their worktree.**
- Ask: does a second worktree share another one's `CARGO_TARGET_DIR`, or does a
  bench run a binary from a shared `target/`?
- Check: `echo $CARGO_TARGET_DIR` (each worktree its own folder); run a bench from
  a copy of its binary outside the shared folder (JAR-85); when a folder is shared
  anyway, `cargo clean -p <crate>` or `touch` the changed file before trusting an
  error.
- Source: AGENTS.md, « Rules that were broken before » « Give each git worktree its
  own `target` folder », « Run a bench from a copy of its binary outside the shared
  `target/` ».

**C11. CI runs on pull requests to `main`, and two green pull requests are not
`main`.**
- Ask: is the branch based on `main` (a stacked PR gets no check), and were the
  checks rerun after `main` moved under the PR? After merging a change that removes
  or renames a public field, was `origin/main` searched for it again?
- Check: `gh pr view --json baseRefName,mergeable`; `gh run list --branch <branch>`;
  `gh workflow run ci.yml --ref <branch>` for a stacked PR; read `main`'s CI after
  the merge.
- Source: AGENTS.md, « Rules that were broken before » « CI runs only on pull
  requests to `main` », « Two green pull requests can break `main` once both are
  merged ».

**C12. A declaration nothing acts on is refused.**
- Ask: does a manifest, a setting or an event accept a field no code reads (a turn
  hook, an event scope, an option), so it loads and never happens?
- Check: `grep -rn "<field>" crates plugins`; read the parser and its validation;
  read the event's `event_scope` mapping (`crates/jarvis-protocol`).
- Source: AGENTS.md, « Rules that were broken before » « Refuse a declaration
  nothing acts on », « Give every event its plugin scope in the same change »;
  [ADR-0062](decisions/ADR-0062-turn-hooks-refused.md).

**C13. The ticket, the binding ADRs and the architecture of the part are read
before code is written; a research lead is prototyped, not relied on.**
- Ask: does the change cite the ticket and each specification section it names
  (§x, EF-xx, ENF-xx), and is a requirement it does not decide brought back as a
  question instead of guessed? Was the ADR that binds this part read, and the
  matching section of `docs/architecture.md`? Is a claim taken from
  `docs/research/` treated as an open lead with a prototype, never as a decision
  the change leans on?
- Check: read the ticket and every §/EF/ENF it cites in the specification (Linear,
  « Jarvis — Cahier des charges technique et DCD »); read the ADRs that touch the
  part and its section of [docs/architecture.md](architecture.md); for a lead,
  name the prototype or the measure that backs it (`git diff origin/main --
  docs/research/`); no ADR contradicts the change.
- Source: AGENTS.md, « Before you write code » 1, 2 and 3; [docs/architecture.md](architecture.md);
  [docs/decisions/README.md](decisions/README.md).

## 2. Ports and adapters

**P1. `jarvis-core` depends on `jarvis-protocol` only.**
- Ask: does the core name an adapter crate (`jarvis-model`, `jarvis-storage`,
  `jarvis-voice`, `jarvis-plugins`) or an outside library (HTTP, SQL, sound, Tauri)?
- Check: `cat crates/jarvis-core/Cargo.toml`; `cargo tree -p jarvis-core --edges
  normal`; `grep -rn "use jarvis_model\|use jarvis_storage\|reqwest\|rusqlite"
  crates/jarvis-core/src`.
- Source: AGENTS.md, « Checklist » Ports and adapters, « Code rules » « A port takes
  the contract's types »; [ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md);
  `docs/architecture.md` principle 2.

**P2. A port takes the contract's types, never an implementation's.**
- Ask: does a trait in `jarvis-protocol` mention a type of the adapter that
  implements it, or a third-party type (a `reqwest` response, a `rusqlite` row)?
- Check: read the trait and its module; `grep -rn "pub trait" crates/jarvis-protocol/src`;
  a shared type belongs in a protocol leaf module.
- Source: AGENTS.md, « Checklist » Ports and adapters, « Rules that were broken
  before » « A port takes the contract's types, never an implementation's »;
  [ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md).

**P3. A need of the core is a trait in the protocol, implemented by an adapter and
wired in `Jarvis::assemble`.**
- Ask: does the core reach outside through a trait, and is the only place that
  names the adapter the shell's assembly?
- Check: `grep -rn "trait " crates/jarvis-protocol/src`; read
  `crates/jarvis-shell/src-tauri/src/assembly.rs` and `assembly/`; `cargo tree -p
  <adapter>` (it must not depend on `jarvis-core`).
- Source: AGENTS.md, « Checklist » Ports and adapters; [ADR-0022](decisions/ADR-0022-composition-root.md);
  [ADR-0023](decisions/ADR-0023-core-without-system-access.md).

**P4. The core holds no business feature.**
- Ask: does `jarvis-core` implement reminders, mail, agenda, study, screen or a
  similar feature that belongs in `plugins/`?
- Check: list `crates/jarvis-core/src`; `grep -rni "reminder\|agenda\|mail\|quiz\|exercise"
  crates/jarvis-core/src`; plugins live under `plugins/`.
- Source: AGENTS.md, « Rules that were broken before » « The core holds no business
  features »; specification §5 principle 1; `docs/architecture.md` principle 1.

**P5. The outside is reached in as few modules as possible, at the edge.**
- Ask: is `rusqlite` only under `database/`, `sherpa-onnx` only in the voice's
  engine modules, `tauri` only in the shell's plugin modules, `rmcp` only in
  `jarvis-plugins`?
- Check: `grep -rn "rusqlite" crates/jarvis-storage/src | grep -v "/database"`;
  `grep -rn "sherpa_onnx" crates/jarvis-voice/src | grep -v "engine\|engine/"`;
  `grep -rn "tauri::" crates/jarvis-shell/src-tauri/src | grep -v "tray\|feed\|shortcuts\|updates"`.
- Source: docs/rules/code.md, « Module layout » « Edges hold the outside », « Code rules »
  OS-specific code behind a trait; `docs/architecture.md`.

**P6. An adapter never depends on the core or on another adapter it serves.**
- Ask: does `jarvis-storage` import `jarvis-core`, or `jarvis-model` import
  `jarvis-plugins`?
- Check: `cargo tree -p jarvis-storage --edges normal`; `cargo tree -p jarvis-model
  --edges normal`; the dependency graph must stay a tree towards the protocol.
- Source: docs/rules/code.md, « Module layout » « A use case never depends on an adapter
  crate »; [ADR-0015](decisions/ADR-0015-agent-loop-ports-and-guards.md).

## 3. Domain-driven design

**D1. Names come from the specification's language.**
- Ask: does a new type, field or event use the spec's word (`Turn`, `ToolCall`,
  `ValidationMode`, `ListenState`, `ModelProfile`) rather than a synonym invented
  in code?
- Check: `grep` the name in `docs/architecture.md` (« Main domain types ») and in
  the specification (Linear, « Jarvis — Cahier des charges »); `grep -rn "struct
  <Name>" crates/jarvis-protocol/src`.
- Source: AGENTS.md, « Checklist » DDD; specification §7; `docs/architecture.md`.

**D2. A module is named after its domain role, never after a type.**
- Ask: is there a `types.rs`, `utils.rs`, `helpers.rs` or a module that exists for
  one struct, instead of `ports.rs`, `config.rs`, `state.rs`, `agent/`, `listen/`?
- Check: `find crates plugins -type d -name src -prune -o -name '*.rs' -print`; read
  the module tree (`cargo modules structure -p <crate>` once cargo-modules is
  installed).
- Source: docs/rules/code.md, « Module layout » first and eighth bullets.

**D3. A rule lives with the data it protects.**
- Ask: can a type hold an invalid value (a negative timeout, an empty id, a rule
  that matches nothing), with callers checking it instead?
- Check: read the type's constructor and fields (private fields, `TryFrom`, a
  smart constructor); `grep -rn "pub struct" crates/<crate>/src` then read every
  `pub` field; test an invalid value.
- Source: AGENTS.md, « Checklist » DDD; [API Guidelines C-VALIDATE](https://rust-lang.github.io/api-guidelines/checklist.html)
  and [C-STRUCT-PRIVATE](https://rust-lang.github.io/api-guidelines/checklist.html).

**D4. One part reaches another only through a port, a command or an event.**
- Ask: does a module call a sibling's internals directly, hold another service's
  state, or return one of its types, instead of going through a trait, a protocol
  command or a published event?
- Check: `grep -rn "use crate::<sibling>" crates/<crate>/src`;
  `node .github/scripts/check-module-cycles.mjs` (a cycle is the symptom).
- Source: AGENTS.md, « Checklist » DDD; [ADR-0016](decisions/ADR-0016-orchestrator-and-event-bus.md);
  `docs/architecture.md` principle 6.

**D5. Input from outside is parsed into a type at the boundary.**
- Ask: is model, webview, file or plugin input read as a typed struct with
  `deny_unknown_fields` (nested ones included), and not as a generic map checked
  later?
- Check: read the deserialization point; `crates/jarvis-protocol/build.rs` fails a
  named-field type without `deny_unknown_fields`; `grep -rn "serde_json::Value"
  crates plugins`.
- Source: AGENTS.md, « Checklist » Safe, « Code rules »; [ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md);
  [ADR-0030](decisions/ADR-0030-untrusted-sources-on-the-card.md).

**D6. A stored value Jarvis cannot read is an error, never a default.**
- Ask: does an unknown enum value, a negative timestamp, an unreadable file or a
  missing skill file become `Request`, `0`, an empty list or a warning?
- Check: review every `unwrap_or*`, `.ok()` and `unwrap_or_default()` in the
  changed code and its neighbours (`grep -rn "unwrap_or\|\.ok()" crates/<crate>/src`);
  read the database and file readers.
- Source: AGENTS.md, « Rules that were broken before » « A stored value Jarvis
  cannot read is an error, never a default ».

**D7. A default filled in for the user is not a choice.**
- Ask: does a catalogue, a preset or a migration write a value the user never
  chose, and does a later read treat it as the user's decision?
- Check: read the first-start path (`crates/jarvis-models/src/catalogue.rs`,
  `crates/jarvis-core/src/onboarding.rs`); `ProfileManager::forget_choice`'s call
  site; the journey writes the preselected profile before leaving.
- Source: AGENTS.md, « Rules that were broken before » « A default filled in for the
  user is not a choice »; [ADR-0072](decisions/ADR-0072-onboarding-journey.md) point 2;
  JAR-261, JAR-263.

## 4. Architecture and module layout

**A1. Leaves first.**
- Ask: are the value types, enums and pure rules a part is built on in leaf modules
  that import no sibling, so they can be tested alone?
- Check: `cargo modules dependencies -p <crate>` (or read the `use` tree);
  `node .github/scripts/check-module-cycles.mjs`.
- Source: docs/rules/code.md, « Module layout » « Split by dependency too », rule 1.

**A2. One direction: a module imports only modules below it.**
- Ask: does a module import one that imports it back, even through a third?
- Check: `node .github/scripts/check-module-cycles.mjs` (it fails on a cycle, on an
  unreadable graph and on a stale `ALLOWED` entry).
- Source: docs/rules/code.md, « Module layout » rule 2; [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md).

**A3. A child module never imports its parent's items, and never holds the
parent's service type.**
- Ask: does `foo/bar.rs` use `super::Foo`, or take an `Arc<Parent>`? Is the shared
  vocabulary in a sibling leaf instead? (An `impl` block of the parent's type split
  by domain is the one exception.)
- Check: `grep -rn "use super::" crates plugins`; read the child's struct fields;
  `node .github/scripts/check-module-cycles.mjs`.
- Source: docs/rules/code.md, « Module layout », « A child module never holds the parent's
  service type »; JAR-263.

**A4. The edges hold the outside.**
- Ask: does a rule or a type name a network, disk, database, sound, GPU, OS or
  window API instead of a trait?
- Check: `grep -rn "std::fs\|std::net\|rusqlite\|tauri\|cpal\|ort" crates/<crate>/src`;
  the hit must sit in an adapter module.
- Source: docs/rules/code.md, « Module layout » rule 3; [ADR-0023](decisions/ADR-0023-core-without-system-access.md).

**A5. A file is split by domain and by dependency, not by type.**
- Ask: does a file mix two domains, or does a folder hold one file per struct?
- Check: read the module tree; `find crates/<crate>/src -name '*.rs' -maxdepth 2`;
  a file that changes for two unrelated reasons is split.
- Source: docs/rules/code.md, « Module layout » « Split by domain or role ».

**A6. Rust files use `foo.rs` + `foo/bar.rs`, never `mod.rs`.**
- Ask: is there a `mod.rs`, or a file whose name only repeats its folder?
- Check: `find crates plugins -name mod.rs`; clippy's `mod_module_files` fails it.
- Source: docs/rules/code.md, « Code rules », `Cargo.toml` `[workspace.lints.clippy]`.

**A7. No Rust file passes 500 lines.**
- Ask: is every file the change touches, tests included, under the limit? Was a
  long file split as soon as it got there, not in a later change?
- Check: `node .github/scripts/check-file-length.mjs`;
  `find crates plugins -name '*.rs' -exec wc -l {} + | sort -n | tail -20`.
- Source: docs/rules/code.md, « Module layout » « Split a file when it mixes domains, or when
  it passes about 500 lines », « Checklist » « Check file length before you finish »;
  `.github/scripts/check-file-length.mjs`.

**A8. Public types are re-exported at the crate root.**
- Ask: does moving a type between modules change a caller or a generated binding?
- Check: `sed -n '1,80p' crates/<crate>/src/lib.rs` (the `pub use` list);
  `grep -rn "crate::[a-z_]*::[A-Z]" crates plugins` (callers should use the root
  re-export).
- Source: docs/rules/code.md, « Module layout » « Re-export the public types at the crate
  root ».

**A9. A helper used by one module stays in it; test helpers shared by several test
files live in `tests/support/`.**
- Ask: is there a `utils.rs` for one caller, or a duplicated test fixture?
- Check: `grep -rn "mod support\|#\[path" crates/*/tests`; read the helper's call
  sites.
- Source: docs/rules/code.md, « Module layout » « A helper used by one module stays in that
  module », « Test helpers shared by several test files ».

**A10. A fact that changes is updated everywhere.**
- Ask: a new crate is in the workspace `members` and, once inherited, in
  `[workspace.dependencies]`; the README layout and the crate table of
  `docs/architecture.md` are updated; a bumped `PROTOCOL_VERSION` or a renamed field
  was searched across `docs/`, `README.md` and `AGENTS.md`; a dependency whose last
  use moved out was removed.
- Check: `grep -rn "<old name>\|<old version>" docs README.md AGENTS.md crates
  plugins`; `cargo tree -p <crate>` for a dependency that may be unused;
  `git diff origin/main -- README.md docs/architecture.md Cargo.toml`.
- Source: AGENTS.md, « Rules that were broken before » « A fact that changes is
  updated everywhere ».

**A11. Two files of one folder never differ only by case.**
- Ask: are there `Journey.test.ts` and `journey.test.ts` in one folder?
- Check: `find . -path ./target -prune -o -type f -print | sort -f | uniq -di`;
  `npm run check` (svelte-check refuses such a pair).
- Source: AGENTS.md, « Rules that were broken before » « Never give two files of one
  folder names that differ only by case »; JAR-263.

## 5. Dependencies, per crate and per file

**F1. A file imports only the crates of its responsibility.**
- Ask: does a settings module open SQLite, a core rule import `reqwest`, a HUD
  component call Tauri directly?
- Check: `grep -rn "use rusqlite\|use sherpa_onnx\|use tauri\|use reqwest" crates/<crate>/src`;
  compare with the module's role and the crate table of `docs/architecture.md`.
- Source: AGENTS.md, « Checklist » Ports and adapters, « Module layout » « Edges hold
  the outside ».

**F2. A workspace dependency is declared only when a crate inherits it.**
- Ask: is a crate sitting in `[workspace.dependencies]` with no `workspace = true`
  user?
- Check: `cargo metadata --format-version 1` then search the manifests; the CI's
  Rust job denies `cargo::unused_workspace_dependencies` for one `cargo fetch`.
- Source: AGENTS.md, « Rules that were broken before » « Declare a workspace
  dependency only when a crate inherits it »; `Cargo.toml`.

**F3. A `[workspace.dependencies]` entry declares no feature a member narrows.**
- Ask: does a workspace entry set `features = ["full"]`, so every member's list is
  useless and a missing feature hides?
- Check: read `[workspace.dependencies]`; `cargo check -p <crate> --lib` with and
  without its features.
- Source: AGENTS.md, « Rules that were broken before » « Declare no feature on a
  `[workspace.dependencies]` entry that crates narrow »; Cargo reference,
  [« Inheriting a dependency from a workspace »](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#inheriting-a-dependency-from-a-workspace).

**F4. The MSRV is respected.**
- Ask: does a new dependency or a new API need a Rust newer than 1.94?
- Check: `rust-version` in `Cargo.toml` and `docs/setup.md`; the crate's
  `rust-version` on [docs.rs](https://docs.rs/) / crates.io for the locked version;
  CI's Rust 1.94 job.
- Source: docs/rules/code.md, « Code rules » Dependencies, « Rules that were broken before »
  « Check a new dependency's `rust-version` against the MSRV »; [ADR-0008](decisions/ADR-0008-dependency-version-policy.md).

**F5. A dependency's license, sources and features' licenses are allowed.**
- Ask: is the crate's `license` a valid SPDX expression, are all sources on
  crates.io, and does a feature pull a crate the license list refuses?
- Check: `cargo deny --all-features check -D advisory-not-detected
  -D license-exception-not-encountered`; `cargo tree -e features -i <crate>`; read
  `deny.toml` and the crate's `Cargo.toml`.
- Source: AGENTS.md, « Rules that were broken before » « Check the license of what a
  crate's features pull in », « Check a crate's `license` field is a valid SPDX
  expression »; `deny.toml`; [ADR-0008](decisions/ADR-0008-dependency-version-policy.md).

**F6. Dependencies are stable releases, and Tauri's versions align.**
- Ask: is a pre-release or a git dependency used without an ADR and the human's
  agreement? Do `tauri`, `@tauri-apps/api` and `@tauri-apps/cli` share a
  major.minor, each `@tauri-apps/plugin-*` match its crate exactly, and
  `tauri-build` stay out of the pinning?
- Check: `node .github/scripts/check-tauri-versions.mjs`; `node
  .github/scripts/check-prereleases.mjs`; `cargo tree -i <crate>`;
  `npm ls @tauri-apps/api @tauri-apps/cli` in the HUD workspace.
- Source: docs/rules/code.md, « Code rules » Dependencies; [ADR-0008](decisions/ADR-0008-dependency-version-policy.md);
  [ADR-0011](decisions/ADR-0011-tauri-version-alignment.md);
  [ADR-0040](decisions/ADR-0040-ort-release-candidate-for-the-wake-word.md).

**F7. A crate the application links brings its CI setup to the Tauri jobs.**
- Ask: does the shell link a crate whose build script needs a native library or an
  environment variable (the sherpa-onnx archive, ONNX Runtime)?
- Check: `.github/workflows/ci.yml`'s Tauri jobs must run
  `.github/actions/sherpa-onnx` when the crate is in the graph; the same composite
  action also brings ONNX Runtime's DLL on Windows, through
  `.github/scripts/onnxruntime.mjs`; `cargo tree -p jarvis-shell -e normal | grep
  -i sherpa`.
- Source: AGENTS.md, « Rules that were broken before » « A crate the application
  links brings its CI setup to the Tauri jobs », « Give a native library to its
  build script yourself in CI »; [ADR-0025](decisions/ADR-0025-sherpa-onnx-static-libraries.md).

**F8. Native libraries are linked with the same C runtime.**
- Ask: does a Windows binary link a static-CRT library (`MT`) while Rust uses
  `MD`, or set `/NODEFAULTLIB` on every binary?
- Check: read the crate's build script and `.cargo/config.toml`; the flag is
  applied only to the binaries that need it, from their build scripts.
- Source: AGENTS.md, « Rules that were broken before » « Link native libraries built
  with Rust's C runtime »; JAR-110.

## 6. Operating-system independence

**O1. Business code never names a system.**
- Ask: does `jarvis-core`, a protocol type or a HUD component test for Windows,
  Linux or macOS, or name a system folder?
- Check: `grep -rni "windows\|linux\|macos\|darwin" crates/jarvis-core/src
  crates/jarvis-protocol/src`; the system is named by the shell
  ([ADR-0023](decisions/ADR-0023-core-without-system-access.md)).
- Source: docs/rules/code.md, « Code rules » OS-specific code; [ADR-0014](decisions/ADR-0014-windows-linux-macos.md);
  [ADR-0023](decisions/ADR-0023-core-without-system-access.md).

**O2. Code for one system sits behind a trait, in a module per system.**
- Ask: is there a `#[cfg(unix)]` block in a business file, or a system module that
  is not behind the trait its siblings implement?
- Check: `grep -rn "#\[cfg(windows)\]\|#\[cfg(target_os" crates plugins`;
  read the sibling modules (`jarvis-process/src/{windows,unix,linux}.rs`,
  `jarvis-storage/src/secrets.rs` and its `#[cfg]` branches).
- Source: docs/rules/code.md, « Code rules » OS-specific code; [ADR-0014](decisions/ADR-0014-windows-linux-macos.md);
  [ADR-0069](decisions/ADR-0069-macos-out-of-ci.md).

**O3. No path, separator, system folder or shell command is hard-coded.**
- Ask: is a folder read from an environment variable, a `\` or `/` written by hand,
  a `C:\` fallback, or a shell command assembled from a string?
- Check: `grep -rn "C:\\\\\|\\\\\\\\\|/usr/\|/home/\|ProgramFiles\|SystemRoot"
  crates plugins`; system folders come from the Known Folders API
  (`known-folders`); a path joins with `PathBuf`; `cmd /C` gets one word per
  argument.
- Source: AGENTS.md, « Rules that were broken before » « Read a Windows system
  folder from the Known Folders API », « Run `cmd /C` with one word per argument »;
  [ADR-0023](decisions/ADR-0023-core-without-system-access.md).

**O4. Windows and Linux compile and pass clippy; macOS keeps its module and its
trait.**
- Ask: does a change compile on both checked systems, and does it keep macOS
  portable (no system named in business code, a module per system)? Was clippy run
  on code for another system (`clippy-driver --target <triple>` with the workspace
  lints, `CLIPPY_CONF_DIR` set)?
- Check: the CI's `Rust (Linux)` and Windows jobs; `cargo clippy --workspace
  --all-targets --all-features`; for a cfg-gated module, `clippy-driver --target
  x86_64-unknown-linux-gnu` (or WSL).
- Source: docs/rules/code.md, « Code rules » OS-specific code, « Rules that were broken before »
  « Run clippy, not only `rustc`, on code for another system », « Clippy differs
  between versions »; [ADR-0014](decisions/ADR-0014-windows-linux-macos.md);
  [ADR-0069](decisions/ADR-0069-macos-out-of-ci.md); JAR-290.

**O5. Every item is used under each `#[cfg]`, or the Windows build fails on dead
code.**
- Ask: is a function, a field or an import only read on Linux, while the Windows
  build compiles it unused?
- Check: read every `#[cfg]`-gated item and its callers; the Windows CI job;
  `cargo check --workspace --all-targets` on Windows (or `cargo clippy --target
  x86_64-pc-windows-msvc`).
- Source: docs/rules/code.md, « Code rules » OS-specific code; JAR-290.

**O6. A platform library's backend is checked before trusting its success.**
- Ask: does a library return `Ok` while its backend did nothing (a global shortcut
  without an X server), or hide a refusal in a string?
- Check: read the crate's source for the locked version; test on the system; log
  the state the backend really reached.
- Source: AGENTS.md, « Rules that were broken before » « Check a global shortcut
  library's Linux backend before trusting its `Ok` »; JAR-108.

**O7. A dynamic library is loaded by absolute path, and its failure is kept.**
- Ask: is `onnxruntime` loaded by its bare name (Windows then takes
  `System32\onnxruntime.dll`), or does `ort` load it lazily and panic when missing?
- Check: read the loader (`crates/jarvis-voice/src/...`, `ort::init_from`); it
  looks beside the executable and in the resources folder and refuses a version
  below 1.31 with both versions named.
- Source: AGENTS.md, « Rules that were broken before » « Load ONNX Runtime yourself
  before any `ort` call »; JAR-94, JAR-178.

**O8. A compile-time feature is not the machine's.**
- Ask: does code choose a CPU kernel from `cfg!(target_feature = "avx2")` alone,
  so a default build runs the slow path on a capable machine, or an int8 path dies
  on a CPU without AVX2?
- Check: read the choice (`jarvis-voice`'s Pocket TTS, ADR-0042); a test injects
  the features instead of reading the machine; the default `x86-64` build hands
  over to an `x86-64-v3` binary at launch.
- Source: AGENTS.md, « Rules that were broken before » « A compile-time feature is
  not the machine's »; [ADR-0042](decisions/ADR-0042-pocket-tts-voices.md); JAR-179.

**O9. A Unix process group is killed by the code that owns it, on drop and once
more after its leader is reaped.**
- Ask: does a drop rely on tokio's `kill_on_drop` (the leader alone), on
  `process-wrap`'s `ProcessGroupChild` (which kills the group on `start_kill` but
  has no `Drop`), or on `PR_SET_PDEATHSIG` (tied to the thread that started the
  child, not the process)? After `wait` reaps the leader, is the group killed
  again, and does `killpg` failing with `ESRCH` or `EPERM` still wait?
- Check: read `crates/jarvis-process/src/{unix,linux}.rs`; the group is killed on
  drop, the child starts on a thread that lives as long as Jarvis, and `kill` waits
  when `killpg` fails. `rmcp`'s own `TokioChildProcess` is refused for this reason:
  a plugin's server reaches it as a `(stdout, stdin)` pair.
- Source: AGENTS.md, « Rules that were broken before » « Kill a Unix process group
  yourself on drop », « Kill a Unix process group once more right after its leader is
  reaped »; [ADR-0020](decisions/ADR-0020-llama-server-kill-on-linux-and-macos.md),
  [ADR-0046](decisions/ADR-0046-plugin-servers-client.md).

## 7. The Rust Book, chapter by chapter

The repository follows [The Rust Programming Language](https://doc.rust-lang.org/book/)
for idioms, errors and tests (docs/rules/references.md, « Official references »). Each point below
names the chapter it applies; the question is what a reviewer asks of the changed
code.

**R1. Ownership and borrowing: nothing that grows is copied.**
- Ask: does a value that grows (a conversation, a turn's history, an image) get
  cloned at each step, instead of being built once, added to, and moved?
- Check: `grep -rn "\.clone()" <changed files>`; read each clone and say what
  outlives the original; the history is shared as `Arc<Turn>`
  (`TurnContext::history`), never copied.
- Source: AGENTS.md, « Rules that were broken before » « Never copy a value that
  grows at each step »; [Rust Book ch. 4](https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html);
  [docs/code-examples.md](code-examples.md#iterators-copies-and-moves).

**R2. `Result` against `panic!`.**
- Ask: does a library return its error (with its cause) and a binary use `anyhow`,
  with no `unwrap()`/`expect()` outside tests, no `let _ =`, and no error silently
  mapped to a default?
- Check: clippy's `unwrap_used`, `expect_used`, `let_underscore_must_use`,
  `map_err_ignore`; `grep -rn "unwrap()\|expect(" crates plugins`; every
  `#[expect]` carries a reason.
- Source: [Rust Book ch. 9](https://doc.rust-lang.org/book/ch09-03-to-panic-or-not-to-panic.html);
  docs/rules/code.md, « Code rules » Errors; [API Guidelines C-GOOD-ERR](https://rust-lang.github.io/api-guidelines/checklist.html);
  [docs/code-examples.md](code-examples.md#errors-instead-of-panics).

**R3. Structs, enums and pattern matching make invalid states unrepresentable.**
- Ask: is a state encoded as a string, a pair of booleans or a field that is `None`
  in one variant, instead of an enum matched exhaustively?
- Check: read the type; `grep -rn "match " <changed files>` for a wildcard arm
  that hides a new variant.
- Source: [Rust Book ch. 6](https://doc.rust-lang.org/book/ch06-00-enums.html) and
  [ch. 18](https://doc.rust-lang.org/book/ch18-00-patterns.html); AGENTS.md, « Checklist » DDD.

**R4. Traits and generics: the seam is a trait, the port is object-safe.**
- Ask: is a generic parameter used for one concrete type, or a trait object needed
  across a port? Does a trait stay object-safe where the protocol stores it as
  `dyn`?
- Check: read the trait (`crates/jarvis-protocol/src`), its `dyn` uses, and its
  mock; [API Guidelines C-OBJECT](https://rust-lang.github.io/api-guidelines/checklist.html).
- Source: [Rust Book ch. 10](https://doc.rust-lang.org/book/ch10-00-generics.html);
  AGENTS.md, « Checklist » Ports and adapters.

**R5. Iterators, closures and lazy work.**
- Ask: is a collection built only to be iterated once, is work redone per event
  that could be built once, and does `zip` pull the side that decides how many
  items are used first?
- Check: read the iterator chain; `Iterator::zip` pulls its left side before its
  right, so the shorter side goes first when it decides the count; a sum of `f64`
  that may be empty starts from `0.0` (`Iterator::sum` of no `f64` gives `-0.0`).
- Source: [Rust Book ch. 13](https://doc.rust-lang.org/book/ch13-00-functional-features.html);
  AGENTS.md, « Checklist » Fast, « Rules that were broken before » « Zip the shorter
  side first », « Fold a sum of `f64` that may be empty from `0.0` ».

**R6. Smart pointers, shared state and guards.**
- Ask: is shared plain data behind `parking_lot::Mutex`/`RwLock` (or
  `arc_swap::ArcSwap` when read at every step and changed rarely), is data held
  across an `.await` behind `tokio::sync::Mutex`, and is a drop-time effect a
  guard rather than a hand-written `Drop`?
- Check: clippy's `disallowed-types` (`std::sync::Mutex`, `std::sync::RwLock`);
  `grep -rn "ArcSwap\|parking_lot\|tokio::sync::Mutex" <changed files>`; read every
  `impl Drop`.
- Source: [Rust Book ch. 15](https://doc.rust-lang.org/book/ch15-00-smart-pointers.html);
  AGENTS.md, « Rules that were broken before » « Plain data shared between tasks »,
  « Cancel on drop with `CancellationToken::drop_guard()` »;
  [ADR-0018](decisions/ADR-0018-profile-manager.md).

**R7. Concurrency.**
- Ask: is a thread, a task or a lock used where a channel or a notification would
  do, and does every wait have a way out?
- Check: apply section 8 (S5–S12) to the changed code.
- Source: [Rust Book ch. 16](https://doc.rust-lang.org/book/ch16-00-concurrency.html);
  AGENTS.md, « Checklist » Concurrent.

**R8. Test organization.**
- Ask: are unit tests in a `#[cfg(test)] mod tests` in the same file, contract
  tests in `tests/`, and shared helpers in `tests/support/<name>.rs` included with
  `#[path]`?
- Check: `find crates plugins -path '*/tests/*' -name '*.rs'`; read the test
  module; see section 10 (T*).
- Source: docs/rules/code.md, « Module layout », « Official references » ch. 11;
  [Rust Book ch. 11](https://doc.rust-lang.org/book/ch11-00-testing.html),
  [ch. 11.3](https://doc.rust-lang.org/book/ch11-03-test-organization.html).

**R9. Modules, crates and paths.**
- Ask: does the module tree follow section 4, and do doc links use a full path so
  they survive a move?
- Check: section 4; `cargo doc --workspace --no-deps --all-features` with
  `-D warnings`.
- Source: [Rust Book ch. 7](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html);
  docs/rules/code.md, « Module layout ».

**R10. The API Guidelines items this repository applies.**
- Ask: does a public item follow the checklist item it is judged by — casing
  (C-CASE), `as_`/`to_`/`into_` (C-CONV), no `get_` (C-GETTER), common traits
  (C-COMMON-TRAITS), `Debug` (C-DEBUG), serde (C-SERDE), error messages
  (C-GOOD-ERR), crate docs with an example (C-CRATE-DOC, C-EXAMPLE), `# Errors` /
  `# Panics` (C-FAILURE), a meaning-carrying type instead of a `bool`/`Option`
  (C-CUSTOM-TYPE), validated arguments (C-VALIDATE), private fields
  (C-STRUCT-PRIVATE), a permissive license (C-PERMISSIVE)?
- Check: `cargo doc --workspace --no-deps --all-features`; clippy's `pedantic`
  group; read `lib.rs`'s crate doc and every public item's doc.
- Source: [Rust API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html);
  docs/rules/references.md, « Official references » and « Code rules ».

**R11. An API's `Option` argument is not a value.**
- Ask: is a cell or a builder given `None` where the intended value is `Some(None)`
  (`tokio::sync::OnceCell::new_with`), so the state never becomes what was meant?
- Check: read the call and its type; a test asserts the state is initialized
  (`cell.initialized()`).
- Source: [tokio `OnceCell` docs](https://docs.rs/tokio/latest/tokio/sync/struct.OnceCell.html);
  AGENTS.md, « Rules that were broken before » « Fill a `tokio::sync::OnceCell` holding
  an `Option` with `new_with(Some(None))` »; JAR-221.

## 8. Safety, concurrency and performance

**S1. Every external input is parsed into a typed struct that refuses unknown
fields.**
- Ask: does a deserialized type (model input, webview command, plugin manifest,
  pipe frame) have `deny_unknown_fields` on it and on every nested type? Is an
  internally tagged enum's unit variant reached through a flat arguments struct?
- Check: `crates/jarvis-protocol/build.rs` fails the build on a named-field type
  without it; `grep -rn "deny_unknown_fields" crates plugins`; read the parse site;
  `grep -rn "#\[serde(tag" crates/jarvis-protocol/src`.
- Source: AGENTS.md, « Checklist » Safe, « Code rules », « Rules that were broken
  before » « `#[serde(deny_unknown_fields)]` does not cover a unit variant of an
  internally tagged enum »; [ADR-0007](decisions/ADR-0007-permission-gate-and-tool-inputs.md).

**S2. A security check fails closed and reads the value it judges.**
- Ask: on an argument it did not see, a value it cannot read, an unknown plugin or
  a missing policy, does the check refuse rather than continue? Are paths
  canonicalized and compared caseless (Unicode, NFC), are `deny` rules read
  element by element, does a protected folder stay asked every time, does
  « always allow » keep one precise argument value, is a path argument a `path`
  and nothing else, and is the rule validated where it is read?
- Check: read the gate (`crates/jarvis-core/src/permissions/`,
  `crates/jarvis-protocol/src/permission.rs`); its tests with a list, a number, an
  object and a missing path; `grep -rn "as_str()" crates/jarvis-core/src/permissions`;
  the manifest's `paths` declaration; `grep -rn "soft_canonicalize\|caseless"`.
- Source: AGENTS.md, « Checklist » Safe, « Rules that were broken before » « A
  security check fails closed on what it did not see », « "Always allow" covers one
  precise argument value », « Compare a path with a protected folder… », « An
  argument the gate must check is a path and nothing else », « Validate a
  hand-written file where it is read », « Never make up a permissive default… »,
  « Check what « always » adds for a new tool… », « Protect a shortcut by the keys
  it is set to », « A setting that keeps the microphone open… »;
  [ADR-0024](decisions/ADR-0024-permission-gate.md), [ADR-0028](decisions/ADR-0028-protected-folders-asked.md),
  [ADR-0054](decisions/ADR-0054-parents-of-guarded-folders.md),
  [ADR-0055](decisions/ADR-0055-listening-settings-asked.md),
  [ADR-0058](decisions/ADR-0058-deny-rules-and-values-not-strings.md).

**S3. No secret, token or user content reaches a log, and untrusted output keeps
its own field.**
- Ask: does a log line carry a file's content, an address, a mail body, a key or a
  model's raw output? Is an untrusted line folded into a message that is logged?
  Does a span every line needs survive the log filter?
- Check: `grep -rn "tracing::\|warn!\|info!\|debug!\|error!" <changed files>` and
  read each field; the turn's span is `error_span!` and enabled whatever the
  filter; untrusted output sits in its own field (a `down` reason, `details`).
- Source: AGENTS.md, « Checklist » Safe, « Code rules » Logs, « Rules that were
  broken before » « Keep untrusted output in its own field », « A span whose fields
  every line needs must survive the log filter », « Make a start failure visible
  without a console »; [ADR-0013](decisions/ADR-0013-model-server-supervision.md),
  [ADR-0030](decisions/ADR-0030-untrusted-sources-on-the-card.md).

**S4. No panic on a path a user can reach.**
- Ask: is there an `unwrap()`, an `expect()`, an indexing that can panic, or a
  `let _ =` outside tests? Does a public function that can panic document it?
- Check: clippy's `unwrap_used`, `expect_used`, `let_underscore_must_use`,
  `let_underscore_untyped`; `grep -rn "unwrap()\|expect(\|let _ =" crates plugins`;
  read every `#[expect]` and its reason.
- Source: AGENTS.md, « Checklist » Safe, « Code rules »; [API Guidelines C-FAILURE](https://rust-lang.github.io/api-guidelines/checklist.html);
  [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md).

**S5. Blocking I/O runs off the async threads and outside any lock; a `Drop` never
blocks.**
- Ask: does an async function call `std::fs`, a resolver, a database or a plugin's
  main-thread API under a lock? Does a `Drop` join a thread or wait for a disk?
- Check: `grep -rn "std::fs\|spawn_blocking\|tokio::fs" <changed files>`; read
  every `impl Drop`; a short call inside an async fn counts.
- Source: AGENTS.md, « Checklist » Concurrent, « Rules that were broken before »
  « Run blocking I/O off the async threads and outside any lock », « Call
  `tauri-plugin-global-shortcut` off the async threads »; JAR-8, JAR-120, JAR-121.

**S6. No lock is held across a wait someone may cancel, and a start releases it
before waiting.**
- Ask: does a method hold its mutex while a model loads, a voice stops, a disk
  writes or a health check runs? Does a `start` that must stop the previous server
  take it out under the lock, release the lock for the kill, and check a generation
  count?
- Check: read the lock's scope (`crates/jarvis-model/src/...`,
  `crates/jarvis-core/src/orchestrator/`); a test that cancels while the operation
  runs; `grep -rn "\.lock()" <changed files>` and follow each to the next `.await`.
- Source: AGENTS.md, « Checklist » Concurrent, « Rules that were broken before »
  « Never hold a lock across a wait that someone may need to cancel », « Release a
  lock before waiting for what it only had to start »; [ADR-0016](decisions/ADR-0016-orchestrator-and-event-bus.md).

**S7. State that a client re-reads is published where it is kept, under the lock
that changes it.**
- Ask: does a task that follows the bus hold a copy of the state (so a `Lagged(n)`
  leaves it wrong)? Is a snapshot queued after the lock is released? Is a setting's
  implication applied under the settings' lock? Is a timer's expiry serialized with
  every rearm?
- Check: read the ownership of the state (`EventBus` keeps it under the lock that
  numbers events); `grep -rn "Lagged\|settings.changed\|timers" <changed files>`;
  a race test that holds the first operation open.
- Source: AGENTS.md, « Rules that were broken before » « Keep a state a client
  re-reads where it is published », « Hand a snapshot to a queue under the lock that
  changes the value », « Apply what a settings change implies under the settings'
  lock », « Serialize a timer's expiry with every rearm that can replace it »,
  « Record a state only once the call that makes it true succeeded »;
  [ADR-0027](decisions/ADR-0027-bounded-event-bus.md); JAR-138, JAR-149, JAR-224, JAR-243.

**S8. Every queue is bounded, with what happens when it is full.**
- Ask: does a subscriber, a task, a plugin or a shortcut source feed an unbounded
  channel? Is the bound's full behaviour documented (drop and log, wait, tell
  `Lagged(n)`)?
- Check: clippy's `disallowed-methods`
  (`tokio::sync::mpsc::unbounded_channel`); `grep -rn "unbounded_channel\|mpsc::channel\|broadcast::channel"`
  crates plugins; read each capacity's doc.
- Source: AGENTS.md, « Checklist » Concurrent, « Rules that were broken before »
  « Bound every queue a client fills by not reading », « Bound every request sent
  to the model by the profile's context size »; [ADR-0027](decisions/ADR-0027-bounded-event-bus.md),
  [ADR-0029](decisions/ADR-0029-bounded-engine-queues.md).

**S9. Every spawned task has an owner, the turn's span, and a guard for the end it
owes.**
- Ask: does a task spawned during a turn log and publish under the turn's
  `turn_id` (`.in_current_span()` / `.instrument(span)`)? Does a task that owes an
  end event have a guard on its `JoinHandle` (a panic must still publish it)?
- Check: `grep -rn "tokio::spawn" <changed files>`; read each spawn; a test that
  makes the task panic.
- Source: AGENTS.md, « Checklist » Concurrent, « Rules that were broken before »
  « A task spawned during a turn stays in the turn's span », « A task that owes an
  end event gets a guard on its `JoinHandle` »; ENF-10; JAR-115.

**S10. Polling is not used where a notification exists.**
- Ask: does code sleep and check a state, instead of awaiting an event, a channel or
  a `watch`? Does a HUD animation poll the clock only while visible?
- Check: `grep -rn "sleep(\|interval(" <changed files>`; read the loop; §6.5 and
  §6.7 give the rates.
- Source: AGENTS.md, « Checklist » Fast; specification §6.5, §6.7.

**S11. Nothing allocates in the audio callback, and a buffer is sized from a
measured worst stall.**
- Ask: does the audio callback allocate, lock, or log? Is a ring sized from one
  step's cost instead of the busy thread's longest stall measured under load?
- Check: read the callback and the ring (`crates/jarvis-voice/src/`); look for the
  measured figure in its doc comment (microphone ring 4 s, loudspeaker ring 100 ms,
  detection history 25.7 s).
- Source: AGENTS.md, « Checklist » Fast, « Rules that were broken before » « Size a
  buffer that is read back from everything that can sit in it », « A crate the
  application links brings its CI setup… »; [ADR-0038](decisions/ADR-0038-voice-service-client.md);
  JAR-110, JAR-164.

**S12. Cancellation is honoured everywhere it is owed.**
- Ask: is cancellation a `CancellationToken::drop_guard()`; does a cancelled task
  check its token before every side effect (not only at its waits); is work whose
  result nobody reads stopped?
- Check: `grep -rn "CancellationToken\|drop_guard\|is_cancelled" <changed files>`;
  read each side effect after a wait; a fake that holds a call open.
- Source: AGENTS.md, « Checklist » Concurrent, « Rules that were broken before »
  « Cancel on drop with `CancellationToken::drop_guard()` », « A cancelled task
  checks its token before every side effect », « Stop the work when nobody reads
  its result »; [ADR-0029](decisions/ADR-0029-bounded-engine-queues.md); JAR-249.

**S13. A failure the caller is owed is returned, never only logged.**
- Ask: does a command publish success while the process kept running, or log a
  kill it could not make? Is the true state published and the error returned?
- Check: read each `tracing::warn!`/`error!` beside a returned `Ok`; a test asserts
  the error and the published state.
- Source: AGENTS.md, « Rules that were broken before » « A failure the caller is owed
  is returned, never only logged », « A background write that fails is kept for a
  retry »; JAR-244.

**S14. Read every field of a value when one changes what the user is told.**
- Ask: is a finish reason, an error code, a unit or an option read, or is it
  dropped while the user is told the result is complete?
- Check: read every field of the returned value; `grep -rn "FinishReason\|reason" <changed files>`.
- Source: AGENTS.md, « Rules that were broken before » « Read every field of a value
  when one of them changes what the user is told »; JAR-204.

**S15. A write that must survive a crash goes through a unique temporary file, a
sync, then a rename.**
- Ask: is the file written in place, with a fixed temporary name, or renamed
  without `sync_all()`? Is a concurrent save serialized by the file's owner?
- Check: read the save (`tempfile::NamedTempFile`, `sync_all`, `persist`);
  `grep -rn "NamedTempFile\|sync_all\|persist" crates/jarvis-storage/src`.
- Source: AGENTS.md, « Rules that were broken before » « A write that must survive a
  crash »; [docs/code-examples.md](code-examples.md#files-on-disk).

**S16. A user-edited file is edited key by key, in place, keeping its comments.**
- Ask: does a settings command rewrite `config.toml` from a parsed struct, or
  replace a whole list, dropping comments and defaults the file left out?
- Check: read `ConfigStore` (`crates/jarvis-storage/src/config_store.rs`); it uses
  `toml_edit`, checks the whole file still parses, edits a value in place and keeps
  a list's elements one by one.
- Source: AGENTS.md, « Rules that were broken before » « Record one key of a file the
  user edits, never the whole parsed struct »; [ADR-0026](decisions/ADR-0026-voice-output-kept-in-config.md);
  JAR-245.

**S17. Shared plain data uses `parking_lot`, and data across an `.await` uses
`tokio::sync`.**
- Ask: is there a `std::sync::Mutex`/`RwLock` (poisoning), or a `parking_lot` lock held
  across an `.await`?
- Check: clippy's `disallowed-types`; `grep -rn "std::sync::Mutex\|std::sync::RwLock" crates plugins`;
  read each `parking_lot` lock's scope for an `.await`.
- Source: AGENTS.md, « Rules that were broken before » « Plain data shared between
  tasks goes behind `parking_lot::Mutex` or `RwLock` »; [ADR-0018](decisions/ADR-0018-profile-manager.md).

**S18. The model is never made the judge of whether a step is safe.**
- Ask: does a card rely on the model's own assessment (on a text that may carry an
  injection), instead of the core flagging the tools whose results came from
  outside?
- Check: read `ToolPolicy::untrusted_output`, `ToolPlan::untrusted_sources`; a tool
  with no manifest counts as untrusted; a spoken « oui » is refused when the card
  names untrusted sources.
- Source: AGENTS.md, « Rules that were broken before » « Never make the model judge
  whether a step is safe, as a defense »; [ADR-0030](decisions/ADR-0030-untrusted-sources-on-the-card.md).

**S19. A request is checked before any side effect it causes.**
- Ask: does a command end the running turn, stop the voice or write a file before
  finding out that its argument is invalid?
- Check: read the command's order (validate, then act); a test with a mistyped
  name/property asserts nothing else changed.
- Source: AGENTS.md, « Rules that were broken before » « Check a request before any
  side effect it causes ».

**S20. A part says `ready` only once it does its job.**
- Ask: does a health event say ready while a model still loads, or does a `ready`
  phase speak for models it never listed?
- Check: read the start sequence (`crates/jarvis-voice/src/`,
  `crates/jarvis-models/src/`); the start waits for the thread that loaded the
  recognizer; `onboarding.finish` waits for the active profile's models to be
  listed ready.
- Source: AGENTS.md, « Rules that were broken before » « Say a part is ready only
  once it does its job », « A `ready` phase speaks only for the models the
  installer listed »; JAR-139, JAR-263.

**S21. Every request to the model is bounded by the profile's context size.**
- Ask: can a long history, a large image or a huge tool result make llama-server
  refuse? Are older images replaced by notes, results cut, old turns dropped, and
  the system prompt plus the current request always kept?
- Check: read `crates/jarvis-core/src/agent/prompt/budget.rs`; the budget is
  `ctxSize × 24,000 / 32,768`, one image counts 2,048 tokens, one token per 3 bytes
  of UTF-8.
- Source: AGENTS.md, « Rules that were broken before » « Bound every request sent to
  the model by the profile's context size »; [ADR-0039](decisions/ADR-0039-session-manager.md)
  point 8; JAR-201.

**S22. What is not a turn's answer is spoken under an id of its own, and never cuts
a running turn.**
- Ask: does a « répète », a voice test or a direct command reuse the turn's id, or
  interrupt the running turn to be served?
- Check: read the speech id's construction (`crates/jarvis-core/src/orchestrator/`):
  a test's speech id says it is a test's, so no list can forget it; the running
  turn's lock is held from the « no turn runs » check to the queued sentence.
- Source: AGENTS.md, « Rules that were broken before » « Speak what is not a turn's
  answer under an id of its own… », « A sentence Jarvis wrote himself never shares
  the Markdown state of the answer »; JAR-114, JAR-225.

**S23. Listening timers and speech events are held only by what addresses
Jarvis.**
- Ask: does speech detected alone re-arm a window or hold the automatic pause? Does
  an utterance that yields no text leave a window waiting for an end that never
  comes? Is a word rule read in the sentence of each occurrence?
- Check: read `ListenController` and its timers (`crates/jarvis-core/src/listen/`);
  the window keeps its deadline, a transcript counts only when its speech started
  inside it; `Addressing` reads each name in its own sentence.
- Source: AGENTS.md, « Rules that were broken before » « Never wait for an end the
  voice may not report », « Hold a listening timer only by what addresses Jarvis »,
  « Read a word rule on a transcript in the sentence of each occurrence it judges »;
  EF-25, EF-28; JAR-107, JAR-229, JAR-236.

**S24. A barge-in comes from non-echo words, and a stop cuts every sounding turn.**
- Ask: does a barge-in fire on `voice.speech_start` alone (so Jarvis cuts himself
  on his echo), or on the first text the `EchoFilter` judges the user's? Does
  `stop()` cancel a turn the core already ended but whose sentence still sounds?
- Check: read the listening thread and the speaker
  (`crates/jarvis-voice/src/`); each turn's token is a child of a generation token
  that `stop` cancels and replaces; a test that stops after `end_turn`.
- Source: AGENTS.md, « Rules that were broken before » « A barge-in comes from words
  that are not Jarvis's echo », « A stop cuts every turn still sounding »;
  [ADR-0043](decisions/ADR-0043-listening-thread-recognizer-and-barge-in.md); JAR-111.

**S25. A filter of one requirement covers only what it names.**
- Ask: does a guard written for one requirement (EF-25's other voices) also drop
  what another requires (EF-05's barge-in)?
- Check: read the neighbouring requirement and the guard; a test for each path.
- Source: AGENTS.md, « Rules that were broken before » « A filter of one requirement
  covers only what it names »; JAR-106.

**S26. Decide from the events of the block, never from a state read after it was
consumed.**
- Ask: after feeding a block to a detector, is a state queried that the block
  itself changed?
- Check: read the loop (`crates/jarvis-voice/src/`); the decision comes from the
  values the block produced; a fake fires on both paths.
- Source: AGENTS.md, « Rules that were broken before » « Decide from the events of
  the block, never from a state read after the whole block was consumed »; JAR-229.

**S27. A call that tells another service across an `.await` stays right when it is
dropped there.**
- Ask: does a method take its state out, then await, so a dropped call leaves the
  service recorded with no feed? Is the state recorded before the wait, the service
  told on every call, and every spawned task behind a `drop_guard()`?
- Check: read the method; a test with a fake that holds the call and a `timeout`
  that drops it.
- Source: AGENTS.md, « Rules that were broken before » « A call that tells another
  service across an `.await` stays right when it is dropped there »; JAR-140.

**S28. A background write that fails is retried in order, and a reader waits for
the writes asked before it.**
- Ask: is a failed session write dropped (so closing the session loses it)? Can a
  read see an old state while a write it caused is still queued? Can a retry record
  a deleted session?
- Check: read the session writer (`crates/jarvis-storage/src/`,
  `crates/jarvis-core/src/sessions.rs`); the failed write goes back at the head of
  the queue; a delete drops the waiting writes and waits for the one under way; a
  `Memory::flush` runs one caller at a time.
- Source: AGENTS.md, « Rules that were broken before » « A background write that
  fails is kept for a retry, and a reader waits for the writes asked before it »;
  JAR-9, JAR-157, JAR-203, JAR-222.

**S29. A child's output is read as bytes, until the pipe closes, with a bound per
line.**
- Ask: does `BufReader::lines` stop at the first non-UTF-8 byte and close the pipe,
  or does a line without a newline grow without bound?
- Check: read the drainer (`crates/jarvis-process/src/`); decode only the line kept
  (`from_utf8_lossy`), strip `\r`, bound the kept line.
- Source: AGENTS.md, « Rules that were broken before » « Read a child's output as
  bytes, until the pipe closes, with a bound on what is kept of a line »; JAR-206.

**S30. A SQLite index is keyed like its table, and text is folded in Rust.**
- Ask: is an FTS5 external-content index pointed at a key `VACUUM` keeps? Is a
  delete trigger keyed on an `UNINDEXED` column? Is `INSERT OR REPLACE` used with a
  trigger? Is a `LIKE` folding only A–Z?
- Check: read `crates/jarvis-storage/src/database/`; the memory search holds its own
  copy; a delete and a clear remove from both tables in one transaction; the preview
  is folded (NFC, lowercase) and the query too.
- Source: AGENTS.md, « Rules that were broken before » « Point an FTS5 index at a key
  `VACUUM` keeps… », « Fold both sides of a SQLite text search in Rust »; JAR-10,
  JAR-245.

**S31. A page is got by a cursor on a unique key, in the listing order.**
- Ask: does a page by a timestamp alone skip a row that shares the last one's
  millisecond?
- Check: read `history.list` (`crates/jarvis-core/src/sessions.rs`, the storage
  query); it pages after an (`updatedAtMs`, `sessionId`) pair compared as `ORDER BY
  updated_at_ms DESC, id` sorts.
- Source: AGENTS.md, « Rules that were broken before » « Page with a cursor on a
  unique key, in the listing order »; JAR-69.

**S32. A start failure is visible without a console, and `RUST_LOG` accepts only
levels.**
- Ask: in a release Windows build (no stderr), does a failure before the logger
  leave a trace? Is a bare `RUST_LOG` word read as a target and silently dropping
  the `info` default?
- Check: read `main` (`rfd` message box), the panic hook after `logs::init`, and
  `logs::filter` (it refuses a word that is not a level).
- Source: AGENTS.md, « Rules that were broken before » « Make a start failure
  visible without a console, and refuse a `RUST_LOG` word that is not a level ».

**S33. The system prompt agrees with what the core does with the answer.**
- Ask: does the prompt ask for a language or a format the core does not apply
  (the turn's language, the answer's stream)?
- Check: read `crates/jarvis-core/src/agent/prompt.rs` and the turn's language
  (`Turn::lang`); a test asserts the text.
- Source: AGENTS.md, « Rules that were broken before » « An instruction in the
  system prompt agrees with what the core does with the answer »; JAR-116.

**S34. A plugin that acts between tool calls sends its notices from a task started
in `on_initialized`, and its notice queue waits when full.**
- Ask: does a plugin send a notice from anywhere else, although `on_initialized` is
  the only point its server gets the client's peer (a reminder comes due with no
  call at all)? Is the task's notice queue bounded, and does the scheduler wait
  instead of dropping a notice when it is full?
- Check: read the plugin's `on_initialized` and its ring
  (`plugins/reminders/src/`, the queue's capacity doc); the core's receive side is
  `PLUGIN_NOTICES_KEPT` (`crates/jarvis-core/src/plugins/registry.rs`).
- Source: AGENTS.md, « Rules that were broken before » « A plugin that acts between
  tool calls sends its notices from a task started in `on_initialized` »; JAR-38;
  [ADR-0029](decisions/ADR-0029-bounded-engine-queues.md).

**S35. A released database migration is never edited; a change appends a new one.**
- Ask: does the change rewrite an SQL migration already released, instead of adding
  one at the end of the list, so every existing `jarvis.db` is brought forward by
  the new step?
- Check: `git diff origin/main -- crates/jarvis-storage/src/database.rs`; the
  migration list's released entries are untouched, a new one is appended, and
  `migrations_are_valid` passes.
- Source: docs/rules/code.md, « Code rules » Storage; [ADR-0012](decisions/ADR-0012-local-storage.md);
  JAR-245.

## 9. A library before code

**L1. A parser, a protocol, an OS wrapper or a concurrency primitive is searched
before it is written.**
- Ask: does the change hand-write what a maintained crate does (an SSE decoder, a
  Markdown stripper, a path resolver, a `Content-Range` parser, a process/job
  object wrapper)?
- Check: search [crates.io](https://crates.io/) and [docs.rs](https://docs.rs/) for
  the job, read the candidate's source; the repository's choices are recorded in
  [ADR-0017](decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md) and in
  the code's doc comment.
- Source: AGENTS.md, « Checklist » A library before code, « Rules that were broken
  before » « Parse a format or wrap an OS API with its reference crate, never by
  hand »; [ADR-0017](decisions/ADR-0017-reuse-libraries-for-sse-and-processes.md).

**L2. The crate is stable, maintained, within the MSRV, and its licenses and
features' licenses are allowed.**
- Ask: is the crate a stable release, maintained, with `rust-version ≤ 1.94`, and
  are its license and its features' transitive licenses allowed?
- Check: the crate's page on crates.io and docs.rs for the locked version;
  `cargo deny check licenses` after adding it; `Cargo.lock`.
- Source: AGENTS.md, « Checklist » A library before code, « Code rules »
  Dependencies; [ADR-0008](decisions/ADR-0008-dependency-version-policy.md).

**L3. Read the release notes before porting code written for an older major.**
- Ask: does the code use an API a new major removed or changed?
- Check: the crate's CHANGELOG for the version range; the locked source, not the
  old docs.
- Source: AGENTS.md, « Rules that were broken before » « Read a library's release
  notes before porting code written for an older major »; JAR-100.

**L4. Vendored code is a last resort, and it stays as upstream wrote it.**
- Ask: is the code vendored although a crates.io crate or a git dependency would
  do? Is the copy patched in under its own name and version, with every change
  marked « Jarvis: » and listed in `vendor/README.md`?
- Check: read `vendor/README.md` and the diff against upstream; `deny.toml`'s
  `unknown-git = "deny"`; `node .github/scripts/check-prereleases.mjs`;
  `cargo tree -i <crate>`.
- Source: docs/rules/code.md, « Code rules » Vendored code; [ADR-0042](decisions/ADR-0042-pocket-tts-voices.md).

**L5. Read the library's source for the guarantee relied on.**
- Ask: does the code assume a cancel safety, a kill on close, an error instead of a
  panic, or a default that the crate's source does not give?
- Check: read the locked source (`~/.cargo/registry/src/...`) for the call used;
  the repository's notes in the code and ADRs (rubato's `FixedSync::Both`, sonora's
  AEC3 delay, sherpa-onnx's VAD queue, `num2words`' significant digits, Kyutai's
  `CString::new(...).unwrap()` on a NUL).
- Source: AGENTS.md, « Checklist » A library before code, « Rules that were broken
  before » « Check a library's limits on the values you give it », « Read
  sherpa-onnx's speech detector frame by frame », « Read the model's implementation
  in sherpa-onnx before measuring a voice through it », « Build rubato's FFT
  resampler with `FixedSync::Both` », « Check a signal processor's own delay »,
  « Read a wrapper plugin's source for the defaults it does not expose ».

**L6. A threshold is chosen from a corpus that includes the hard cases.**
- Ask: was a threshold picked from one value that worked elsewhere, or swept over a
  corpus that classifies every phrase?
- Check: read the corpus test (`crates/jarvis-voice/tests/echo.rs`); the proposed
  value sits inside the range that classifies every phrase.
- Source: AGENTS.md, « Rules that were broken before » « Choose a threshold from a
  corpus that includes the hard cases »; JAR-104.

## 10. Tests

**T1. Write the test first, make a mutation fail it, and name it.**
- Ask: does the test fail without the fix, on the system where the bug was? Is it
  named in the pull request, and does it reach the running code (a strong `Arc`
  cloned and dropped proves nothing)?
- Check: revert the fix, run the test by name; read the test's input and assertion;
  for a race, hold the operation open.
- Source: AGENTS.md, « Checklist » Proven, « Rules that were broken before » « When
  a test fails, find which side is wrong », « Prove a test fix on the test itself »;
  [ADR-0041](decisions/ADR-0041-checks-never-bypassed.md).

**T2. A test asserts a measure's value, not only its presence.**
- Ask: does it check `is_some()`, or the value and its range? Does the input have a
  known offset? Is a timing limit between what the bug gives and what working code
  gives, far from both?
- Check: read the assertion; an exact value comes from an injected clock
  (`NOW_MS - 1_000`), a duration from `Instant` only where the code uses it.
- Source: AGENTS.md, « Rules that were broken before » « A test asserts a measure's
  value, not only its presence »; JAR-112.

**T3. A guard's test sends only what the guard turns away, and a property test
covers what must not match.**
- Ask: does the test exercise the guard with input it should refuse (another turn's
  plan, a value that must not match an escaped glob)? Was a random-valued property
  test used for an escaping function?
- Check: read the test's input; `grep -rn "proptest\|quickcheck" crates plugins`.
- Source: AGENTS.md, « Rules that were broken before » « A test of a guard sends only
  the input the guard turns away », « Test an escaping function on what it must not
  match, with random values »; JAR-115, JAR-209.

**T4. No real time where an injected clock suffices.**
- Ask: does the test sleep or read the system clock where a `Clock` port would make
  it exact? On tokio's paused clock, does it act at the very instant of a deadline
  (two timers due together wake in no set order)?
- Check: `grep -rn "std::time::Instant\|tokio::time::sleep" crates/*/tests`; a test
  acts 1 ms after a deadline, and stamps events in a task that receives them as
  published.
- Source: AGENTS.md, « Rules that were broken before » « On tokio's paused clock,
  never act at the very instant of a deadline under test »;
  [ADR-0068](decisions/ADR-0068-stepped-clock.md); JAR-115, JAR-129.

**T5. Prove a test fix on the test itself, on the system where it failed.**
- Ask: was the fixed test run by name on that system (WSL for Linux) with a
  mutation that breaks what it checks?
- Check: `cargo nextest run -p <crate> <test_name>` inside WSL; the mutation makes
  it fail, never hang; hold only the operation the test is about.
- Source: AGENTS.md, « Rules that were broken before » « Prove a test fix on the test
  itself »; JAR-61, JAR-108.

**T6. A test value differs from the machine running it, and an environment
variable is set in a child process.**
- Ask: is a platform name tested with the machine's own value (so it passes even if
  the code reads the machine)? Is `std::env::set_var` used (unsafe in edition
  2024, and racy)?
- Check: read the fixture; re-run the test binary with `--exact <test>` and the
  variable set.
- Source: AGENTS.md, « Rules that were broken before » « A test value must differ
  from the machine running the test », « Set an environment variable for one test in
  a child process »; JAR-61.

**T7. A fake keeps the trait's contract, cancel safety included.**
- Ask: does a fake poll a dropped receiver again, ignore how many bytes a `read`
  returned, or log before checking the cancel token?
- Check: read the fake (`tests/support/`, `#[cfg(test)]`); a race test inside the
  contract, with a fake that holds a call open; a logging fake checks the token and
  writes under the same lock.
- Source: AGENTS.md, « Rules that were broken before » « A test fake keeps the
  trait's contract, cancel safety included », « A test that captures logs with
  `set_default` keeps a second subscriber alive »; JAR-101.

**T8. Waits are deterministic: a marker file, not a sleep; a lower bound, not an
upper bound, on real threads.**
- Ask: does a test that needs a child alive sleep and hope? Does a test on real
  threads check an exact cost or an upper bound a loaded runner can exceed?
- Check: read the test; a child waits on a marker file in a fresh `tempdir`; a
  speed difference is checked by its order of magnitude; a measure runs at rest,
  under the bench lock.
- Source: AGENTS.md, « Rules that were broken before » « A test that needs a child
  process alive until it says so waits on a marker file, never on a sleep », « A
  test on real threads checks a cost with a lower bound », « Measure a speed-up at
  rest, under the bench lock, before keeping it ».

**T9. Test the dispatch and the documented behaviour, not only the function called.**
- Ask: does the test call `call_tool` with its real name, the unknown-tool path and
  an already-cancelled call? Does a protocol command's documented promise have a
  test through the command?
- Check: read the plugin/server test; `turn.submit`'s « oui »/« non » and card
  behaviour tested through the command.
- Source: AGENTS.md, « Rules that were broken before » « Test the dispatch of a
  server, not only the function it calls », « What a protocol command's doc
  promises, the core does, with a test through the command »; JAR-141, JAR-249.

**T10. A line that carries documented behaviour has a test.**
- Ask: can a documented line (`preview = excluded.preview`, a `remember` subquery,
  a checkbox, a clamp) be removed with every test still green?
- Check: mutate the line and run the tests; add the test that fails.
- Source: AGENTS.md, « Rules that were broken before » « A line that carries
  documented behaviour needs a test too »; JAR-245.

**T11. Wait for an effect before dropping its owner, and never await a passing
state on a `watch` channel.**
- Ask: does a test drop the orchestrator right after emitting a barge-in? Does it
  wait for `watch`'s `starting`, which a fast restart replaces with `ready`?
- Check: read the test; wait for a count that cannot be missed, then the final
  state.
- Source: AGENTS.md, « Rules that were broken before » « Wait for an effect before
  dropping its owner in a test », « Never await a passing state on a `watch`
  channel »; JAR-111, JAR-208.

**T12. Test layout and limits: unit tests in-file, contract tests in `tests/`,
helpers in `tests/support/`, nextest's 30 s and one retry as a failure.**
- Ask: is a test where it belongs, under the 500-line limit, and within nextest's
  limit (or an override with its reason in `.config/nextest.toml`)? Is a flaky
  result still a failure?
- Check: `find crates plugins -path '*/tests/*' -name '*.rs'`;
  `.config/nextest.toml`; `node .github/scripts/check-file-length.mjs`.
- Source: docs/rules/code.md, « Module layout », « Official references » ch. 11,
  « Numbers from the specification » (test time limit); `.config/nextest.toml`;
  JAR-56.

**T13. HUD tests wait for the outcome, dispatch `change` with `bubbles: true`, and
do not confuse a dialog's opening with `:modal`.**
- Ask: does a test assert after the command's outcome (buttons idle) or right after
  `send`? Does it dispatch `change` with `{ bubbles: true }`? Does it spy on
  `showModal`/`show` instead of matching `:modal`? Does a fake `IntersectionObserver`
  report in a microtask?
- Check: read the HUD test (`crates/jarvis-shell/src/**/*.test.ts`).
- Source: AGENTS.md, « Rules that were broken before » « Wait for a command's
  outcome, not its sending », « Dispatch a `change` a Svelte handler must see with
  `{ bubbles: true }` », « Test a native `<dialog>` by the opening it asked for, not
  by `:modal` », « Give a demo's dates a time zone… »; JAR-147, JAR-267.

**T14. Prove an OS effect by its cause, and read a capability, not a user id.**
- Ask: does a test call a process killed by its exit code when the job object's
  close reported success? Does a privileged test assume root can take nice −10?
- Check: read the test; place the stop by timing (a lower bound); count processes
  with `sysinfo` and mark one by its whole process id; `rustix::thread::capabilities`
  and `getrlimit(RLIMIT_NICE)`.
- Source: AGENTS.md, « Rules that were broken before » « Prove a process was killed
  by its timing, not its exit code », « Count Windows processes with `sysinfo`… »,
  « A test of a privilege reads the capability, never the user id »; JAR-74,
  JAR-99.

**T15. A file rotation is tested with the rotated file held open on Windows.**
- Ask: does the rotation test open the file with `FILE_SHARE_READ`, leaving an
  antivirus or the indexer free to hold it?
- Check: read the test (`crates/jarvis-storage/tests/`); write to the rotating file
  directly, not through the logger.
- Source: AGENTS.md, « Rules that were broken before » « Test a file rotation with a
  rotated file held open on Windows ».

## 11. Numbers

**N1. Every timeout, budget and latency is the specification's, never the
reviewer's.**
- Ask: does a new number match the table « Numbers from the specification » of
  AGENTS.md or the specification? Is a missing number asked for, with a published
  default as the proposal and its source?
- Check: `grep -rn "<number>" docs crates plugins`; the table names its source for
  each value; a proposed value says so and who must confirm it.
- Source: AGENTS.md, « Rules that were broken before » « Use the spec's numbers, never
  your own », the table « Numbers from the specification »; specification §6.

**N2. A latency measured on the i5-3470 is an estimate, never a pass or a failure.**
- Ask: does a report claim ENF-01 passes on the reference machine?
- Check: read the measure's report; on the i5 it says « estimate »; the i5 must
  show the voice stays usable under load.
- Source: AGENTS.md, « Rules that were broken before » « Jarvis must run on the
  i5-3470, and is judged on larger machines »; ENF-01.

**N3. « Stop » is judged by the sound it cuts, never by `turn.ended`, when the model
answers at once.**
- Ask: does a stop test wait for an `interrupted` that a fake model cannot produce,
  or measure from the end of « stop » to the device's silence?
- Check: read the test and the bench; the room's loudspeaker notes the cut.
- Source: AGENTS.md, « Rules that were broken before » « Judge « stop » by the sound
  it cuts »; JAR-139.

**N4. A number shown to the user carries its unit and its setting's name.**
- Ask: does a card show `followUpMs : 200000`, a bare `0` speed, or a percentage
  without its meaning?
- Check: read the HUD's text (`crates/jarvis-shell/src/lib/texts*`) and the
  command's payload.
- Source: AGENTS.md, « Rules that were broken before » « Protect a shortcut by the
  keys it is set to, not only those the system gave it », « llama-server sends a
  speed of 0 for the first token ».

**N5. A measure states where it came from and whether it is proposed.**
- Ask: does a doc or a report give a figure without its source or its confirmation
  status?
- Check: read the table row and the report; a proposed value names who must confirm
  it.
- Source: docs/rules/numbers.md, the table « Numbers from the specification »; [ADR-0072](decisions/ADR-0072-onboarding-journey.md)
  for the journey's proposed wait.

## 12. Protocol, Tauri and the HUD

**H1. A shared type is defined once in Rust, and its TypeScript binding is
committed.**
- Ask: was a type redeclared in TypeScript, or a binding left uncommitted?
- Check: `cargo nextest run -p jarvis-protocol` regenerates
  `crates/jarvis-shell/src/lib/protocol/`; `node .github/scripts/check-generated-bindings.mjs`
  (it reads `git status --porcelain --untracked-files=all`); `git diff` the folder.
- Source: docs/rules/code.md, « Code rules » Shared types; [ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md).

**H2. The wire keeps its rules, and a stored type changes with a migration and a
`PROTOCOL_VERSION` bump.**
- Ask: are fields `camelCase` and enum values `snake_case`; are ids strings with no
  integer above 2^53; does a changed serialized type bump `PROTOCOL_VERSION`? Does a
  field the history stores get a database migration? Does a command carry only what
  the user can say themselves? Does a refused call stay in the turn?
- Check: `crates/jarvis-protocol/build.rs` fails a `snake_case` field or a
  `#[serde(default)]` outside the manifest; `grep -n PROTOCOL_VERSION
  crates/jarvis-protocol/src`; `crates/jarvis-storage/src/database.rs`'s
  `MIGRATION_LIST`; read the command's struct (`turn.submit` carries text only).
- Source: docs/rules/code.md, « Code rules »; [ADR-0006](decisions/ADR-0006-typescript-bindings-ts-rs.md);
  « Rules that were broken before » « A command from the HUD or the CLI carries only
  what the user can say themselves », « Keep a refused call in the turn, not only
  its result »; JAR-172.

**H3. Every Tauri command is declared in the app manifest and granted by name; a
new need is a protocol `Command`, not a Tauri command.**
- Ask: is a command missing from `AppManifest::commands` (then Tauri checks none),
  or granted by a wildcard? Are the only Tauri commands `command`, `subscribe` and
  `feed_ack`?
- Check: read `crates/jarvis-shell/src-tauri/build.rs`; `grep -rn "allow-" crates/jarvis-shell/src-tauri/capabilities/`;
  `grep -rn "#\[tauri::command\]" crates/jarvis-shell/src-tauri/src`.
- Source: crates/jarvis-shell/AGENTS.md, « Tauri and HUD rules »; [ADR-0045](decisions/ADR-0045-hud-event-feed.md);
  JAR-137, JAR-138.

**H4. The security configuration is explicit: a CSP, listed capabilities, one
permission per need.**
- Ask: is `"csp": null`, a missing `"capabilities"`, or a wildcard permission?
- Check: read `crates/jarvis-shell/src-tauri/tauri.conf.json` and
  `capabilities/*.json`; [Tauri security](https://v2.tauri.app/security/).
- Source: crates/jarvis-shell/AGENTS.md, « Tauri and HUD rules »; [ADR-0044](decisions/ADR-0044-hud-windows-per-system.md).

**H5. The HUD displays; it does not decide.**
- Ask: does a Svelte component hold business logic, call a service directly, or
  render model/tool data with `{@html}`?
- Check: `grep -rn "{@html" crates/jarvis-shell/src`; read the component's data
  flow (events in, commands out); state comes from the core's events.
- Source: crates/jarvis-shell/AGENTS.md, « Tauri and HUD rules », « Code rules »; [ADR-0005](decisions/ADR-0005-hud-svelte-vite.md).

**H6. Svelte 5 runes, strict TypeScript and protocol imports.**
- Ask: are `$state`/`$derived`/`$effect` used, is TypeScript strict, and is a
  protocol type imported from `src/lib/protocol/` rather than redeclared?
- Check: `npm run check` (svelte-check); `grep -rn "interface .*{" crates/jarvis-shell/src/lib | grep -v protocol`;
  read `tsconfig.json`.
- Source: crates/jarvis-shell/AGENTS.md, « Tauri and HUD rules ».

**H7. Accessibility and honest copy (ENF-07).**
- Ask: are controls real `<button>`/`<a href>`/labelled `<input>`, reachable by
  keyboard, with text contrast ≥ 4.5:1, `prefers-reduced-motion` respected, a
  focusable control never clipped by `clip-path`, pending actions marked with
  `aria-disabled` (not `aria-busy` on a button), and the second person in
  tutoiement? Does a privacy claim name every right that goes online?
- Check: `npm test -w jarvis-shell` (components and the contrast of both themes);
  `grep -rn "clip-path" crates/jarvis-shell/src`; the tutoiement test
  (JAR-263); `src/lib/settings/rights.ts`'s `ONLINE`.
- Source: crates/jarvis-shell/AGENTS.md, « Tauri and HUD rules », « Rules that were broken before »
  « The HUD's second person is tutoiement », « Never clip a focusable control with
  `clip-path` », « Mark a pending action with `aria-disabled`… », « A privacy claim
  names every right that goes online »; ENF-07; JAR-234.

**H8. A HUD state is derived from the order and content the core really sends.**
- Ask: is a state inferred from one event or a global timestamp, instead of the
  core's order? A setting or state read at start comes in the first snapshot, never
  from a HUD default? Does every input the user must see acknowledged get an event?
  Is a pending state derived from a writable `$derived` of the core's value?
- Check: read `crates/jarvis-core/tests/hud_journey.rs` and the HUD's store
  (`src/lib/store*`); compare with the core's publication order; a replay asserts
  the sequence of states (`orb_cycle`).
- Source: AGENTS.md, « Rules that were broken before » « Derive a HUD state from the
  order the core really sends », « Read the core's event order in its code », « A
  setting or state a client reads at start comes in the first snapshot », « Publish
  every input the user must see acknowledged », « Draw a control that follows the
  core from a writable `$derived` », « A setting the core publishes only for the HUD
  is read by the HUD », « When the HUD cannot tell what an event did, the field goes
  to the core »; [ADR-0045](decisions/ADR-0045-hud-event-feed.md); JAR-146.

**H9. A HUD change is checked in the real window and on the app's store, not only
under `?demo=`.**
- Ask: does a capture or test mount the part in the app's window with a store fed
  by a Tauri source? Is a capture taken at a demo instant (`&t=`), with CSS
  animations stopped, and the time zone set (`Europe/Paris`)? Are demo answers
  copies per call?
- Check: `npm run screens -w jarvis-shell` (Tauri app under Xvfb, fake
  llama-server); `npm test -w jarvis-shell`;
  `crates/jarvis-shell/vitest.config.ts`'s `TZ`; the capture bench's
  `timezoneId`.
- Source: AGENTS.md, « Rules that were broken before » « Mount a HUD part in the
  window the app opens », « Check a HUD change in the real window, not only under
  `?demo=` », « Capture a HUD state by its demo instant », « Give a demo's dates a
  time zone »; JAR-180, JAR-182.

**H10. Svelte wiring pitfalls: no prop or local named `state`, no acting on a
radio's `change` from an arrow key, read a `<select>` from its own event, dispatch
`change` with `bubbles`, reuse a screen as a component, and keep inline parts on one
line.**
- Ask: does a component using `$state` name a prop `state`? Does a radio group send
  a command at each arrow key? Does a `<select>` handler read `bind:value` before it
  updates? Is a shared screen copied? Does a newline between `{#if}` blocks break a
  sentence?
- Check: `grep -rn "\$state" crates/jarvis-shell/src` and read the props; read the
  radio/select handlers; `grep -rn "bind:value" crates/jarvis-shell/src`.
- Source: AGENTS.md, « Rules that were broken before » « Never name a Svelte prop or
  local `state` », « Never act on a radio group's `change` when an arrow key caused
  it », « Read a `<select>`'s value from its own `change` event », « Dispatch a
  `change` a Svelte handler must see with `{ bubbles: true }` », « A screen another
  ticket reuses becomes a component, never a copy », « Write a run of inline parts
  on one template line in Svelte »; JAR-150, JAR-267, JAR-268.

**H11. Layout: a popup is bounded by the screen, a hidden element is pinned, text
has its own box, and scroll bars keep their colours.**
- Ask: does a `<dialog>` child use `height: 100%` (no definite height)? Is
  `.visually-hidden` `position: absolute` with no coordinates? Does a long request
  push the answer under the footer? Are scroll bars styled with the prefixed rules
  alone?
- Check: read the component and the HUD's CSS (`src/lib/design/base.css`);
  Playwright's `scrollHeight` with every mounted element.
- Source: AGENTS.md, « Rules that were broken before » « Bound a popup's content by
  the screen », « Pin a visually hidden element to a corner », « Give each block of
  text a box of its own », « Style scroll bars with `::-webkit-scrollbar*` alone »;
  JAR-163, JAR-221, JAR-237.

**H12. Tauri's lifecycle and windows.**
- Ask: does the app `run` (and exit the process, losing the log writer) instead of
  building, `run_return`, then dropping the guard? Is `tauri-plugin-single-instance`
  registered first? Is a tray icon built so a missing AppIndicator does not stop
  Jarvis? Is the main window unminimized before showing? Is `IsVisible` set from
  what the shell finds, and does a window the user can close have a way back?
- Check: read `crates/jarvis-shell/src-tauri/src/{main.rs,lib.rs,tray/,hud_windows/,presence.rs}`;
  `tauri.conf.json`'s windows; the Linux tray test.
- Source: AGENTS.md, « Rules that were broken before » « Tauri's `run` never
  returns », « Tell a page its window is gone, and let one Jarvis find another »,
  « Build a tray icon so that a missing AppIndicator never stops Jarvis », « Ask
  the system, not the page, whether a window is seen », « Never trust a Tauri
  window getter », « Keep a state that each window reports per window », « End
  Jarvis from a page through Tauri's core `app.exit` »;
  [ADR-0048](decisions/ADR-0048-tray-icon-per-system.md),
  [ADR-0049](decisions/ADR-0049-hud-window-lifecycle.md),
  [ADR-0050](decisions/ADR-0050-start-with-the-computer.md),
  [ADR-0051](decisions/ADR-0051-orb-menu.md), JAR-196.

**H13. The HUD's tooling matches the project's Node and npm.**
- Ask: does a dev dependency need Node newer than 20.19/22.12, are Vitest's
  settings kept out of `vite.config.ts`, and was an npm dependency added with npm
  11?
- Check: read `package.json`'s `engines`, `docs/setup.md`, `vitest.config.ts`;
  `node --version`; `npx npm@11 install` and the lockfile's new `license` fields.
- Source: AGENTS.md, « Rules that were broken before » « Check a dev tool's Node
  `engines` », « Add an npm dependency to the HUD with npm 11 »; JAR-133, JAR-135.

**H14. A frame that offers navigation owes the way out of its last step.**
- Ask: does the last step of a journey offer « Terminer » and send the command that
  records completion, or disable « Suivant » forever?
- Check: read the journey's steps (`crates/jarvis-shell/src/lib/screens/Journey.svelte`
  and `crates/jarvis-shell/src/lib/screens/journey/`); a test that finishes the
  journey and reopens it.
- Source: AGENTS.md, « Rules that were broken before » « A frame that offers
  navigation owes the way out of its last step »; [ADR-0072](decisions/ADR-0072-onboarding-journey.md);
  JAR-263.

**H15. A new event carries its plugin scope in the same change.**
- Ask: is an event added to `EVENT_TYPES` without an `event_scope`, so no plugin
  can subscribe?
- Check: `grep -n "<event>" crates/jarvis-protocol/src/event.rs` and its
  `event_scope`; the test `every_event_has_a_widget_scope`.
- Source: AGENTS.md, « Rules that were broken before » « Give every event its plugin
  scope in the same change »; JAR-261, JAR-262.

**H16. An animation's CPU is measured in Chromium without a GPU, and reduced
motion is read by every screen.**
- Ask: does a new animation technique cost more than ENF-02 allows (52 % of a core
  for five SVG layers, against 6 % for one canvas at 10 fps and 9.2 % at 30 fps)?
  Does every screen read `reducedMotion` through `src/lib/still.ts`?
- Check: measure at rest with the browser's compositor disabled; `grep -rn
  "reducedMotion\|prefersReducedMotion" crates/jarvis-shell/src`.
- Source: AGENTS.md, « Rules that were broken before » « Measure an animation's CPU
  in Chromium without a GPU before keeping its technique », « A setting the core
  publishes only for the HUD is read by the HUD »; ENF-02, ENF-07; JAR-142,
  JAR-226, JAR-246.

## 13. Vendored code, dependencies and native libraries

**V1. Vendored code stays as upstream wrote it.**
- Ask: does the copy differ from upstream beyond the smallest change that works,
  is each change marked « Jarvis: » and listed in `vendor/README.md` with its
  upstream commit?
- Check: diff the folder against the upstream commit named in `vendor/README.md`;
  read `vendor/*/rustfmt.toml`; the file-length and lint checks exclude `vendor/`
  ([ADR-0042](decisions/ADR-0042-pocket-tts-voices.md)).
- Source: docs/rules/code.md, « Code rules » Vendored code; [ADR-0042](decisions/ADR-0042-pocket-tts-voices.md).

**V2. A vendored pre-release has its exception, written in an ADR, and the check
accepts it.**
- Ask: does `check-prereleases.mjs` accept a pre-release that no ADR names?
- Check: `node .github/scripts/check-prereleases.mjs`; the exception names the crate
  and version, the agreement and its date.
- Source: docs/rules/code.md, « Code rules » Vendored code; `docs/decisions/`;
  [ADR-0040](decisions/ADR-0040-ort-release-candidate-for-the-wake-word.md).

**V3. A third-party binary ships with its license and notices.**
- Ask: does the installer ship an archive's DLL without the archive's `LICENSE`
  and `ThirdPartyNotices.txt`?
- Check: read the extraction script (`.github/actions/*` or the bundle script); it
  lists every shipped file with its digest, notices included.
- Source: AGENTS.md, « Rules that were broken before » « Ship a third-party binary
  with the license and notices of the archive it comes from »; JAR-219.

**V4. `cargo deny` is strict, and its exception lists are empty or justified.**
- Ask: is an advisory ignored without the human's agreement, a license exception
  unencountered, or a source allowed from git?
- Check: `cargo deny --all-features check -D advisory-not-detected
  -D license-exception-not-encountered`; read `deny.toml` (`yanked = "deny"`,
  `ignore = []`, `unknown-git = "deny"`).
- Source: AGENTS.md, « Checks are never bypassed », « Checklist » A library before
  code; `deny.toml`; [ADR-0008](decisions/ADR-0008-dependency-version-policy.md).

**V5. A CI cache key that changes does not leave its old entry behind.**
- Ask: does a manifest change on `main` add a cache entry that nothing deletes,
  past GitHub's 10 GB limit?
- Check: `gh api repos/{owner}/{repo}/actions/caches` for the size;
  `.github/workflows/cache-cleanup.yml` keeps the newest entry per job and system.
- Source: AGENTS.md, « Rules that were broken before » « A CI cache key that changes
  leaves its old entry behind »; JAR-50.

**V6. A dependency bot's configuration is dry-run on this repository before it is
relied on.**
- Ask: does Renovate read the locked versions of the npm workspace (not the hoisted
  root ones), and does a grouped rule keep the preset's `groupSlug`?
- Check: `renovate --platform=local --dry-run=lookup` with Node 24.22 or later
  (`npx -p node@24 -p renovate@<version> -- renovate …`); read
  `.github/renovate.json`.
- Source: AGENTS.md, « Rules that were broken before » « Dry-run a dependency bot's
  configuration on this repository before relying on it »;
  [ADR-0019](decisions/ADR-0019-renovate-dependency-updates.md),
  [ADR-0021](decisions/ADR-0021-quieter-renovate.md).

**V7. Each update channel is checked with its own updater, and a downloadable file
sits on a published Release.**
- Ask: does one list of endpoints let an older channel's manifest hide a newer
  one? Is a beta manifest served from a draft Release?
- Check: read the shell's updater (`crates/jarvis-shell/src-tauri/src/updates/`);
  it builds one updater per endpoint and keeps the first actual update; a beta
  Release is published at once as a prerelease, and the live Release stays a draft
  until the human reads it.
- Source: AGENTS.md, « Rules that were broken before » « Check each update channel
  with its own updater », « A file another machine downloads must sit on a published
  Release »; [ADR-0066](decisions/ADR-0066-update-manager.md); JAR-254.

## 14. Measurement and the voice chain

The voice chain is the part of the repository where a measure is easiest to trust
wrongly. These points apply to a bench, a model choice and a tuning change.

**M1. A voice's intelligibility is measured before its speed is trusted.**
- Ask: is a faster voice kept although it loses words (Supertonic 3 at 2 steps: WER
  52 %, against 3 to 9 % at 5)?
- Check: the bench's WAV files transcribed by the recognizer bench; the report's
  word error rate.
- Source: AGENTS.md, « Rules that were broken before » « Measure a voice's
  intelligibility before trusting its speed »; JAR-86.

**M2. A lexicon voice's skipped words are counted.**
- Ask: does a lexicon voice skip inflected forms (`degrees`, `minutes`, « Jarvis »)
  and hide it in a debug log?
- Check: read the engine's lexicon and the OOV warning; the WER on a corpus with
  inflected words.
- Source: AGENTS.md, « Rules that were broken before » « Count the words a lexicon
  voice skips before trusting its speed »; JAR-123.

**M3. The engine's implementation is read before a voice is measured through it.**
- Ask: does the code assume streaming, a precomputed voice state or a language the
  engine does not provide (Pocket TTS re-reads the prompt per sentence; Kyutai's
  French export needs a start token)?
- Check: read the locked engine source (sherpa-onnx, the vendored Kyutai code); the
  measure explains what the engine really does.
- Source: AGENTS.md, « Rules that were broken before » « Read the model's
  implementation in sherpa-onnx before measuring a voice through it », « Read a
  library's release notes before porting code written for an older major »;
  [ADR-0042](decisions/ADR-0042-pocket-tts-voices.md).

**M4. The audio a recognizer decodes is counted, not only the audio it is given.**
- Ask: does the adapter feed the last seconds again after an end of utterance (RTF
  1.14 against 0.76)?
- Check: count the samples decoded (the `SttEngine`'s own counter); an A/B on one
  file with each setting isolated.
- Source: AGENTS.md, « Rules that were broken before » « Count the audio a
  recognizer decodes, not only the audio it is given »; JAR-85.

**M5. A scene is padded before a streaming recognizer ends it, and a cut word keeps
its margin.**
- Ask: does `finish` feed no padding (Nemotron never decodes the last 1.12 s)? Is a
  short word cut at -34 dBFS with no margin (the « s » of « stop » lost)?
- Check: read the bench's scene and the short-take cut; 2 s of silence after each
  scene, 100 ms on each side of the word.
- Source: AGENTS.md, « Rules that were broken before » « Pad a scene's end before a
  streaming recognizer finishes it », « Keep a margin around a word cut out by its
  loudness »; JAR-98, JAR-103.

**M6. A lone wake word is judged by where and how long it is, never by a
transcript, and a synthetic clip is checked before thousands are generated.**
- Ask: does a take get rejected because a recognizer transcribed « Jarvis » as
  « Ciao »? Was a generated voice checked saying « Jarvis » before a corpus was
  built?
- Check: one VAD segment just after the cue, of a lone word's length
  (`personal.serie_take`); a recognizer on a sample clip.
- Source: AGENTS.md, « Rules that were broken before » « Judge a lone wake word by
  where and how long it is, never by a transcript », « Check a synthetic clip with a
  recognizer before generating thousands »; JAR-89, JAR-90.

**M7. A GPU run is proven on the GPU, and torch is installed from the CPU index
only unless the tower's exception applies.**
- Ask: does sherpa-onnx fall back to the CPU with only a log line? Did a torch
  install pull CUDA, filling the shared disk?
- Check: read the stderr of the probe and of every synthesis process; `OwwFeatures`
  checks `session.get_providers()`; `gpu.preload` loads NVIDIA's pip libraries by
  path; `uv pip install --index-url https://download.pytorch.org/whl/cpu
  --dry-run` (versions end in `+cpu`), with the tower's own requirements file
  (`scripts/wakeword/requirements-tower-*.txt`) the only exception.
- Source: AGENTS.md, « Rules that were broken before » « Install torch on Linux from
  the CPU index only », « Prove a GPU run is on the GPU, in every process »;
  JAR-124.

**M8. A bench runs from a copy of its binary, and a speed-up is measured at rest
under the bench lock.**
- Ask: did another worktree's build overwrite the bench binary? Did a warm-up look
  like a gain while other work built?
- Check: run the copy outside the shared `target/`; run heavy model tests one at a
  time (`test-group`); measure at rest before keeping the change.
- Source: AGENTS.md, « Rules that were broken before » « Run a bench from a copy of
  its binary outside the shared `target/` », « Measure a speed-up at rest, under the
  bench lock, before keeping it »; JAR-85, JAR-96.

**M9. A user's setting is scaled where its values matter.**
- Ask: does a sensitivity count in hundredths, so the useful value near 1 is out of
  reach? Is it logarithmic in the margin, anchored on each stage's measured
  threshold?
- Check: read the setting's mapping and its table in docs/rules/numbers.md (« Wake word
  sensitivity »); a test over the range.
- Source: AGENTS.md, « Rules that were broken before » « Scale a user's setting
  where its values matter »; JAR-130.

**M10. A voice comes from `models.lock`, never named in code.**
- Ask: does a language with no `[models.voice]` entry get another language's voice?
- Check: read `models.lock` and the voice lookup; it returns `TtsError::NoVoice`,
  not a fallback.
- Source: AGENTS.md, « Rules that were broken before » « Read a voice from
  `models.lock`, never name one in code »; [ADR-0032](decisions/ADR-0032-speech-synthesis-voices.md),
  [ADR-0035](decisions/ADR-0035-speech-engine-voices-and-priority.md).

**M11. A second model session's memory and cores are measured before it is
chosen.**
- Ask: does a second recognizer add 713 MB resident and take twice as long on the
  same cores?
- Check: measure resident memory and decode time; prefer decoding the take on the
  listening thread, one chunk per block.
- Source: AGENTS.md, « Rules that were broken before » « Measure a second model
  session's memory and cores before choosing it »; JAR-122, JAR-126.

**M12. A large resource is freed away from the thread that must keep time.**
- Ask: does a swapped-out voice free a 67 MB model on the synthesis thread between
  two sentences?
- Check: read `VoiceSwitch`; it keeps the voices it replaced until the next switch.
- Source: AGENTS.md, « Rules that were broken before » « Free a large resource away
  from the thread that must keep time »; JAR-99.

**M13. A speed of 0 means not measured, and a load's first reading is dropped.**
- Ask: is llama-server's 0 first-token speed shown as a measure? Is a telemetry
  load read as the difference of two readings, its first value covering the whole
  pause?
- Check: read `telemetry.tick`'s construction; it drops the first reading of each
  feed and shows no speed for 0.
- Source: AGENTS.md, « Rules that were broken before » « llama-server sends a speed
  of 0 for the first token »; JAR-195.

## 15. Git and documentation

**G1. Trunk-based: a branch from an up-to-date `main`, one ticket, one pull request,
squash merge.**
- Ask: does the branch follow the naming, and does the pull request target `main`
  with one ticket's work?
- Check: `git branch --show-current`; `gh pr view --json baseRefName,title`;
  `git log --oneline origin/main..HEAD`.
- Source: AGENTS.md, « Git workflow »; [ADR-0009](decisions/ADR-0009-trunk-based-development.md).

**G2. Commits are short Conventional Commits with a `Fixes: JAR-N` or `Refs: JAR-N`
footer, and no AI attribution.**
- Ask: does the subject say what changed, does the footer close or link the ticket,
  and is there a co-author or « generated with » line?
- Check: `git log -1 --format=%B`; the ticket closes on merge only with `Fixes:`.
- Source: AGENTS.md, « Git workflow ».

**G3. Commit and push only when the human asks, and never commit a secret.**
- Ask: was a push made without being asked? Is `.env`, a key or a token in the
  change?
- Check: `git status`; `git diff origin/main --name-only | grep -i "env\|key\|token\|secret"`;
  the repository's `.gitignore`.
- Source: AGENTS.md, « Git workflow ».

**G4. The pull request updates what it built in `docs/architecture.md` (planned →
built).**
- Ask: does the architecture page still say « planned » for a part this change
  built, or « built » for one it removed?
- Check: `git diff origin/main -- docs/architecture.md`; read the part's status.
- Source: AGENTS.md, « Git workflow »; `docs/architecture.md`.

**G5. Doc links use a full path, and `cargo doc` stays warning-free.**
- Ask: does a link point at a private item, a relative path that a move breaks, or
  an item named only by `Self`?
- Check: `cargo doc --workspace --no-deps --all-features` with `-D warnings`;
  `grep -rn "](.*\.rs" docs README.md`.
- Source: AGENTS.md, « Rules that were broken before » « Doc links survive a move »;
  [API Guidelines C-LINK](https://rust-lang.github.io/api-guidelines/checklist.html).

**G6. All repository content is in English.**
- Ask: is a commit message, a comment, a doc or a test name written in another
  language?
- Check: read the diff; `grep -rnP "[àâçéèêëîïôûùüÿœ]" <changed files>` (UI strings
  and quoted spec words excepted).
- Source: docs/rules/code.md, « Code rules ».

**G7. No secret, key or token is committed.**
- Ask: does the change add a `.env` file, a key, a token, a password or a
  credential?
- Check: `git diff origin/main --name-only`; `grep -rni "secret\|token\|password\|api_key" <changed files>`;
  `.gitignore`.
- Source: AGENTS.md, « Git workflow » last bullet, « Checklist » Safe.

## 16. Allocations

The project follows the Rust Book's ownership rules and its comparison of loops
and iterators (chapters 4 and 13.4), and the API Guidelines' caller control. A
refactor ticket of the project (`07 · Nettoyage et refactor`) applies these
points to its part, hot paths first: the audio callback and the voice threads,
the agent loop and the model stream, the event bus and the HUD stream, and the
plugin gateway (JAR-293).

**AL1. Nothing that grows is copied, and a value is changed in place.**
- Ask: does a growing value (a conversation, an answer being split, a request's
  message list) get rebuilt or cloned at each step, instead of being built once,
  mutated (`push`, `extend`, `retain`, `clear` then reuse) and moved? Is a simple
  state a `Copy` on the stack rather than a `Vec`/`String` built for nothing?
- Check: read the loop and each `.clone()`, `.to_owned()`, `Vec::new()` and
  `String::new()` in it; `grep -rn "\.clone()" <changed files>`. The conversation
  is shared as `Arc<Turn>` (`TurnContext::history`) and the request's `messages`
  is grown, never copied (`jarvis-core/src/agent/run.rs`); the audio callback
  allocates nothing (`jarvis-voice/src/capture/backend.rs`,
  `jarvis-voice/src/tts/output/ring.rs`).
- Source: [Rust Book ch. 4](https://doc.rust-lang.org/book/ch04-00-understanding-ownership.html);
  AGENTS.md, « Rules that were broken before » « Never copy a value that grows at
  each step », « Checklist » Fast;
  [docs/code-examples.md](code-examples.md#iterators-copies-and-moves).

**AL2. Borrow rather than clone; a function takes what it needs.**
- Ask: does a function take `&T`, `&str`, `&[T]` or `&mut T`, and does a caller
  move a value rather than clone it? Is a `.clone()` left only for an `Arc`, a
  small `Copy`, or a value that genuinely outlives its original?
- Check: read each changed signature; `grep -rn "fn .*String\|fn .*Vec<" <changed
  files>` and ask whether a slice or a `&str` would do;
  [API Guidelines C-CALLER-CONTROL](https://rust-lang.github.io/api-guidelines/checklist.html);
  the lints already active in `[workspace.lints.clippy]`
  (`needless_pass_by_value`, `trivially_copy_pass_by_ref`,
  `large_types_passed_by_value`, `implicit_clone`, `inefficient_to_string` —
  pedantic; `unnecessary_to_owned` — perf).
- Source: Rust Book ch. 4; the [Clippy lint
  list](https://rust-lang.github.io/rust-clippy/master/index.html); the
  workspace enables `redundant_clone` (JAR-293, after a trial over the
  workspace); JAR-293.

**AL3. Zero-cost abstractions: iterators and closures, and no collection built
to be iterated once.**
- Ask: is a collection built only to be iterated again (a `collect()` followed
  by `join`, `len`, `contains` or another loop), or an `into_iter().cloned()`
  where `iter()` suffices? Is work redone per event that could be built once?
- Check: read each iterator chain; `grep -rn "\.collect" <changed files>` and say
  what the collection is for. A join or a measure is written into one String or
  a counting writer (`jarvis-protocol/src/tool.rs`'s `link_line` and
  `link_line_len`, `jarvis-core/src/agent/prompt/budget.rs`); `zip` pulls its
  left side first (point R5).
- Source: [Rust Book ch. 13.4](https://doc.rust-lang.org/book/ch13-04-performance.html);
  AGENTS.md, « Checklist » Fast, « Rules that were broken before » « Zip the
  shorter side first »; [`needless_collect`](https://rust-lang.github.io/rust-clippy/master/index.html#needless_collect)
  (enabled in `[workspace.lints.clippy]`; a `collect` that starts every worker
  before joining any keeps an `#[expect]` that says why).

**AL4. A performance change is measured before it is kept.**
- Ask: is a speed-up announced without a measure at rest, under the bench lock?
  Is a change kept only because it looks faster?
- Check: a bench measure at rest, under the bench lock (point M8); a change that
  gains nothing measurable but makes the code clearer is welcome and says
  « non mesuré ».
- Source: AGENTS.md, « Rules that were broken before » « Measure a speed-up at
  rest, under the bench lock, before keeping it »; JAR-293.

## 17. The `squares` model

`squares` is the course project (`D:\umarnlg\Master Logiciels surs\Prog bas niveau\squares`,
1 759 lines, 3 crates: `common`, a client, a server) that the human wants to find
again in Jarvis's layout (decided 2026-12-10, JAR-271 and JAR-292). Its code is on
the human's machine, not in this repository, so the examples below come from the
survey recorded in JAR-271 (2026-12-10), which names modules and not lines: a line
reads « not verified » until someone with the project opens it. AGENTS.md already
carries part of the model in « Module layout » (« Split by dependency too »,
« Edges hold the outside », ports and adapters); a point below cites the rule and
the point of this grid that judges it, and adds only the question `squares` raises
that they do not.

A refactor ticket records a pass, a fail or an open question for each of these ten
points, per crate, as for every point of the grid (« How to use it »).

**Q1. The shared contract is minimal.**
- In `squares`: `common` depends on no crate and holds only the vocabulary the
  client and the server share (`Position`, `SIZE`); lines not verified.
- Ask: does `jarvis-protocol` hold only the contract (types, ports, wire format),
  with the fewest dependencies, each one justified?
- Check: read `[dependencies]` of `crates/jarvis-protocol/Cargo.toml`, each entry
  against a use named in the crate; `cargo tree -p jarvis-protocol --depth 1`;
  `cargo deny check` (licenses, sources, bans; it has no per-crate rule for the
  contract crate). Today it lists `tokio` (feature
  `sync`: `mpsc` and `watch` in the ports of `traits.rs`, `mcp.rs`, the mocks),
  `tokio-util`, `futures`, `async-trait`, `toml`, `ts-rs`, `semver` and
  `parking_lot` (mocks only). The channels are in the port signatures, so they
  are part of the contract; whether `toml` and the mocks belong in the contract
  crate is a question for the human (see « Open questions »), not a change to
  make in a refactor.
- Source: AGENTS.md, « Checklist » Ports and adapters (`jarvis-core` depends on
  `jarvis-protocol` only); grid points P1, F2.

**Q2. Leaves first: the base types and rules import no neighbour.**
- In `squares`: `direction` imports nothing, `interpolation` only `Position`,
  `config` only `direction`, `shapes` only `Position`; lines not verified.
- Ask: is each type and rule a part is built on in a module that imports no
  sibling, and tested alone?
- Check: `node .github/scripts/check-module-cycles.mjs` (cycles); for leaves,
  `cargo modules dependencies -p <crate> --no-owns --no-externs` and read the
  edges out of the module, or `grep -n "^use \(crate\|super\)" <module>.rs`.
- Source: docs/rules/code.md, « Module layout » « Split by dependency too », check 1;
  grid points A1, A2.

**Q3. No outside library in the home-made business code.**
- In `squares`: `piston_window` (window, keyboard) appears only in `drawable`,
  `controls`, `gameloop` and `main`; the network (`std::net`, threads, channels)
  only in `network`; `entity`, `spawn`, `interpolation`, `config`, `direction`,
  `shapes`, `gjk` and `epa` import no outside library; lines not verified.
- Ask: does a module of rules ever import `tokio`, `rusqlite`, `sherpa-onnx`,
  `tauri`, `reqwest` or `rmcp`? Only an adapter does, behind a port.
- Check: `node .github/scripts/check-crate-responsibilities.mjs` (JAR-272, ADR-0041),
  plus the reads below for what it does not see.
- Source: docs/rules/code.md, « Module layout » « Edges hold the outside »; grid points F1, P1.

  *What the check covers, read in `check-crate-responsibilities.mjs` and
  `check-crate-responsibilities/responsibilities.mjs` (JAR-292):*
  - It reads the graph of `cargo modules dependencies` (0.28.0) and fails when a
    module uses an outside crate that the map gives to other modules, and when a map
    entry no longer applies. It maps 32 crates: `rusqlite`, `rusqlite_migration`,
    `keyring_core` and its stores, `sherpa_onnx`, `ort`, `cpal`, `rubato`,
    `reqwest`, `tauri` and its plugins, `sysinfo`, `libloading`, `pocket_tts` and
    others (57 entries, `PENDING` empty).
  - **Gap 1: a crate that is not in the map is free everywhere.** The script says
    so on purpose (« `serde`, `tokio` and the other vocabulary and format crates name
    no outside world »). The point Q3 asks the opposite for a module of rules:
    no outside library at all. `tokio` is imported by 27 files of `jarvis-core/src` (`use tokio…`, counted 2026-12-11) and
    `rmcp` (named by JAR-271 as an outside crate) is in no entry, though only
    `jarvis-plugins` and the plugins use it today. `tokio` stays free everywhere by
    the project's own rule: it is the async vocabulary of the ports, so this is not
    a violation to fix, and changing the rule is for the human.
  - **Gap 2: it reads a module's scope, not its body.** It sees `use` imports and
    the types of parameters, returns, fields and variants; not a path written in a
    function body, and not code under `#[cfg(test)]`. A crate named only inside a
    body passes unseen (`dbus` was missed once, in `priority/linux.rs`). Of the
    standard library, `std::fs`, `std::net` and `std::thread` are not seen at all
    (`--no-sysroot`): `squares` keeps `std::net` in `network` alone, and here
    `jarvis-core`'s `profiles/custom.rs` calls `std::fs::File::open`, which no
    check judges.
  - **Gap 3: `libc` and `windows-sys` are unresolved by cargo-modules 0.28.0**
    (the script's header), so neither is in the map.
  - **Proposals, for the human (not done here):** (a) a second list in the same
    check, `PURE`, naming the modules of rules that import no outside crate at all,
    with the same expiring-exception rule (an entry that no longer applies fails);
    (b) `rmcp` in the map, owned by `jarvis-plugins`; (c) whether `std::fs` and
    `std::net` count as « outside » for the rules of `jarvis-core`. Each adds a
    check; none removes one.

**Q4. A trait is the seam between the business and the outside.**
- In `squares`: the business trait `Shape` knows nothing about drawing; `Drawable`,
  written at the edge, adds it to every shape (`impl<T: Shape> Drawable for T`), so a
  new shape needs no change to the rendering and the reverse; line not verified.
- Ask: when the rules need the outside, is there a trait owned by the rules and
  implemented at the edge, with the contract's types and none of the
  implementation's? Is a trait kept only if it has two implementations or a test
  needs it (JAR-292: remove a layer that has neither)?
- Check: `grep -rn "pub trait" crates/jarvis-protocol/src`; for each, name its
  implementation and the test that uses a mock; `cargo tree -i <adapter crate>`
  shows no use case depends on it.
- Source: docs/rules/code.md, « Module layout » (« A trait is the seam when the rules need
  the outside »), « Checklist » Ports and adapters; grid points P1, P2, P6.

**Q5. Pure, generic algorithms, tested alone.**
- In `squares`: `gjk` and `epa` work on `&dyn Shape`, do no I/O, and have their tests
  in the module; lines not verified.
- Ask: does a rule run in a test with no thread, no disk, no network and no real
  clock?
- Check: `grep -ln "tokio::\|std::fs\|std::net\|Instant::now\|SystemTime" <rule module>`
  returns nothing; the module's tests run with `cargo test -p <crate> <module>` in
  milliseconds, with an injected clock where time matters.
- Source: AGENTS.md, « Rules that were broken before » (a race test holds the
  first operation open); grid points T4, S1.

**Q6. Functions take data and return data, with no hidden effect.**
- In `squares`: `controls::resolve(key, bindings)` only translates a key,
  `entity::simulate_local` only computes, `config::parse_args` validates the input
  and returns a `Result` at the program's entry; lines not verified.
- Ask: does a rule hide a side effect or a global state (a `static` mutable, a
  `lazy` cache, a log call that changes behaviour)? Is input validated once at the
  entry and returned as a `Result`?
- Check: `grep -rn "static mut\|thread_local!\|LazyLock\|OnceLock" crates/<crate>/src`
  and read each hit; a parse function returns `Result<Value, Error>` and is called
  at the edge; no `unwrap`/`expect` outside tests (clippy).
- Source: AGENTS.md, « Checklist » Safe (input parsed into typed structs, no
  `unwrap`); grid points S1, S4.

**Q7. `main` only wires.**
- In `squares`: `main` reads the arguments, builds, connects and starts the loop,
  with no rule in it; line not verified.
- Ask: do `Jarvis::assemble` and each `main` only compose (build the adapters, hand
  them to the core, start), with every decision in a module that a test calls?
- Check: read `crates/jarvis-shell/src-tauri/src/assembly.rs` (`assemble`) and
  `assembly/`, and each `main.rs`; a `main` with an `if` on a business value is a
  fail; `wc -l` on them.
- Source: AGENTS.md, « Checklist » Ports and adapters (« branched in
  `Jarvis::assemble` »); grid points P3.

**Q8. Concurrency behind a handle and messages.**
- In `squares`: `network::spawn` hides its thread and channels behind
  `NetworkHandle`; the other modules see only `Command` and `NetEvent`; lines not
  verified.
- Ask: does each task or thread have one owner type, a handle other modules call,
  bounded channels, a cancellation token and a span, with no lock held across an
  awaited wait that can be cancelled?
- Check: `grep -rn "tokio::spawn\|std::thread::spawn\|JoinSet" crates/<crate>/src`
  and read the owner of each; `grep -rn "unbounded_channel" crates plugins` and
  justify each hit (today: `shortcuts/queue.rs`, `voice/src/service.rs`, a mock and
  a test helper; not verified here whether each is bounded by its producer); the
  research on the actor model for the orchestrator and the listening is in
  `docs/research/jar-294-locks-and-actor-model.md` and ADR-0073 (Proposed), both in PR #299, not merged yet: whether
  to adopt it is the human's decision.
- Source: AGENTS.md, « Rules that were broken before » (bounded queues, every task
  an owner, no lock across a cancellable wait); grid points S5 to S9, S12.

**Q9. One module per responsibility, named after its role, and small.**
- In `squares`: `controls`, `spawn`, `interpolation`, `network`, `gameloop`; no file
  over 270 lines apart from the server; a reader finds a thing where they look for
  it; lines not verified.
- Ask: does each module have one role named in its file name (never a type's name),
  and does a reader find a thing without searching? Is any file near the limit?
- Check: `node .github/scripts/check-file-length.mjs` (500 lines, the limit of
  AGENTS.md); `find crates -name '*.rs' | xargs wc -l | sort -rn | head` for the
  ones nearest it. The 270-lines figure of `squares` is a measure of that project,
  not a rule here: the rule is 500 and « split before the next addition ».
- Source: docs/rules/code.md, « Module layout » (« Split by domain or role, never by type »,
  500 lines); grid points A5, D2.

**Q10. Programs that share only the contract.**
- In `squares`: the client and the server do not know each other; only `common`
  links them; lines not verified.
- Ask: do the HUD, the core, the plugins and the tools (`jarvis-cli`,
  `jarvis-bench`) share only `jarvis-protocol`, never each other's crates?
- Check: `cargo tree -p <program> --depth 1 -e normal` for each binary and plugin
  and `node .github/scripts/check-crate-graph.mjs` (JAR-289), which fails on a
  dependency between workspace crates that its list does not allow; the graph of
  `docs/architecture.md` is the expected one.
- Source: AGENTS.md, « Checklist » Ports and adapters (plugins and the core meet
  through the protocol); grid points P1, P6.

## 18. Business types

The human wants the type system to carry Jarvis's business rules everywhere
(decided 2026-12-10, JAR-307): a finite value is an enum with its behaviour, and
an invalid state does not compile. AGENTS.md already holds part of it: « a rule
lives with the data it protects (a type that cannot hold an invalid value, not
callers that check it) » (« Checklist », DDD, judged by point D3), « parse input
into typed structs with `deny_unknown_fields` », and « A stored value Jarvis
cannot read is an error, never a default ». The points below add what they do not
say. Each was read in the source it cites; nothing is quoted from memory.

A refactor ticket records a pass, a fail or an open question for each point, per
crate, as for every point of the grid (« How to use it »). **The wire never
changes silently**: a serialized name, a generated TypeScript binding or a stored
value changes only with a written reason and a migration (point B9).

**B1. A finite business value is an enum that carries its behaviour.**
- Ask: is a direction, state, step, mode, action, permission, language or phase a
  `String`, a `&str` compared with literals, or a pair of `bool`s? Do its
  `as_str()`, `index()`, `next()` or `delta()` live in the enum's `impl`, rather
  than in a `match` repeated by several modules? Is an `ALL` constant declared
  when the set is walked in a defined order, instead of a local list that can miss
  a variant?
- Check: `grep -rnE '(==|!=) ?"[^"]+"' <changed files>` and `grep -rn 'as_str()
  {' <changed files>`; the same `match` over one enum in two modules; a
  `const …: &[&str]` that repeats an enum's variants. `Direction` with `ALL` is
  the model (`squares`, § 17).
- Source: [Rust Book ch. 6.1](https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html)
  (« an enum value can only be one of its variants »);
  [API Guidelines C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html)
  (« Use a deliberate type (whether enum, struct, or tuple) to convey
  interpretation and invariants »); JAR-307.

**B2. A `match` over a domain enum is exhaustive and has no `_ =>`.**
- Ask: does a `_ =>` or a binding catch-all (`other => …`) stand for variants of an
  enum of this repository, so that a variant added later compiles without anyone
  deciding what it does there?
- Check: `cargo clippy --workspace --all-targets --all-features -- -W
  clippy::wildcard_enum_match_arm` (a restriction lint, off by default, tried on
  the workspace: 18 alerts on 2026-12-11, listed in ADR-0076's trial and in JAR-307).
  A foreign enum that is `#[non_exhaustive]` (`syn::Item`, `pulldown_cmark::Event`)
  needs its `_`, and says so in an `#[expect(…, reason)]` (ADR-0041).
  `match_wildcard_for_single_variants` (pedantic, already on through `pedantic`)
  covers the case of one missing variant.
- Source: [Rust Book ch. 6.2](https://doc.rust-lang.org/book/ch06-02-match.html)
  (« Matches in Rust are exhaustive »; the catch-all `_` « meets the requirement
  that `match` must be exhaustive », so it hides what a new variant must do);
  [Rust Book ch. 19.3](https://doc.rust-lang.org/book/ch19-03-pattern-syntax.html)
  (a match guard is not checked for exhaustiveness); the Clippy lint
  `wildcard_enum_match_arm` (restriction), read in
  `clippy_lints/src/matches/mod.rs`.

**B3. A conversion happens once, at the border, then the business code holds the
enum.**
- Ask: does the code that reads a configuration file, an environment variable, a
  command argument, a manifest or a protocol message turn the text into the enum
  there (`FromStr`, `TryFrom`, `serde`), with an unknown value an error the user
  can read, and does nothing below it compare the text again?
- Check: `grep -rn 'as_str()' <changed files>` below the border; a function that
  takes `&str` and parses it again.
- Source: Lexi King, « [Parse, don't validate](https://lexi-lambda.github.io/blog/2019/11/05/parse-don-t-validate/) »
  (« the difference between validation and parsing lies almost entirely in how
  information is preserved »; « Push the burden of proof upward as far as
  possible, but no further »); docs/rules/data-and-config.md, « A stored value Jarvis cannot read is
  an error, never a default ».

**B4. A `String` stays for a value that is really free or descriptive.**
- Ask: is the `String` a text the user or a plugin writes (a title, a message, an
  OS name with its version shown to the user), and not one of a closed set?
- Check: read the field's documentation and its uses; if every use compares it to
  the same few literals, point B1 applies.
- Source: JAR-307; [API Guidelines C-NEWTYPE](https://rust-lang.github.io/api-guidelines/type-safety.html)
  for a free text that still needs its own type (an id).

**B5. A value with an invariant is a newtype with a validating constructor.**
- Ask: does a type have a private field and one way to build it (`fn parse(…) ->
  Result<Self, E>` or `Option<Self>`), and does a function that needs the checked
  value take the type, not the raw `String` or number it checks again?
- Check: `grep -rn "pub struct .*(pub " crates plugins` (a public field defeats
  the constructor); two functions that validate the same value; judged with D3.
- Source: API Guidelines [C-NEWTYPE](https://rust-lang.github.io/api-guidelines/type-safety.html)
  (« Newtypes can statically distinguish between different interpretations of an
  underlying type ») and [C-NEWTYPE-HIDE](https://rust-lang.github.io/api-guidelines/future-proofing.html)
  (« A newtype can be used to hide representation details while making precise
  promises to the client »); « parse, don't validate » (point B3).

**B6. A `bool` that carries a state, or two that must not both be true, is an
enum.**
- Ask: does a struct hold several `bool`s of which some combinations never
  happen (a phase written as `busy`, `ready`, `installing`), or does a function
  take a `bool` whose two values the call site cannot read? Is a `bool` field
  documented « ignored when the other is false »?
- Check: `struct_excessive_bools` and `fn_params_excessive_bools` (pedantic, on:
  default maximum 3 per struct and per function; `CoreSettings`'s eight
  independent switches carry the one `#[expect]`); below that threshold, read each
  struct with two or more `bool`s. A `bool` that is one on/off switch the user
  sets (`enabled`, `voice_output`) stays a `bool`.
- Source: API Guidelines [C-CUSTOM-TYPE](https://rust-lang.github.io/api-guidelines/type-safety.html)
  (« Arguments convey meaning through types, not `bool` or `Option` »); the
  Clippy lints `struct_excessive_bools` and `fn_params_excessive_bools` and their
  `max-struct-bools` and `max-fn-params-bools` settings (default 3), in the
  [lint configuration](https://doc.rust-lang.org/clippy/lint_configuration.html).

**B7. A typestate is kept only where it prevents a real or plausible bug.**
- Ask: does an object have transitions where a method makes sense in one state
  only (a call executed only once approved), and would the bug be possible with
  the plain type? Does the typestate fit how the object is stored (a collection
  of mixed states needs an enum around it)? Is the reason written?
- Check: the ticket's candidate list is judged in ADR-0076; a new typestate says in
  its documentation which bug it prevents. A transition consumes `self`.
- Source: [The Embedded Rust Book, « Typestate Programming »](https://docs.rust-embedded.org/book/static-guarantees/typestate-programming.html)
  (« the encoding of information about the current state of an object into the
  type of that object ») and its « Design contracts » page (« this incurs no
  runtime cost »); Cliffle, « [The Typestate Pattern in Rust](https://cliffle.com/blog/rust-typestate/) »
  (« encodes information about an object's run-time state in its compile-time
  type »); [Rust Book ch. 10.1](https://doc.rust-lang.org/book/ch10-01-syntax.html)
  (generics cost nothing at run time: « monomorphization »); the cost
  (generics, heavier signatures) is JAR-307's, not the sources'.

**B8. In the HUD, a union of literals and a discriminated union replace a
`boolean` and a free `string`.**
- Ask: is a state a `string` or two `boolean`s where a union (`'idle' | 'busy'`)
  or an object with a `kind` would say it? Does a `switch` over a union end with
  no `default:` that hides a new member, or with a `never` check? Are the types
  the generated protocol ones, never declared again beside them (AGENTS.md)?
- Check: `grep -rn "default:" crates/jarvis-shell/src --include=*.ts
  --include=*.svelte`; `svelte-check` (TypeScript `strict`, already on) refuses
  a comparison with a literal outside the union. A type-aware `typescript-eslint`
  rule, `switch-exhaustiveness-check`, would refuse a missing member; the HUD has
  no ESLint today, adding it is a proposal in JAR-307.
- Source: [TypeScript Handbook, Narrowing](https://www.typescriptlang.org/docs/handbook/2/narrowing.html)
  (« discriminated unions », « exhaustiveness checking » with `never`);
  [Literal types](https://www.typescriptlang.org/docs/handbook/2/everyday-types.html#literal-types);
  typescript-eslint, [`switch-exhaustiveness-check`](https://typescript-eslint.io/rules/switch-exhaustiveness-check/).

**B9. The wire does not change without a written reason and a migration.**
- Ask: does turning a `String` or a `bool` into a type change a serialized name,
  a generated TypeScript binding, a column or a value stored in a file? If so, is
  there a reason in the pull request, a migration of what is stored (a
  `PROTOCOL_VERSION` bump when a message changes), and a test that reads the old
  form?
- Check: `git diff` of `crates/jarvis-shell/src/lib/protocol` after
  `cargo test -p jarvis-protocol`; the type keeps its `#[serde(rename…)]` and
  `as_str()` returns the former text.
- Source: docs/rules/code.md « Protocol » rules and docs/rules/data-and-config.md « A stored value Jarvis cannot read is
  an error, never a default »; ADR-0006 (bindings); the human's order of
  2026-12-11 (JAR-307).

**B10. The system is chosen by `#[cfg]` or injected, never read by business code.**
- Ask: does an enum of operating systems (`OperatingSystem::current()`) appear in
  business code? It may exist only at the border (the shell, the composition) and
  is injected.
- Check: `node .github/scripts/check-os-less.mjs` (JAR-290); a test that reads
  `std::env::consts::OS` itself proves nothing on the other system (JAR-61).
- Source: docs/rules/code.md, « Code rules » (business code never names a system), ADR-0014;
  JAR-290, JAR-61.

## Open questions

These are decisions the grid cannot make from AGENTS.md alone. Each refactor
ticket that meets one records its answer here and in the ticket.

1. **Who fixes a violation the grid finds?** This ticket (JAR-271) is
   documentation only. For a refactor ticket, should a violation found outside its
   part be fixed in the same pull request, or filed as its own ticket with the grid
   point cited? The ticketing rule says one ticket, one pull request; the refactor
   goal says leave no known violation behind. Proposed: a violation inside the
   ticket's part is fixed there; one outside it gets a ticket naming the grid
   point.
2. **Who keeps the coverage appendix true?** AGENTS.md gains a rule with almost
   every fix. A new rule that no grid point judges would leave the promise « every
   AGENTS.md rule has a point » false without any check noticing. Proposed: a
   `node --test` check that reads AGENTS.md and this page, as
   `.github/scripts/check-file-length.mjs` does for lengths; it needs a stable
   marker per rule in this page. Not built here (documentation only).
3. **May a refactor ticket change behaviour?** The grid asks for a test and a
   lesson, which a pure move should not need. Proposed: a refactor preserves
   behaviour, and a behaviour change is a separate ticket; a move that reveals a
   bug fixes it with its test, as any bug fix does.
4. **Which numbers are still proposed?** The table of docs/rules/numbers.md marks several
   values « proposed… to be confirmed by the human ». The grid checks that a
   number matches the table, not that the table's proposal was confirmed. Who
   confirms them, and when, is not decided here.
5. **Does the contract crate keep `toml` and the mocks, and may a rules module
   import `tokio`?** `jarvis-protocol` depends on `toml` and carries the mocks
   behind a feature, and the outside-crate check leaves `tokio` free everywhere
   (point Q1, Q3). `squares`' `common` has no dependency at all. Proposed, for the
   human to decide and not for a refactor ticket to change: keep `tokio` (the
   ports' channels are the contract), and judge `toml` and the mocks one by one.

## Appendix A. Every rule of AGENTS.md and where it is judged

The rows quote each rule by its opening words; the point column names the grid
point(s) that ask its question. A rule with more than one point is judged by each
of them. Every rule of the sections « Before you write code », « Checks are never
bypassed », « Checklist for every change », « Rules that were broken before »,
« Code rules », « Module layout », « Tauri and HUD rules » and « Git workflow »
appears below; the table « Numbers from the specification » is covered by N1 and
N5, and the « Official references » table by C4.

Since ADR-0075 these rules are no longer in one file: the root `AGENTS.md` keeps the first three sections and the git workflow, and every other rule is in the file of its zone or theme (`docs/rules/`, a crate's or `plugins/`'s `AGENTS.md`). The rows below keep the rule's opening words, which are unchanged; `docs/rules/README.md` maps each rule to its file. This grid is a reference for reviews: no `AGENTS.md` imports it, so it is not read unless a task opens it.

### A.1 Before you write code

| Rule | Point |
|---|---|
| Read the Linear ticket (team JAR) and the specification sections it cites (§x, EF-xx, ENF-xx); the spec is not in this repository, so a requirement it does not decide is asked for, never guessed | C13, N1 |
| Read `docs/decisions/` (the ADRs) and the section of `docs/architecture.md` for the part you touch; ADRs are binding | C13 |
| Open leads in `docs/research/` are **not** decisions: prototype before relying on them | C13 |

### A.2 Checks are never bypassed

| Rule | Point |
|---|---|
| Never skip a check: no `git push --no-verify` or `git commit --no-verify`, no step removed, no test `#[ignore]` | C1 |
| Never weaken a check without the human's explicit agreement | C2 |
| An exception says why, and goes when it no longer applies | C2 |
| Report a check you could not run (a system you do not have, a tool that cannot install) as not run, never as passed | C7 |

### A.3 Checklist for every change

| Rule | Point |
|---|---|
| Safe: input from the model, the webview, a file or a plugin is parsed into types with `deny_unknown_fields` | S1, S2, S3, S4 |
| Concurrent: no blocking I/O on an async thread or under a lock, bounded queues, owned and spanned tasks | S5, S6, S7, S8, S9, S12 |
| Fast: nothing copied that grows; nothing redone per event that can be built once; no polling; no allocation in the audio callback | R1, R5, S10, S11 |
| A library before code: search crates.io and docs.rs before writing a parser, a protocol, an OS wrapper or a concurrency primitive | L1, L2 |
| Ports and adapters: `jarvis-core` holds use cases and depends on `jarvis-protocol` only | P1, P2, P3, P4 |
| DDD: names come from the specification's language; a module is named after its domain role | D1, D2, D3, D4 |
| Numbers: from the table below or the specification; a missing one is asked for | N1 |
| Researched: when unsure of a behaviour, a default or a practice, search the web and the crate's source, and cite it | C4 |
| Proven: every fix has a test, named, that a mutation of the fix makes fail | C3, T1 |
| Recorded: `docs/architecture.md`, the ADRs and this file change in the same pull request | C5 |

### A.4 Rules that were broken before

The lessons, and the four triggers above them, in the order AGENTS.md lists
them. The links of the original rule are kept as their text, so no anchor of this
page is implied.

| # | Lesson (opening words) | Point |
|---|---|---|
| 1 | fix a bug or a mistake, yours or someone else's; | C8 |
| 2 | are corrected by a review or by the human; | C8 |
| 3 | drop an approach that did not work; | C8 |
| 4 | hit behaviour that surprised you: a crate default, a lint that differs between versions, a compiler error with a non-obvious fix. | C8 |
| 5 | **The core holds no business features** (spec §5, principle 1): orchestration, agent engine, permissions and plugin hosting only. Features such as… | P4 |
| 6 | **A plugin that acts between tool calls sends its notices from a task started in `on_initialized`**: that is the only point its server gets the cli… | S34 |
| 7 | **Jarvis must run on the i5-3470, and is judged on larger machines**: a latency of the spec (ENF-01, §6.1, §6.2) measured on the i5 is reported as… | N2 |
| 8 | **Use the spec's numbers, never your own.** If you write a timeout, a budget or a latency in code or docs, it must match the table below. If a valu… | N1 |
| 9 | **"Always allow" covers one precise argument value**, never a whole tool that asks for confirmation (ADR-0010). A path in a protected folder is ask… | S2 |
| 10 | **Never edit an accepted ADR.** A changed decision gets a new ADR that supersedes the old one, and the old one's status says what is superseded. | C5 |
| 11 | **No fake data or invented API behaviour.** Verify crate features and versions on docs.rs or the crate's README before using them. Check a crate's d… | C4 |
| 12 | **A write that must survive a crash** goes to a temporary file with a unique name (`tempfile::NamedTempFile`), then `sync_all()`, then `persist`. W… | S15 |
| 13 | **Record one key of a file the user edits, never the whole parsed struct**: `profile.select` and `voice.output` rewrote `config.toml` from `Config`… | S16 |
| 14 | **Search the ADRs for a value before changing it**: `voice_output: false` in the composition root was ADR-0022's decision, and reading the setting… | C4 |
| 15 | **A stored value Jarvis cannot read is an error, never a default.** An unknown enum value or a negative timestamp in the database returns an error;… | D6 |
| 16 | **A default filled in for the user is not a choice**: `or_catalogue` makes a first start's `8gb` profile active without writing it, so the assembly… | D7 |
| 17 | **A `ready` phase speaks only for the models the installer listed**: the language model and its projector join the list once the journey wants them… | S20 |
| 18 | **A child module never holds the parent's service type**: `onboarding/host.rs` took an `Arc<Onboarding>` and made the parent↔child cycle `check-mod…` | A3 |
| 19 | **A frame that offers navigation owes the way out of its last step**: the journey disabled « Suivant » on `ready` and never sent `onboarding.finish…` | H14 |
| 20 | **The HUD's second person is tutoiement, and a test guards it**: the seven onboarding sentences were written in « vous » beside a HUD that tutoie;… | H7 |
| 21 | **When a test fails, find which side is wrong** before changing anything: never bend the test to fit the code, nor the code to fit a wrong test. | C3 |
| 22 | **A fact that changes is updated everywhere.** A new crate goes in the workspace `members` (and in `[workspace.dependencies]` once another crate in… | A10 |
| 23 | **Check file length before you finish**: a file past about 500 lines is split as soon as it gets there (see Module layout), not in a later change.… | A7 |
| 24 | **Doc links survive a move**: link with a full path (``Turn``, `crate::StorageError::Io`), and never to a private item; `cargo doc` with `-D warnin…` | G5 |
| 25 | **Run clippy, not only `rustc`, on code for another system**: the Linux and macOS folder lists compiled alone for their targets, but `doc_markdown`… | O4 |
| 26 | **Clippy differs between versions**: CI runs the latest stable, other contributors may run an older one. A proper noun that `doc_markdown` flags (`…` | O4 |
| 27 | **A port takes the contract's types, never an implementation's**: shared traits and their types go in `jarvis-protocol`. The agent loop's `ChatMode…` | P2 |
| 28 | **Never copy a value that grows at each step**: build it once, add to it, and move what is not needed any more. The agent loop copied the whole con… | R1 |
| 29 | **Never hold a lock across a wait that someone may need to cancel**: spawn the work, keep only its cancel token behind the lock, and race every wai… | S6 |
| 30 | **A test fake keeps the trait's contract, cancel safety included**: the fake `ServerProcess::wait` polled a oneshot again after `select!` dropped i… | T7 |
| 31 | **Check a request before any side effect it causes**: `profile.select` ended the running turn before finding out that the profile did not exist, so… | S19 |
| 32 | **A cancelled task checks its token before every side effect it starts**, not only at its waits: one delta completed two sentences and the second w… | S12 |
| 33 | **A test asserts a measure's value, not only its presence**: `first_word_ms.is_some()` let a wrong origin (the turn's start instead of the end of s… | T2 |
| 34 | **Test the dispatch of a server, not only the function it calls**: `plugins/screen`'s tests covered `look()` and its zones but never `Screen::call_…` | T9 |
| 35 | **A task that owes an end event gets a guard on its `JoinHandle`**: a panic in the turn's task would have left the HUD waiting for a `turn.ended` t… | S9 |
| 36 | **Wait for an effect before dropping its owner in a test**: a test dropped the orchestrator right after emitting a barge-in, and the listener, hold… | T11 |
| 37 | **Never await a passing state on a `watch` channel**: it keeps only the latest value, so a fast restart replaced `starting` with `ready` and a test… | T11 |
| 38 | **Set an environment variable for one test in a child process**: re-run the test binary (`std::env::current_exe()` with `--exact <test>`) with the… | T6 |
| 39 | **Run `cmd /C` with one word per argument**: a single argument with spaces is quoted in a way `cmd` misreads, and the command silently did nothing. | O3 |
| 40 | **Prove a process was killed by its timing, not its exit code**: a process killed by closing its Windows job object reported success (code 0), and… | T14 |
| 41 | **Count Windows processes with `sysinfo`, never a PowerShell per check**, and mark a test's process with the whole process id: `Get-CimInstance` st… | T14 |
| 42 | **Parse a format or wrap an OS API with its reference crate, never by hand**: search crates.io and docs.rs before writing a parser or FFI. The SSE… | L1 |
| 43 | **`#[serde(deny_unknown_fields)]` does not cover a unit variant of an internally tagged enum**: `{"view":"fullscreen","page":"x"}` parsed as `Fulls…` | S1 |
| 44 | **Cancel on drop with `CancellationToken::drop_guard()`**, not a hand-written `impl Drop`: the guard also cancels a turn left behind by a panic. Di… | S12 |
| 45 | **Declare no feature on a `[workspace.dependencies]` entry that crates narrow**: a member's `features` add to the workspace's (Cargo reference, « I… | F3 |
| 46 | **Run blocking I/O off the async threads and outside any lock**: `ProfileStore` and `PermissionStore` write files, and resolving a path reads the f… | S5 |
| 47 | **Plain data shared between tasks goes behind `parking_lot::Mutex` or `RwLock`**, never `std::sync`'s: the standard ones poison on panic, and the c… | S17 |
| 48 | **Stop the work when nobody reads its result**: a turn whose stream was dropped went on asking the model and running tools, its events thrown away… | S12 |
| 49 | **A failure the caller is owed is returned, never only logged**: `kill` logged a process it could not kill, and `stop` published `Stopped` and retu… | S13 |
| 50 | **Read every field of a value when one of them changes what the user is told**: the agent loop never read `ChatFinish::reason`, so a reply cut by t… | S14 |
| 51 | **A CI cache key that changes leaves its old entry behind**: `Swatinem/rust-cache` keys on the manifests, lockfile and toolchain, and nothing delet… | V5 |
| 52 | **A YAML parser drops comments**: compare the raw lines when a check depends on an inline comment such as the action version (`uses: owner/action@s…` | C9 |
| 53 | **Dry-run a dependency bot's configuration on this repository before relying on it** (`renovate --platform=local --dry-run=lookup`, with Node 24.22… | V6 |
| 54 | **Test a file rotation with a rotated file held open on Windows**: an antivirus or the indexer can keep a fresh file open for a moment, and Windows… | T15 |
| 55 | **Kill a Unix process group yourself on drop**: `process-wrap`'s `KillOnDrop` only sets tokio's `kill_on_drop`, which kills the leader, and its `Pr…` | O9 |
| 56 | **Read a child's output as bytes, until the pipe closes, with a bound on what is kept of a line**: `BufReader::lines` returns an error at the first… | S29 |
| 57 | **Point an FTS5 index at a key `VACUUM` keeps, or copy the content, and delete from it by a key it indexes**: an external-content FTS5 table follow… | S30 |
| 58 | **Declare a workspace dependency only when a crate inherits it**: `cargo::unused_workspace_dependencies` only warns and `-D warnings` does not appl… | F2 |
| 59 | **A task spawned during a turn stays in the turn's span** (`.in_current_span()`, or `.instrument(span)`): `tokio::spawn` starts a task with no span… | S9 |
| 60 | **Tauri's `run` never returns**: `App::run` (and `Builder::run`) end the process with `std::process::exit`, so nothing is dropped after it and the… | H12 |
| 61 | **A command from the HUD or the CLI carries only what the user can say themselves**: `turn.submit` took any `UserInput`, so a webview could send a… | H2 |
| 62 | **Kill a Unix process group once more right after its leader is reaped**, and still wait when `killpg` fails with `ESRCH` or `EPERM`: once `wait` r… | O9 |
| 63 | **A span whose fields every line needs must survive the log filter**: the `turn` span was an `info_span!`, so `RUST_LOG=warn` dropped it, and `jarv…` | S3 |
| 64 | **Page with a cursor on a unique key, in the listing order**: `history.list` paged by `before_ms` alone, so a session sharing the last listed one's… | S31 |
| 65 | **Fold both sides of a SQLite text search in Rust**: `LIKE` folds A-Z alone, so « MÉTÉO » did not find « météo à Lyon » in the product's main langu… | S30 |
| 66 | **Keep untrusted output in its own field, never folded into a message that gets logged**: llama-server's last error line was appended to its exit r… | S3 |
| 67 | **A test that captures logs with `set_default` keeps a second subscriber alive** (`crates/jarvis-model/tests/support/logs.rs`): with a single subsc… | T7 |
| 68 | **A test value must differ from the machine running the test**: the prompt's system name was tested with `windows`, so on Windows the test passed e… | T6 |
| 69 | **Prove a test fix on the test itself**: run the fixed test by its name, on the system where it failed (WSL for Linux), with a mutation that breaks… | T5 |
| 70 | **Give each git worktree its own `target` folder**: a second worktree built with `CARGO_TARGET_DIR` pointing at the first one's left a `jarvis-benc…` | C10 |
| 71 | **Start the model health relay before a command can arrive**: the orchestrator accepts a turn while it knows no model health (`None` is not `Stoppe…` | S7 |
| 72 | **Say a part is ready only once it does its job**: `voice.health ready` went out and the microphone opened while the listening thread still loaded… | S20 |
| 73 | **Judge « stop » by the sound it cuts, never by `turn.ended`, when the model answers at once**: a fake model sends its whole answer before the firs… | N3 |
| 74 | **Check the license of what a crate's features pull in, not only the crate's**: `bzip2` 0.6 defaults to the pure Rust `libbz2-rs-sys` (license `bzi…` | F5 |
| 75 | **Check a crate's `license` field is a valid SPDX expression, not only an allowed license**: `pdf-extract` 0.12 would have been the PDF text crate… | F5 |
| 76 | **Check a crate's sources and its build needs, not only its name**: `xcap` 0.9.11, the obvious cross-platform screen-capture choice, pulls `libways…` | L2 |
| 77 | **Ship a third-party binary with the license and notices of the archive it comes from**: the Windows installer carried Microsoft's `onnxruntime.dll…` | V3 |
| 78 | **Build rubato's FFT resampler with `FixedSync::Both`**: with `FixedSync::Input`, a block that is not a multiple of `rate / gcd(rate, 16 kHz)` (441… | L5 |
| 79 | **Compare a path with a protected folder by the Unicode canonical caseless match, and a deny rule case-insensitively in NFC** (`caseless`; globset'… | S2 |
| 80 | **Read a Windows system folder from the Known Folders API** (`known-folders`), never from an environment variable: `SystemRoot` or `ProgramFiles` a… | O3 |
| 81 | **A security check fails closed on what it did not see, and checks a rule where it applies**: a path argument the call left out was skipped (`conti…` | S2 |
| 82 | **Keep a state a client re-reads where it is published, never in a task that follows the bus**: the first `status` kept the model's health and the… | S7 |
| 83 | **A setting or state a client reads at start comes in the first snapshot, never from a HUD default**: `CoreStatus` carried neither the settings nor… | H8 |
| 84 | **Bound every queue a client fills by not reading**: the event bus gave each subscriber an unbounded channel, so a frozen HUD or an idle CLI would… | S8 |
| 85 | **Bound every request sent to the model by the profile's context size**: each turn replayed every past turn and a tool result had no cap, so a long… | S21 |
| 86 | **Never make the model judge whether a step is safe, as a defense**: the text that steers it toward an action steers the judgment too (indirect pro… | S18 |
| 87 | **Make a start failure visible without a console, and refuse a `RUST_LOG` word that is not a level**: a release build on Windows (`windows_subsyste…` | S32 |
| 88 | **Give a native library to its build script yourself in CI, checked by SHA-256** (`.github/actions/sherpa-onnx`, ADR-0025): `sherpa-onnx-sys` downl… | F7 |
| 89 | **Read a library's release notes before porting code written for an older major**: Kobi's Piper voice ran on sherpa-onnx 1.13, which phonemized wit… | L3 |
| 90 | **Check a signal processor's own delay before switching it in and out of a stream**: `sonora`'s AEC3 gives each block back 128 samples late, so an… | L5 |
| 91 | **Read sherpa-onnx's speech detector frame by frame, and drop its segments**: its `VoiceActivityDetector` queues each finished segment with its aud… | L5 |
| 92 | **Link native libraries built with Rust's C runtime**: the Windows sherpa-onnx libraries of the build script's download use the static one (`MT`) a… | F8 |
| 93 | **An instruction in the system prompt agrees with what the core does with the answer**: asking the model to answer in a typed request's language wo… | S33 |
| 94 | **Count the words a lexicon voice skips before trusting its speed**: sherpa-onnx 2.0.3 has no phonemizer, so a Kokoro, Kitten, Matcha or Piper voic… | M2 |
| 95 | **Read the model's implementation in sherpa-onnx before measuring a voice through it**: its Pocket TTS (2.0.3) reads the reference voice's prompt a… | M3 |
| 96 | **Measure a voice's intelligibility before trusting its speed**: Supertonic 3 at 2 denoising steps had the first sound of Piper, and Parakeet lost… | M1 |
| 97 | **A test that needs a child process alive until it says so waits on a marker file, never on a sleep**: `a_load_that_ends_during_the_measure_fails_t…` | T8 |
| 98 | **A test on real threads checks a cost with a lower bound, and a difference of two sleeps only by its order of size**: a sleep never ends early but… | T8 |
| 99 | **Measure a speed-up at rest, under the bench lock, before keeping it**: Nemotron's warm-up (3 s of silence decoded after loading) looked like a 1… | M8 |
| 100 | **Check a library's limits on the values you give it**: `num2words` 1.2 holds about 40 significant digits and spells a longer number rounded, with… | L5 |
| 101 | **Check a global shortcut library's Linux backend before trusting its `Ok`**: `global-hotkey` 0.8, under `tauri-plugin-global-shortcut` 2.4.1, spea… | O6 |
| 102 | **Call `tauri-plugin-global-shortcut` off the async threads, and read its errors as text only**: 2.4.1 runs each `register` and `unregister` on the… | S5 |
| 103 | **On tokio's paused clock, never act at the very instant of a deadline under test**: two timers due at the same virtual instant wake in no set orde… | T4 |
| 104 | **Fold a sum of `f64` that may be empty from `0.0`**: `Iterator::sum` of no `f64` gives -0.0 (Rust 1.100, tested), and the speech detection bench's… | R5 |
| 105 | **llama-server sends a speed of 0 for the first token** (`n_gen_tps` of `server-common.h`: the first token comes with the prompt, so no step is tim… | M13 |
| 106 | **A bench measure is an emission's time after the engine's call returns**, on an injected clock: `kobi-bench` stamped it before the call, so the en… | M8 |
| 107 | **Pad a scene's end before a streaming recognizer finishes it**: `StreamingTransducer::finish` feeds no padding after the audio, so Nemotron never… | M5 |
| 108 | **Count the audio a recognizer decodes, not only the audio it is given**: the streaming adapter gave the last 1 to 2.5 s again after each end of ut… | M4 |
| 109 | **Run a bench from a copy of its binary outside the shared `target/`**: another worktree's build overwrote `target/release/jarvis-bench` with `main…` | C10 |
| 110 | **A test of a privilege reads the capability, never the user id**: root in a container has no `CAP_SYS_NICE` (Docker's default set, `CapEff` in `/p…` | T14 |
| 111 | **Choose a threshold from a corpus that includes the hard cases, not from a value that worked elsewhere**: Kobi's echo share of 0.6 took « et demai… | L6 |
| 112 | **Read a voice from `models.lock`, never name one in code**: a language with no `[models.voice]` entry gets `TtsError::NoVoice`, not another langua… | M10 |
| 113 | **Check a synthetic clip with a recognizer before generating thousands**: written « Jarvis », the French voices (Coqui CSS10, Supertonic in French)… | M6 |
| 114 | **Scale a user's setting where its values matter**: the wake word's sensitivity counted in hundredths (`1 - s/100`), so 0.995, essai2's threshold w… | M9 |
| 115 | **Judge a lone wake word by where and how long it is, never by a transcript**: the human's « Jarvis » said alone on a cue was heard « Ciao », « Cha… | M6 |
| 116 | **Install torch on Linux from the CPU index only, and dry-run first** (the human's NVIDIA tower excepted: `requirements-tower-torch.txt`, JAR-124):… | M7 |
| 117 | **Prove a GPU run is on the GPU, in every process**: sherpa-onnx never fails when CUDA does not start; it logs « Fallback to cpu » and runs on the… | M7 |
| 118 | **A crate the application links brings its CI setup to the Tauri jobs**: wiring `jarvis-voice` into the shell made the three Tauri builds compile i… | F7 |
| 119 | **Zip the shorter side first when it decides how many items are used**: `Iterator::zip` pulls its left side before its right, so `frames.zip(sample…` | R5 |
| 120 | **Load ONNX Runtime yourself before any `ort` call**: with `load-dynamic`, `ort` 2.0.0-rc.15 loads the library on its first API call when nobody di… | O7 |
| 121 | **Keep a margin around a word cut out by its loudness before a recognizer hears it**: cut where the amplitude passes -34 dBFS (Kobi's `mot_court`),… | M5 |
| 122 | **Measure a second model session's memory and cores before choosing it**: a second Nemotron recognizer to recover short words off the listening thr… | M11 |
| 123 | **Free a large resource away from the thread that must keep time**: a voice swapped out by `VoiceSwitch` was dropped by the synthesis thread when i… | M12 |
| 124 | **Hand a snapshot to a queue under the lock that changes the value**: the turn's end and a first word heard right after both record the turn; taken… | S7 |
| 125 | **A background write that fails is kept for a retry, and a reader waits for the writes asked before it**: the session writer logged a failed turn a… | S28 |
| 126 | **Check a ticket's wording against the spec's text before building it**: JAR-9 asked for a « résumé à la clôture »; the spec's `SessionManager` sum… | C4 |
| 127 | **Speak what is not a turn's answer under an id of its own, and never cut a running turn to serve a direct command that does not ask for it**: « ré… | S22 |
| 128 | **Never wait for an end the voice may not report**: an utterance that yields no text ends with no event (`SpeechEvent::End` reaches the core only a… | S23 |
| 129 | **Hold a listening timer only by what addresses Jarvis** (an accepted request, a running turn, his own voice), never by speech detected: any voice… | S23 |
| 130 | **Read a word rule on a transcript in the sentence of each occurrence it judges**: the call rule (`Addressing`, JAR-95) first read only the first «… | S23 |
| 131 | **A barge-in comes from words that are not Jarvis's echo, never from speech detected alone**: what AEC3 leaves of his voice reaches the speech dete… | S24 |
| 132 | **A stop cuts every turn still sounding, ended ones included**: `Speaker::end_turn` dropped the turn's token, so `stop()` after the core's last sen… | S24 |
| 133 | **What a protocol command's doc promises, the core does, with a test through the command**: `turn.submit` said since JAR-2 that a typed « oui » or… | T9 |
| 134 | **A filter of one requirement covers only what it names**: EF-25 drops other voices' *requests* out of a conversation, and the first `ListenControl…` | S25 |
| 135 | **A privacy claim names every right that goes online, never `network` alone**: spec §5 principle 5 counts `mail` and `agenda` as passing by interne… | H7 |
| 136 | **An exception list fails on an entry that no longer applies**: two accepted cycles (`stt`↔`transducer`, `database`↔`history`) stayed in `check-mod…` | C2 |
| 137 | **A check that reads `git diff` never sees a new file**: the local CI's generated-bindings step compared tracked files only, so a new untracked `.t…` | C9 |
| 138 | **A graph check fails on a graph it could not read**: `check-module-cycles.mjs` printed « no module cycle » for a target whose DOT yielded no edge,… | C9 |
| 139 | **CI runs only on pull requests to `main`**: a stacked PR (based on another PR's branch) gets no check; start it with `gh workflow run ci.yml --ref…` | C11 |
| 140 | **Read a check's whole output before concluding**: a `tail -8` cut the cycle script's « allowed » lines, and the `orchestrator`↔`direct` cycle, rea… | C9 |
| 141 | **Check a dev tool's Node `engines` against the project's before adding it, and keep test settings out of `vite.config.ts`**: Vitest 5 needs Node 2… | H13 |
| 142 | **Capture a HUD state by its demo instant, never in real time, and name the files `node --test` runs**: a GIF recorded from a running page differs… | H9 |
| 143 | **Add an npm dependency to the HUD with npm 11 when npm 10 fails**: npm 10.9's `npm install <pkg>` in this workspace stopped on « Cannot read prope… | H13 |
| 144 | **Test a native `<dialog>` by the opening it asked for, not by `:modal`**: happy-dom 21 opens it with `showModal()` but never matches `:modal`, so… | T13 |
| 145 | **Wait for a command's outcome, not its sending, before asserting what the HUD does after it**: the approval card's test checked the card was still… | T13 |
| 146 | **Never name a Svelte prop or local `state`** in a component that uses the `$state` rune: Svelte 5 then reads `$state` as the auto-subscription of… | H10 |
| 147 | **Never act on a radio group's `change` when an arrow key caused it**: the arrows move the focus and check each radio on the way, so the model card… | H10 |
| 148 | **A screen that changes the settings reads them again after each change it made, until the HUD gets the core's events**: the listening section kept… | H8 |
| 149 | **Read a `<select>`'s value from its own `change` event when a handler acts on it**: with `bind:value` and an `onchange` on the same element, the h… | H10 |
| 150 | **Dispatch a `change` a Svelte handler must see with `{ bubbles: true }`**: Svelte 5 listens for `change` at the root, so `select.dispatchEvent(new…` | H10 |
| 151 | **A screen another ticket reuses becomes a component, never a copy**: the journey's « Le téléchargement » step had to show the first launch's progr… | H10 |
| 152 | **Draw a control that follows the core from a writable `$derived` of the core's value, never from a `$bindable` prop passed one way**: `Switch` bin… | H8 |
| 153 | **Write a run of inline parts on one template line in Svelte**: a newline between `{#if}` blocks inside a `<p>` renders as a space, so the web sear… | H10 |
| 154 | **A bar glows only while the thing it measures moves, and a button promises only what its command does**: the download bar kept its sweeping glow w… | H7 |
| 155 | **Mark a pending action with `aria-disabled` and its label, never `aria-busy` on a button**: `aria-busy` is for a region whose content is loading,… | H7 |
| 156 | **A setting the core publishes only for the HUD is read by the HUD**: `reducedMotion` reached every snapshot and `settings.changed` while no screen… | H16 |
| 157 | **Bound a popup's content by the screen, never by `height: 100%` inside the frame**: a `<dialog>` sized by `max-height` has no definite height, so… | H11 |
| 158 | **Pin a visually hidden element to a corner, and keep the windows from scrolling as a document**: `.visually-hidden` was `position: absolute` with… | H11 |
| 159 | **Give each block of text a box of its own with a height of whole lines, and follow a growing text on a scroll up only**: the full screen's request… | H11 |
| 160 | **Style scroll bars with `::-webkit-scrollbar*` alone where WebView2 and WebKit run, and keep `scrollbar-width`/`scrollbar-color` behind `@supports…` | H11 |
| 161 | **Never clip a focusable control with `clip-path`**: it cuts the focus outline too (WCAG 2.4.7); the chamfered buttons and chips draw their shape o… | H7 |
| 162 | **A call that tells another service across an `.await` stays right when it is dropped there**: `Telemetry::set_visible` took its feed out, then awa… | S27 |
| 163 | **Keep a state that each window reports per window**: the main window and the orb each send `hud.visibility`, and « Réduire » shows the orb (true)… | H12 |
| 164 | **Mount a HUD part in the window the app opens, and test it on the app's store**: the animated orb of JAR-146 was only ever mounted in demo pages,… | H9 |
| 165 | **Measure an animation's CPU in Chromium without a GPU before keeping its technique**: the central core as five SVG layers turned by CSS transforms… | H16 |
| 166 | **Derive a HUD state from the order the core really sends, not from each event alone**: the core turns the voice off a few milliseconds before `tur…` | H8 |
| 167 | **Read the core's event order in its code before deriving a HUD state, never from a fixture**: the orb first took `speech.state` off for the end of… | H8 |
| 168 | **Give a demo's dates a time zone, and show a date as the language writes it**: the history's demo conversations are Paris times, so « Aujourd'hui… | H9 |
| 169 | **When the HUD cannot tell what an event did, the field goes to the core, not a copy of its rule to the HUD**: the Activity panel first marked as r… | H8 |
| 170 | **Keep a refused call in the turn, not only its result**: the history and a snapshot walk `toolCalls`, and only `tool_use` recorded one, so a call… | H2 |
| 171 | **Check a HUD change in the real window, not only under `?demo=`**: the central core was built and captured in the demo while `App.svelte` still sh… | H9 |
| 172 | **Never trust a Tauri window getter for a state the system may change**: tao 0.38's Linux `fullscreen()` returns the last value the app asked, neve… | H12 |
| 173 | **Publish every input the user must see acknowledged, not only the state it changes**: the wake word in a conversation already listening changed no… | H8 |
| 174 | **Ask the system, not the page, whether a window is seen, and unminimize before showing it**: WebView2 is not told its window was minimized (Micros… | H12 |
| 175 | **Tell a page its window is gone, and let one Jarvis find another**: WebView2 gets no window messages for a hidden or minimized top window, so on W… | H12 |
| 176 | **Build a tray icon so that a missing AppIndicator never stops Jarvis**: on Linux, `libappindicator-sys` 0.10 (under Tauri 2.13's `tray-icon`) load… | H12 |
| 177 | **End Jarvis from a page through Tauri's core `app.exit`, and draw the page's own context menu in HTML**: `@tauri-apps/api/app`'s `exit` calls `App…` | H12 |
| 178 | **Read a wrapper plugin's source for the defaults it does not expose**: `tauri-plugin-autostart` 2.7.0 leaves `auto-launch`'s Windows mode at `Dyna…` | L5 |
| 179 | **`#[expect]` on a test function is unfulfilled when `clippy.toml` already allows the lint in tests** (`allow-unwrap-in-tests`, `allow-expect-in-te…` | C2 |
| 180 | **Check what « always » adds for a new tool that has no reason to confirm**: `always_allow` keeps a rule for the whole tool then, whatever `alwaysA…` | S2 |
| 181 | **A tool that writes several files takes one path argument and derives the others**: `study.write_exercises` writes the exercises and their correct… | S2 |
| 182 | **Validate a hand-written file where it is read, not only where the program writes it**: `PermissionRule::check` ran on `permission.update` alone,… | S2 |
| 183 | **A check written twice disagrees**: the store's glob check read a `deny` pattern as typed while the gate reads it in NFC, so a save could be refus… | S2 |
| 184 | **An argument the gate must check is a path and nothing else**: `docx.read` took « a window name or a full path » in one `document` argument, so no… | S2 |
| 185 | **Release a lock before waiting for what it only had to start**: a rewrite of the wait after `profiles.select` moved it inside the loop that held `…` | S6 |
| 186 | **Refuse a declaration nothing acts on**: the manifest accepted `turn.before` and `turn.after`, which nothing called, so such a plugin loaded and w… | C12 |
| 187 | **Never make up a permissive default for something a security check knows nothing about**: a tool left out of its manifest got a policy with no rea… | S2 |
| 188 | **A compile-time feature is not the machine's**: ADR-0042 chose Pocket TTS's int8 weights from `cfg!(target_feature = "avx2")`, so every default `x…` | O8 |
| 189 | **Protect a shortcut by the keys it is set to, not only those the system gave it**: the stop shortcut's keys, refused at start and freed later, wer… | S2 |
| 190 | **A setting that keeps the microphone open or takes away a way to stop is asked on a card, and bounded, when the model changes it** (ADR-0055): the… | S2 |
| 191 | **Fill a `tokio::sync::OnceCell` holding an `Option` with `new_with(Some(None))`**: `new_with` takes the cell's value as an `Option`, so `new_with(…` | R11 |
| 192 | **Test an escaping function on what it must not match, with random values**: `globset::escape` leaves `\` alone, and outside Windows the glob reads… | T3 |
| 193 | **A sentence Jarvis wrote himself never shares the Markdown state of the answer**: the plan's « Je vais … » shared the answer's `SpeechFilter`, so… | S22 |
| 194 | **Two green pull requests can break `main` once both are merged**: #185 added tests reading `ToolResult.is_error`, which #190 removed, and each pas… | C11 |
| 195 | **Decide from the events of the block, never from a state read after the whole block was consumed**: the listening thread pushed a block into the s… | S26 |
| 196 | **Apply what a settings change implies under the settings' lock**: `update_settings` installed the listening delays of its own change after releasi… | S7 |
| 197 | **Serialize a timer's expiry with every rearm that can replace it, from the check to the effect**: the automatic pause checked its token under `tim…` | S7 |
| 198 | **Record a state only once the call that makes it true succeeded, or ask again**: the shell recorded a window as hidden when `SetIsVisible` had bee… | S7 |
| 199 | **Check each update channel with its own updater, not one list of endpoints**: `tauri-plugin-updater` 2.14.1 stops at the first endpoint whose mani… | V7 |
| 200 | **A file another machine downloads must sit on a published Release**: `releases/download/beta/latest-beta.json` is not served from a draft, so a be… | V7 |
| 201 | **Give every event its plugin scope in the same change**: `onboarding.state` reached `EVENT_TYPES` without `event_scope` (JAR-261), so no plugin co… | H15 |
| 202 | **Never give two files of one folder names that differ only by case**: Windows and macOS keep one of them, and svelte-check refused the project on… | A11 |
| 203 | **A check for the crate a module uses reads its imports, not the paths in a body**: cargo-modules 0.28.0 builds a module's `uses` edges from its sc… | F1, C9 |
| 204 | **Give every integration test that needs a feature its `required-features`, and check the tests too**: `jarvis-models`' `tests/archive.rs` and `tes… | F3, T12 |
| 205 | **A crate named only through a re-export escapes the responsibility map**: `jarvis-model`'s `launch.rs` wrote `reqwest::Url`, which cargo-modules… | F1, C9 |
| 206 | **A voice command that speaks under an id of its own still ends that speech**: `end_turn` is what makes the voice send `tts.ended`, clear `speech.state` and let the automatic pause count again; « répète » queued its sentences under its own id and never ended it, so the orb stayed « speaking » and the conversation never paused until another answer was spoken (JAR-276). | S22 |
| 207 | **Give each doc comment to the item it describes, and read it again after a split**: the speech synthesis bench's `report.rs` kept `write_new`'s promise above `date_stem`, and `missing_docs` stayed green because both items had a doc… | G5 |
| 208 | **Prove a move by its normalised lines, then look for what depended on the old place**: a split's removed and added lines must match once whitespace is ignored, except `use`, `mod`, visibility and a rustfmt re-wrap… | A5, C1 |
| 209 | **Add a dependency between workspace crates only with its entry**: `.github/scripts/check-crate-graph/graph.mjs` lists each allowed edge and its reason; the base is as found, to be confirmed by the human… | P1, P6, Q10 |


### A.5 Code rules

| Rule | Point |
|---|---|
| **Vendored code stays as upstream wrote it** (`vendor/`, ADR-0042): it is not a workspace member, the workspace's lints and the file-length check d… | V1, L4 |
| **Clippy enforces some rules of this file** (`Cargo.toml`'s `[workspace.lints.clippy]`, `clippy.toml`): `mod_module_files` (no `mod.rs`), `disallow…` | C2, S8, S17, A6 |
| Shared types, events, commands and traits live in `crates/jarvis-protocol`. They derive `serde` and `ts-rs`; `cargo test` regenerates `crates/jarvi…` | H1 |
| IDs are strings. No integer above 2^53 in anything serialized. | H2 |
| Every serialized field of `jarvis-protocol` is `camelCase`: `#[serde(rename_all = "camelCase")]` on structs, `rename_all_fields = "camelCase"` on e… | H2 |
| Input from the model and from the webview is untrusted: parse it into typed structs with `#[serde(deny_unknown_fields)]`, canonicalize paths before… | S1, S2 |
| Never render model or tool data with Svelte's `{@html}`. | H5 |
| OS-specific code sits behind a trait, in a `#[cfg(windows)]` / `#[cfg(target_os = "linux")]` / `#[cfg(target_os = "macos")]` submodule per system;… | O2 |
| No `unwrap()` / `expect()` outside tests; every `#[allow]` has a `reason = "..."` (clippy `allow_attributes_without_reason`), never a comment; ever… | S4 |
| Errors: `thiserror` in libraries, `anyhow` in binaries; logging with `tracing`. | R2 |
| Dependencies: stable releases only (ADR-0008). Tauri: the `tauri` crate, `@tauri-apps/api` and `@tauri-apps/cli` share the same major.minor; an `@t…` | F6 |
| All repository content (code, comments, docs, commit messages) is in English. | G6 |
| Logs and events of a turn carry its `turn_id` (ENF-10); never log secrets, tokens, or file and mail contents. | S3 |
| Every new behaviour and every bug fix gets a test that fails without the change. | T1 |
| Storage goes through `crates/jarvis-storage`: no SQL elsewhere, secrets only in the system credential store (`Secrets::system()`), and a released d… | S30, S2, S35 |

### A.6 Module layout

| Rule | Point |
|---|---|
| One module per domain, named after what it holds: a type goes where someone would look for it (a notice is not a setting). | D2 |
| Split a file when it mixes domains, or when it passes about 500 lines: move the logic (validation, parsing) into a child module, for example `plugi…` | A5, A7 |
| File style `foo.rs` + `foo/bar.rs`, never `mod.rs`. Test helpers shared by several test files: `tests/support/<name>.rs`, included with `#[path]` (… | A6, A9 |
| A child module never imports its parent's items: state or settings shared by several children go in a sibling module (`manager/state.rs`, `manager/…` | A3 |
| **Split by dependency too, not only by domain**, as the course project `squares` does (its client: `direction` imports nothing, `interpolation` onl… | A1, A2, A4, Q2, Q3, Q9 |
| A use case never depends on an adapter crate: `jarvis-core` defines a port, the adapter crate implements it, the application wires them (`ChatModel…` | P1, P6 |
| Re-export the public types at the crate root with `pub use` in `lib.rs`, so moving a type between modules changes no caller and no generated binding. | A8 |
| Split by domain or role, never by type: a file holds what belongs together, not one struct or function each. A small module is right when it names… | D2, A5 |

### A.7 Tauri and HUD rules

| Rule | Point |
|---|---|
| Declare every app command in the app manifest of `src-tauri/build.rs` (`AppManifest::commands`) and grant it by name in `capabilities/` (`allow-com…` | H3 |
| Keep an explicit CSP in `tauri.conf.json`; never set `"csp": null` to silence an error. Keep `"capabilities"` listed, and give a new Tauri plugin o… | H4, V4 |
| The HUD only displays: state comes from core events, actions go back as commands. No business logic in Svelte (ADR-0005). | H5 |
| Svelte 5 runes (`$state`, `$derived`, `$effect`); TypeScript strict; import protocol types from `src/lib/protocol/`, never redeclare them. | H6 |
| Accessibility (ENF-07): real `<button>` / `<a href>` / labelled `<input>`, everything reachable with the keyboard, text contrast ≥ 4.5:1, `prefers-…` | H7 |

### A.8 Git workflow

| Rule | Point |
|---|---|
| Branch from up-to-date `main`: `feat/jar-N`, `fix/jar-N`, `docs/…`, `chore/…`. Never a username or Linear's generated branch name. | G1 |
| Pull request to `main`, squash merge. | G1 |
| One ticket, one pull request: follow-up work goes to the open PR's branch, never to a second PR. | G1 |
| Commit and push only when the human asks for it. | G3 |
| Commits: short Conventional Commits, footer `Refs: JAR-N` or `Fixes: JAR-N`. No AI co-author or "generated with" lines. | G2 |
| In the PR, update the status of what you built in `docs/architecture.md` ("planned" → "built"). | G4 |
| Never commit secrets (`.env`, keys, tokens). | G7 |
