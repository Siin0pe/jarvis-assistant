# ADR-0176: Agent rules are short, bounded and their cited paths exist

- Status: Accepted
- Date: 2026-12-28
- Tickets: JAR-720
- Supersedes [ADR-0170](ADR-0170-agent-file-byte-budgets.md), which superseded [ADR-0075](ADR-0075-agent-files-by-zone.md)

## Context

ADR-0170 cleaned the rule files and split them by folder. Its migration left the last step open: the root `AGENTS.md` was still 10,169 bytes, 66 bullets ran past 500 characters (up to 1,564), `docs/rules/numbers.md` held a 39 KiB table, and each `MAX_BYTES` entry sat at the size of the day. The check bounded files and their 32 KiB chains but not the root at 6 KiB, the length of a bullet or a code path named between backticks; some cited paths pointed at nothing.

## Decision

1. **Final size limits are enforced.** The root `AGENTS.md` stays at or below 6 KiB (`ROOT_MAX_BYTES`), a bullet or numbered item of a rule file stays at or below 500 characters (`MAX_BULLET_CHARS`), and every rule file's byte ceiling in `MAX_BYTES` drops to its shortened size. Every `AGENTS.md` chain stays within 32 KiB.
2. **`check-agent-docs.mjs` verifies cited repository paths.** A backticked token that ends with a code or document extension, starts with a repository folder (`.github/`, `.claude/`, `crates/`, `docs/`, `plugins/`, `tests/`, `vendor/`) or is a directory path exists from the repository root, from the rule file's folder or as the end of a tracked path. An example path starts with `foo` or `x` (`foo.rs`, `x/windows.rs`); a file written at run time is not put between backticks.
3. **Rules are rewritten shorter without losing their titles or their point.** Long bullets are split by rule and condensed around what to do, why and which code, test or check holds it. `docs/rules/numbers.md` keeps its values, sources and statuses in a shorter table.
4. **The check has no exception list.** A duplicate or broken rule, an over-long bullet, a missing path or an exceeded budget is fixed in the text, never listed.

## Consequences

- A session loads a root under 6 KiB and reads shorter zone and theme files; a rule file stops growing past its last shortened size.
- A rule that names a removed file, or a comment that names a removed rule, fails `check-agent-docs.mjs` in the local CI and in `Supply chain`.
- Shortening can drop a nuance; review reads the rewritten rules one by one.
- Editing an `AGENTS.md` under `crates/` remains a Rust change for the CI and runs the Rust jobs.

## Sources

- Claude Code documentation, « How Claude remembers your project » (`CLAUDE.md` files, size and loading of nested files).
- Codex documentation, `AGENTS.md` and `project_doc_max_bytes`.
- ADR-0170 and the audit it cites (Lulla et al., arXiv:2601.20404; Gloaguen et al., arXiv:2602.11988v3).
