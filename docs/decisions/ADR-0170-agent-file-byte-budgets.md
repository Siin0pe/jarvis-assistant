# ADR-0170: Agent rule files are cleaned and bounded in bytes, one per folder

- Status: Superseded by [ADR-0173](ADR-0173-agent-rule-budgets-and-paths.md) (JAR-720)
- Date: 2026-12-28
- Tickets: JAR-718
- Supersedes [ADR-0075](ADR-0075-agent-files-by-zone.md)

## Context

The rule files have grown to about 207 KiB of rules in 20 files, about 53,000 tokens, with 373 bullets and 66 of them longer than 600 characters. The root `AGENTS.md` stays under 200 lines, but the limit counts lines and very long lines pass it. `crates/jarvis-shell/AGENTS.md` alone is 27.5 KiB, so root plus shell is 40.6 KiB, past Codex's 32 KiB `project_doc_max_bytes` limit.

The audit behind this change also found:

- duplicates, and a review skill that rewrites the rules a third time;
- contradictions and stale texts: the root's commands list misses steps of `.github/scripts/local-ci.mjs`, and the file-length rule names Rust files only while the check covers `.ts` and `.svelte`;
- many rules already held by a tool (clippy, the protocol's build script, `check-file-length.mjs`, `check-crate-graph.mjs`, `check-crate-responsibilities.mjs`, `check-module-cycles.mjs`, `cargo deny`, `check-unused-dependencies.mjs`, `check-features.mjs`, `texts.test.ts`);
- bullets that tell the story of an incident (versions, measurements, past failures) instead of what to do, why, and which test or check holds it;
- rules of the plugin host under `plugins/AGENTS.md`, which does not load when working in `crates/jarvis-plugins`, and rules misplaced between zones.

Claude Code loads `CLAUDE.md` from the working folder up to the root at start, and a subfolder's file when it reads a file there; Codex loads the files from the root to the working folder once at start, with a cumulative 32 KiB limit; OpenCode loads parents at start and subfolders as it reads them. A rule read late is a rule broken, so the root keeps an index and each folder holds its own file.

## Decision

1. **Budgets are in bytes, not lines.** `check-agent-docs.mjs` holds a byte ceiling per rule file (`MAX_BYTES`) and the root stays under 6 KiB. A ceiling only decreases. The sum of the root, its parent folders' `AGENTS.md` and the folder's own file stays at or below 32 KiB, Codex's limit. Budgets are switched on as the texts satisfy them: first each ceiling at its file's current size, then the 32 KiB sum, then the root at 6 KiB. A rule file has no line-count limit written in its text.
2. **A rule lives in the folder where the mistake is made.** The next pull request creates zone files for `.github/`, `docs/`, `crates/jarvis-protocol/`, `crates/jarvis-plugins/`, `crates/jarvis-shell/src/` and `crates/jarvis-shell/src-tauri/`; it moves `jarvis-shell`'s rules into its common part, the HUD and Tauri, splits `build-and-docs.md` between `.github/AGENTS.md`, `docs/AGENTS.md` and `docs/rules/dependencies.md`, and moves `data-and-config.md` to `crates/jarvis-storage/AGENTS.md`, with atomic writing in `code.md`. `docs/rules/` keeps only rules that concern several folders: `code.md`, `concurrency.md`, `tests.md`, `security.md`, `dependencies.md`, `agent-work.md` and the `numbers.md` table.
3. **One rule is written once.** Duplicates, reformulations, contradictions, incident stories and rules a tool already applies are removed. A rule keeps its title, says what to do, why and which code, type, check or test holds it, and no incident, ticket number or date. `docs/rules/README.md` and `references.md` are removed: the root is the index and holds how to add a rule, and the useful references move into `code.md`.
4. **The root's commands list matches the CI.** It names `npm run ci`, which runs every step of `.github/scripts/local-ci.mjs`, and a few targeted commands; it no longer claims to list every step itself.
5. **`check-agent-docs.mjs` holds these rules**, in addition to the pairs of `CLAUDE.md`, unique titles, links, references by title and existing commands it already checks: byte ceilings; the 32 KiB chain sum; a bullet of 500 characters at most; every code path cited between backticks exists; every `AGENTS.md` is cited in the root index and every entry of the index exists. No exception list is added: a check that a text does not satisfy yet is switched on when it does. This change switches on the byte ceilings and the 32 KiB chain sum.

The migration takes three pull requests: clean and lock the ceilings (this ADR), move the rules without rewriting them (same bullets before and after, title references green), then shorten the long bullets, `numbers.md` and the root, and switch the final budgets on.

## Consequences

- A session reads about 3,500 tokens at start instead of about 13,500, and opens only the files of its zone and themes; Codex in `crates/jarvis-shell/src` stays under its 32 KiB limit.
- Editing an `AGENTS.md` under `crates/` is a Rust change for the CI and runs the Rust jobs.
- The check cannot see two rules with different titles that say the same thing; review still holds that.
- Accepted ADRs keep their text and their references to `docs/rules/README.md` and to rules that moved; a search by a rule's title finds its new file.

## Sources

- Claude Code documentation, « How Claude remembers your project » (`CLAUDE.md` files, imports, size, loading of nested files).
- Codex documentation, `AGENTS.md` and `project_doc_max_bytes`.
- OpenCode documentation, rules (`AGENTS.md` loading).
- agents.md, « How to use AGENTS.md ».
- Lulla et al., arXiv:2601.20404 (124 pull requests: median duration and output tokens lower, comparable success).
- Gloaguen et al., arXiv:2602.11988v3.
