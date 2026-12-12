# ADR-0075: The rules agents read are split by zone, with a short root

- Status: Accepted (JAR-309, asked by the human)
- Date: 2026-12-11

## Context

`AGENTS.md` had grown to 449 lines and 161 KB, about 39,000 tokens, and `CLAUDE.md` imports it (`@AGENTS.md`), so every session of every agent paid for all of it before reading the task: 228 rules of the form « what to do, then what went wrong », 65 lines of numbers, the code rules and the module layout. Most of them concern one crate. `docs/architecture.md` (about 42,000 tokens, lines of several thousand characters) and the review checklist of the refactor (about 38,000 tokens) are long too.

What the tools do with these files:

- Claude Code loads `CLAUDE.md` files from the working folder up to the root at the start, and a `CLAUDE.md` in a subfolder when it works with files there. It reads `@path` imports at launch, so an import does not make a file shorter for the context. Its documentation asks for fewer than 200 lines per file and sends what concerns one zone to a skill or a path-scoped rule (Claude Code documentation, « How Claude remembers your project »).
- The `AGENTS.md` convention (agents.md) lets a repository hold one in each package, and the closest one to the edited file wins.
- **Tested, 2026-12-11, Claude Code 2.1.345, `claude -p` with Haiku, in this repository:** after a `Read` of `crates/jarvis-voice/src/kernels.rs`, the model could quote a rule that only `crates/jarvis-voice/AGENTS.md` holds (2 runs of 2); without that read it could not (1 of 1), and after the same read it could not quote a rule that only `crates/jarvis-shell/AGENTS.md` holds (1 of 1). So the folder's file loads when a file of that folder is read, through its `CLAUDE.md`. A first test in a scratch folder with a made-up marker did not show it (0 of 9); its cause is unknown (the scratch repository had no commit and a made-up marker), and it is not relied on. The root says which file to open all the same, because other tools load nested files differently, and a rule read late is a rule broken.

## Decision

1. **The root `AGENTS.md` stays under 200 lines** (118 and 12.7 KB, about 3,500 tokens, at this change). It keeps what applies to every change: « Checks are never bypassed » (unchanged), the commands, the checklist, the git workflow, how to add a rule, and an index « Where the rules are » that says which file to open for which work.
2. **The rules go where they apply.** A zone has an `AGENTS.md` in its folder (`crates/jarvis-shell`, `-voice`, `-core`, `-model`, `-models`, `-storage`, `-process`, `-bench`, `plugins/`) with a `CLAUDE.md` of one line (`@AGENTS.md`) beside it, so a tool that loads nested files reads it when it works there. A rule that several zones share, or none, goes in a theme file of `docs/rules/` (concurrency, tests, security, data and config, build and docs, code and layout, numbers, references). `.claude/rules/` is not used: it is read by Claude Code only, and the rules are for every agent and for people.
3. **A rule is written once.** A rule that concerns two zones, or that holds for any crate, lives in a theme file and the zones link to it; a zone file keeps only what someone working elsewhere cannot break. Duplicates were merged only when the merged rule kept every case; this change moved every rule without merging any.
4. **No rule is lost, and a script proves it.** `.github/scripts/check-agent-docs/compare-rules.mjs <ref>` finds every line of the former `AGENTS.md` in the files that hold the rules now, once each; the ten lines edited on purpose are listed in the script with their reason. The map « old rule → new place » is in `docs/rules/README.md`.
5. **A check keeps it so**, in the local CI and the CI (`.github/scripts/check-agent-docs.mjs`, its tests in the scripts' job): the root has fewer than 200 lines, every folder's `AGENTS.md` has a `CLAUDE.md` of one line beside it, no rule title is written twice (a bullet without a bold title is caught only when copied whole), every link and every reference by file and title resolves. It has no list of exceptions.
6. **`docs/architecture.md` is an index** of one file per part in `docs/architecture/` (overview and crates, core, voice, model, storage, shell and HUD, plugins, distribution), with long lines cut at the end of a sentence; no word changed. The review checklist stays a reference for reviews: nothing imports it and no `AGENTS.md` loads it (it has since left the repository, JAR-325).
7. The numbers table is `docs/rules/numbers.md`.

## Consequences

- A session reads about 3,500 tokens of rules at the start instead of 39,000, and opens the zone and theme files its task needs. The risk is a rule read too late: the checklist and the index of the root name each file, and a rule broken for this reason is a new rule in the right file.
- The sections of the former file are cited by name in scripts, workflows and comments; those references now name the file that holds the section, and the check fails on one that points at nothing.
- Nested `AGENTS.md` files under `crates/` are changes to Rust paths for the CI, so editing one runs the Rust jobs.
- The check cannot tell that two rules with different titles say the same thing. That stays a review job, and `docs/rules/README.md` asks to search before adding.
- Accepted ADRs still cite `AGENTS.md` for rules that moved; they are records and are not edited, `docs/rules/README.md` says where each rule went.

## Sources

- Claude Code documentation, « How Claude remembers your project » (`CLAUDE.md` files, imports, size, loading of nested files).
- agents.md, « How to use AGENTS.md » (nested files, the closest wins).
- The test of 2026-12-11 above, in the comment of JAR-309.
