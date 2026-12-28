# AGENTS.md: docs/

Rules for the ADRs, the documentation and the numbers of the specification. The root [AGENTS.md](../AGENTS.md) and the theme files of [docs/rules/](rules/) apply as well.

## Decisions and facts

- **Never edit an accepted ADR.** A changed decision gets a new ADR that supersedes the old one, and the old one's status says what is superseded.
- **Take an ADR's number from `main` as it is when the pull request merges, not when it opens**: two branches open at the same time take the same next number. Before merging, list `docs/decisions/` on `origin/main` and renumber if the number is taken.
- **No fake data or invented API behaviour.** Verify crate features and versions on docs.rs or the crate's README before using them. Check a crate's defaults in its source before adding a setting or reporting one as missing. Before stating how the repository is configured, check every source: `main` is protected by a ruleset **and** by branch protection.
- **Search the ADRs for a value before changing it**: a value in the composition root may be an ADR's decision, and changing it changes behaviour the ADR settled; a new value needs a new ADR.
- **Check a ticket's wording against the spec's text before building it**: a ticket's summary of a requirement can name the wrong part or lot. The spec is in Linear (« Jarvis — Cahier des charges technique et DCD », « Cahier des charges v2 »): read it and cite the passage.
- **A fact that changes is updated everywhere.** A new crate goes in the workspace `members` (and in `[workspace.dependencies]` when another crate inherits it), the README layout and the crate table of `docs/architecture.md`; a bumped `PROTOCOL_VERSION` or a renamed field is searched with `grep` across `docs/`, `README.md` and `AGENTS.md`. A dependency whose last use moved out is removed (check with `cargo tree -p <crate>`).

## Files and docs

- **Write in English everything GitHub publishes**: the code, its comments, the docs, the CI's messages, the pull requests, the commits and the release notes (`RELEASE_NOTES.md`, which the updater also shows in the app), so anyone can read the project. French stays in what Jarvis says and shows (`texts/`, the prompts, the notices) and in test data that speaks it.
- **Prove a move by its normalised lines, then look for what depended on the old place**: removed and added lines match ignoring whitespace, except `use`, `mod`, visibility and rustfmt wraps (`git diff --color-moved`). The compiler misses an assertion reading a file name (panic location against `file!()`) and a rustdoc link to a parent item (`Child::take_stdin` in `program.rs` needs `crate::Child::take_stdin`; CI denies doc warnings).
- **Doc links survive a move**: link with a full path (`[`Turn`](jarvis_protocol::Turn)`, `crate::StorageError::Io`), and never to a private item; `cargo doc` with `-D warnings` fails otherwise.
- **Give each doc comment to the item it describes, and read it again after a split**: `missing_docs` stays green when two items each have a doc, even when one's promise sits above the other.

## Numbers

- **Jarvis must run on the i5-3470, and is judged on larger machines**: a latency of the spec (ENF-01, §6.1, §6.2) measured on the i5 is reported as an estimate, never as a pass or a failure; what the i5 must show is that the voice stays usable under load. The recognizer's own delay there is in [stt-bench.md](research/stt-bench.md).
- **Use the spec's numbers, never your own.** If you write a timeout, a budget or a latency in code or docs, it must match the table of [numbers.md](rules/numbers.md). If a value is missing there, ask, with a published default as the proposal and its source.
