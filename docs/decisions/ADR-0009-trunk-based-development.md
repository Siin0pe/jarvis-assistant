# ADR-0009: Trunk-based development

- Status: Accepted
- Date: 2026-12-03
- Tickets: none

## Context

The repository started with a `main` / `develop` split (Git Flow style). The team is three people working with AI coding agents: changes are small, frequent and land fast. A second long-lived branch only adds a merge step, drift between `main` and `develop`, and conflicts between parallel agent work.

## Decision

- **`main` is the only long-lived branch.** It must always build and pass its checks. `develop` is removed.
- **Short-lived branches**: `feat/jar-N`, `fix/jar-N`, `docs/…`, `chore/…`, branched from `main` and merged back within a day or two. Rebase on `main` rather than merging `main` into the branch.
- **Pull request to `main`, squash merge only.** One ticket = one commit on `main`, titled with a Conventional Commit and a `Refs: JAR-N` / `Fixes: JAR-N` footer. The branch is deleted on merge.
- **Small PRs.** Unfinished work that must land early stays hidden behind a feature flag or is not wired into the app yet, instead of living on a long branch.
- **Releases** are tags on `main` (`vX.Y.Z`). A release branch is cut from a tag only if a hotfix is needed on an old version.

## Consequences

- No more `develop` → `main` merge; `main` is what ships.
- Every merge must keep `main` green, so CI (JAR-3) becomes the gate: once it exists, its checks are required on `main`.
- History on `main` is linear and readable, one commit per ticket.

## Sources

- [trunkbaseddevelopment.com](https://trunkbaseddevelopment.com/): short-lived feature branches, PRs to trunk, release from trunk.
- [GitHub: about merge methods](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/about-merge-methods-on-github): squash merging.
