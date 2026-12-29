# ADR-0019: Automatic dependency updates with Renovate

- Status: Accepted; its configuration extended by [ADR-0021](ADR-0021-quieter-renovate.md) (weekly schedule, grouping, release age, MSRV holds); the MSRV check in CI superseded by [ADR-0152](ADR-0152-three-ci-checks-removed.md)
- Date: 2026-12-04
- Tickets: JAR-53

## Context

No dependency is updated automatically: the GitHub Actions pinned by commit SHA never move, and a fixed vulnerability in a crate is picked up only by hand. The tool must cover Cargo (workspace, `Cargo.lock`), npm (workspaces, root `package-lock.json`) and GitHub Actions, and:

- move `tauri`, `@tauri-apps/api` and `@tauri-apps/cli` in one pull request: CI rejects them on different minor versions ([ADR-0011](ADR-0011-tauri-version-alignment.md)), so a Cargo pull request and an npm pull request opened apart could each never pass;
- propose stable releases only ([ADR-0008](ADR-0008-dependency-version-policy.md));
- keep the version comment after a pinned SHA (`uses: owner/action@sha # v7`).

Dependabot needs only a configuration file, and it keeps and updates the version comment (`VersionCommenter` in dependabot-core). But its groups (`groups`) stay within one ecosystem; grouping Cargo and npm needs `multi-ecosystem-groups`, whose ecosystem entries require `patterns`, and the documentation does not say what happens to the dependencies of that ecosystem outside the patterns. An open report (dependabot-core#17013) shows that updates filtered out of a multi-ecosystem group (majors excluded by `update-types`) get no pull request at all. Grouping Tauri this way would leave the other Cargo and npm dependencies to second entries for the same ecosystems and directories, which the documentation does not describe and which could only be tested after merge.

Renovate groups any updates that share a `groupName` into one branch and pull request, whatever their package manager. It updates the SHA of a pinned action from its version comment, skips unstable versions by default (`ignoreUnstable`), and updates `Cargo.lock` and the npm lockfile. One limit, read in its source (`locked-versions.ts`, Renovate 45.15) and seen in a local dry run: for a package of an npm workspace (`crates/jarvis-shell`), it looks for the locked version under `crates/jarvis-shell/node_modules/`, not at the root where npm hoists it, so it never proposes an update within the declared range (`^2`).

## Decision

- Renovate, through the hosted Mend Renovate GitHub App, configured by `.github/renovate.json`.
- `config:recommended`, plus:
  - one `tauri` group for `tauri`, `tauri-build`, `tauri-plugin-*` and `@tauri-apps/**` (Cargo and npm managers);
  - `helpers:pinGitHubActionDigests`: an action added without a SHA gets one;
  - `rangeStrategy: "bump"` for npm: the range itself is raised (`^2` to `^2.13.0`), which works around the workspace limit above and moves `@tauri-apps/api` and `@tauri-apps/cli` in the same pull request as the `tauri` crate;
  - TypeScript held below 7 (`allowedVersions`), as ADR-0008 asks until `svelte-check` supports a stable TypeScript 7;
  - `:maintainLockFilesWeekly`: a weekly pull request refreshes the indirect dependencies of both lockfiles, so a fixed advisory reaches `Cargo.lock` without waiting for a direct update.
- No automerge: an update is merged by a person once the required checks pass, as ADR-0008 asks for deliberate upgrades.
- The change detector requests no CI job for `.github/renovate.json` alone; Renovate's pull requests change manifests, lockfiles or workflows, which request their own jobs.

## Consequences

- The app must be installed on the repository by an owner (GitHub, `https://github.com/apps/renovate`, "Only select repositories"). With the configuration already on `main`, Renovate skips its onboarding pull request.
- Renovate opens a "Dependency Dashboard" issue listing pending and rate-limited updates.
- A grouped Tauri pull request stays red while the crate and the npm packages of a new minor are not all published; Renovate updates its branch when they are.
- An update that needs a newer Rust than the MSRV fails the MSRV check; raising the MSRV stays a deliberate change (ADR-0008).
- The npm ranges of the HUD become precise (`^2.13.0`, not `^2`); the first run raises the ranges that lag behind the lockfile.
- Lifting the TypeScript rule is a change to `.github/renovate.json`, with the ADR that allows TypeScript 7.
- Renovate's configuration errors are reported by Renovate (dashboard issue or a pull request), not by CI.

## Sources

- [Renovate `groupName`](https://docs.renovatebot.com/configuration-options/#groupname): "All updates sharing the same `groupName` will be placed into the same branch/PR."
- [Renovate `ignoreUnstable`](https://docs.renovatebot.com/configuration-options/#ignoreunstable): no update to unstable versions by default.
- [Renovate GitHub Actions manager](https://docs.renovatebot.com/modules/manager/github-actions/): digest pinning and updating from the version comment.
- [Renovate `rangeStrategy`](https://docs.renovatebot.com/configuration-options/#rangestrategy): `bump` raises the range even when the new version satisfies it.
- [Renovate `locked-versions.ts`](https://github.com/renovatebot/renovate/blob/main/lib/modules/manager/npm/extract/post/locked-versions.ts): the locked version of a workspace package is read under its own `node_modules/`.
- [Renovate Cargo manager](https://docs.renovatebot.com/modules/manager/cargo/): `rangeStrategy=update-lockfile` by default.
- [Renovate installing and onboarding](https://docs.renovatebot.com/getting-started/installing-onboarding/): the GitHub App, and onboarding by committing a configuration file.
- [Dependabot options reference](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference) and [multi-ecosystem updates](https://docs.github.com/en/code-security/concepts/supply-chain-security/multi-ecosystem-updates): `patterns` required with `multi-ecosystem-group`.
- [dependabot-core#17013](https://github.com/dependabot/dependabot-core/issues/17013): updates filtered out of a multi-ecosystem group get no pull request.
- [dependabot-core `VersionCommenter`](https://github.com/dependabot/dependabot-core/blob/main/github_actions/lib/dependabot/github_actions/file_updater/workflow_updater/version_commenter.rb): the version comment of a pinned action is updated.
