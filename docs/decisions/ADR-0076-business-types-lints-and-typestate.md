# ADR-0076: Business types: the lints tried, the typestate candidates judged

- Status: Proposed (JAR-307; nothing here is enabled or adopted until the human agrees)
- Date: 2026-12-11

## Context

The human wants finite business values to be enums and illegal states to be impossible to build (JAR-307, 2026-12-10). The review checklist of the refactor stated the rules (it has since left the repository, JAR-325). This ADR records the two investigations the ticket asks for: which lints can check them, tried on the workspace, and which typestate candidates are worth their cost. A change of approach is for the human to decide.

## Lints tried on 2026-12-11

Run: `cargo clippy --workspace --all-targets --all-features -- -W clippy::wildcard_enum_match_arm -W clippy::fn_params_excessive_bools -W clippy::struct_excessive_bools -W clippy::match_bool -W clippy::match_wildcard_for_single_variants -W clippy::wildcard_in_or_patterns -W clippy::exhaustive_enums`, clippy 0.1.100 (`cargo clippy -- -W help` lists the group of each).

| Lint | Group today | Alerts on the workspace | Proposal |
|---|---|---|---|
| `wildcard_enum_match_arm` | restriction (off) | **18**: 17 in `jarvis-core` and 1 in `jarvis-protocol`'s `mock`, plus `build.rs` (a foreign `#[non_exhaustive]` enum, `syn::Item`) | Worth enabling, **after** the sites are settled: 8 are the `other => return Err(other)` of the `Command` handlers (see below), 3 match a foreign enum (`serde_json::Value`, `pulldown_cmark::Event`: the `_` is required and gets an `#[expect(…, reason)]`), the rest are domain enums (`UserInput`, `DirectCommand`, `ChatMessage`, `Event`) to fix or expect |
| `match_wildcard_for_single_variants` | pedantic (on) | 0 | Nothing to do |
| `fn_params_excessive_bools`, `struct_excessive_bools` | pedantic (on); maximum 3 each (`max-fn-params-bools`, `max-struct-bools`) | 0 new; one `#[expect]` exists (`CoreSettings`, eight independent switches) | Nothing to do; a struct with two or three `bool`s passes unnoticed, read by hand |
| `match_bool` | pedantic (on) | 0 | Nothing to do |
| `wildcard_in_or_patterns` | complexity (on) | 0 | Nothing to do |
| `match_on_vec_items` | deprecated since clippy 1.88 (`indexing_slicing` covers it) | not run | Not retained |
| `exhaustive_enums` | restriction (off) | 80 | **Not retained**: it asks for `#[non_exhaustive]` on every exported enum, which gives the other crates a `_` arm and defeats the goal |
| a string compared with a literal | no clippy lint says « this text should be an enum » (searched in the lint list of this clippy; `cmp_owned`, `str_to_string` and `manual_string_new` are about other things) | not applicable | Read by hand; the survey in JAR-307 lists the sites |

The lints are on the official list (clippy's `lint_configuration` and `clippy_lints/src/matches/mod.rs`, `excessive_bools.rs`, read for this ADR). Not verified: the false-positive rate of `wildcard_enum_match_arm` beyond these 18 alerts.

### The finding behind eight of the alerts

`Command` is routed by trying each handler in turn: `try_handle(command) -> Result<CommandOutcome, Command>` ends in `other => return Err(other)` in `model_install.rs`, `onboarding.rs`, `orchestrator/commands.rs`, `permissions.rs`, `plugins.rs`, `status.rs`, `telemetry.rs` and `update.rs` (all `jarvis-core`). A new `Command` variant compiles without any handler claiming it, and the failure is found at run time. The remedy is one exhaustive `match` that names, for each variant, the handler that owns it (a `Command::handler()` returning an enum), and handlers that match only their own variants. This is a change of approach: **proposal for the human**, not done.

## The HUD

The HUD has no ESLint (`crates/jarvis-shell/package.json`: `svelte-check`, `vitest`; `tsconfig.json` is `strict`, with `noFallthroughCasesInSwitch`). `svelte-check` already refuses a comparison with a literal outside a union. What it does not refuse is a `switch` that has a `default:` over a union: 22 sites (`grep -rn "default:" crates/jarvis-shell/src`). The equivalent rule is typescript-eslint's `switch-exhaustiveness-check` (needs type information: `parserOptions.projectService`), whose option `considerDefaultExhaustiveForUnions` is `false` by default, so a `default:` does not count as exhaustive. Linting `.svelte` files with types is documented by `eslint-plugin-svelte` (`projectService`, `extraFileExtensions`), which calls itself experimental for imported `.svelte` types. Adding ESLint, `typescript-eslint` and `eslint-plugin-svelte` is three new dependencies of the supply chain and a new CI step: **proposal for the human**, not done.

## Typestate candidates

A typestate costs a generic parameter, heavier signatures, and a state that is hard to keep in a collection or to restore from a file. It is kept only where it prevents a real or plausible bug.

| Candidate | Read | Decision |
|---|---|---|
| A tool call runs only once approved (ADR-0007) | `agent/run.rs:285-380`: the gate returns `Reviewed { call, verdict }` and `execute(call: &ToolCall)` takes any call, whose `decision: Option<Decision>` can be `None`. Today the code matches `Verdict::Allow` before calling it. | **Retained, as a sum type and not as a generic typestate**: `enum Reviewed { Allowed(AllowedCall), Refused { call, reason } }` with a private constructor, and `execute(&AllowedCall)`. The bug is plausible (the call that executes is the one the user approved, ADR-0007 § 5) and the cost is one wrapper in `jarvis-core`. Proposal for the human; no wire change |
| The life of a turn | `TurnStatus` is serialized and stored in the history and published by events | **Rejected**: the state crosses the wire and is stored, a type parameter would not survive it; the enum is the right form |
| The health of the model server | `ModelHealth` (`jarvis-model`) is published as events and changes from outside (a crash, a health check), not by a call that consumes `self` | **Rejected**: transitions are not driven by one owner |
| A model installation (downloaded, verified, installed) | `InstallPhase` is shared under a lock, observed by the HUD and resumed after a pause | **Rejected**: shared mutable state in a collection; the enum with exhaustive matches is enough |
| The onboarding journey | The step is stored in `config.toml` and restored at the next start (`OnboardingProgress`) | **Rejected**: a typestate cannot be restored from a file without an enum around it |
| Two update flags: `busy`, `ready`, `installing` (`jarvis-core/src/update.rs:105-109`) | Not a typestate candidate: three `bool`s of one phase | Becomes an enum `Phase { Idle, Busy, Ready, Installing }` internal |

## Consequences

- The review checklist gave the reviewer the questions; this ADR gives the numbers and the decisions that remain with the human.
- Nothing is enabled: the `wildcard_enum_match_arm` lint waits for the `Command` routing decision, and the HUD rule waits for the dependency decision.

## Sources

- Clippy: `clippy_lints/src/matches/mod.rs` and `excessive_bools.rs` (master), the lint list at clippy.rust-lang.org, the lint configuration page, `deprecated_lints.rs`.
- typescript-eslint: `switch-exhaustiveness-check`, typed linting guide; `eslint-plugin-svelte` user guide, « TypeScript project ».
- The Embedded Rust Book, « Typestate Programming »; Cliffle, « The Typestate Pattern in Rust »; Alexis King, « Parse, don't validate »; Rust Book ch. 6, 10, 19; API Guidelines C-CUSTOM-TYPE, C-NEWTYPE, C-NEWTYPE-HIDE.
- ADR-0007, ADR-0041.
