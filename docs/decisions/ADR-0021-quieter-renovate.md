# ADR-0021: A weekly, grouped Renovate

- Status: Accepted; the MSRV check in CI superseded by [ADR-0152](ADR-0152-three-ci-checks-removed.md)
- Date: 2026-12-05
- Tickets: JAR-53
- Extends: [ADR-0019](ADR-0019-renovate-dependency-updates.md) (its configuration of Renovate)

## Context

With the configuration of ADR-0019, Renovate opened a pull request per update as soon as a version was published: 6 in about two hours on 2026-12-04 and 2026-12-05. The ruleset of `main` requires a branch to be up to date before merging (`strict_required_status_checks_policy`), so Renovate's default `rebaseWhen: "auto"` rebased every open pull request of its own after each merge to `main`, and each rebase ran the 10 jobs of the CI again.

One pull request could never pass: `parking_lot` 0.13 declares `rust-version = 1.95`, above the 1.92 MSRV, so its MSRV check failed. `sysinfo` 0.39 and later are in the same case (JAR-74).

## Decision

In `.github/renovate.json`, on top of ADR-0019:

1. **Once a week**: `schedule: ["before 6am on monday"]`, and `updateNotScheduled: false`, so Renovate does not update its branches outside that window either (the default, `true`, updates them at any time).
2. **One pull request for the minor and patch updates**: the `group:allNonMajor` preset. A major update keeps a pull request of its own.
3. **Tauri keeps its own pull request** (ADR-0011): the `tauri` rule, after the preset, sets `groupName` and also `groupSlug: "tauri"`. The preset sets `groupSlug: "all-minor-patch"` for every package, and a later rule overrides only the options it sets: without its own slug, Tauri would share the weekly group's branch.
4. **No rebase on every merge**: `rebaseWhen: "conflicted"`. A pull request behind `main` is updated by hand ("Update branch") before it is merged, as the ruleset requires.
5. **A release waits 3 days**: `minimumReleaseAge: "3 days"`. With the default `internalChecksFilter: "strict"`, no branch is created before. A quick fix release replaces the faulty one in the same pull request, and a compromised release has time to be pulled.
6. **No version above the MSRV**: an `allowedVersions` rule holds a dependency whose new version needs a newer Rust. Raising the MSRV stays a deliberate change (ADR-0008); it lifts these rules. None is left since JAR-570 raised it to 1.101: `parking_lot` was held below 0.13 and `sysinfo` below 0.39.

Security updates are not delayed: Renovate's `vulnerabilityAlerts` default sets `schedule: []`, `minimumReleaseAge: null` and `prCreation: "immediate"` (Renovate 45.15.3 configuration schema).

## Consequences

- At most one grouped pull request a week, plus Tauri and the majors; a security fix any time.
- A pull request stays behind `main` until someone updates it; its CI runs again then, once.
- A new minor waits up to 3 days, and up to the next Monday morning.
- Raising the MSRV removes the rules it makes useless in the same change.
- Checked before merging: Renovate's `renovate-config-validator --strict` accepts the file, and a local dry run (`renovate --platform=local --dry-run=lookup`, Renovate 45.15.3) plans the Tauri updates in `renovate/tauri` and proposes nothing for `parking_lot` and `sysinfo`.

## Sources

- [Renovate configuration schema](https://docs.renovatebot.com/renovate-schema.json) (Renovate 45.15.3): defaults of `schedule`, `updateNotScheduled`, `rebaseWhen`, `minimumReleaseAge`, `internalChecksFilter` and `vulnerabilityAlerts`.
- [Renovate `group:allNonMajor`](https://github.com/renovatebot/renovate/blob/main/lib/config/presets/internal/group.preset.ts): `groupName: 'all non-major dependencies'`, `groupSlug: 'all-minor-patch'`, `matchUpdateTypes: ['minor', 'patch']`.
- [Renovate `packageRules`](https://docs.renovatebot.com/configuration-options/#packagerules): "later rules may override configuration options from earlier ones, if they both specify the same option."
- [Renovate `schedule`](https://docs.renovatebot.com/configuration-options/#schedule), [`rebaseWhen`](https://docs.renovatebot.com/configuration-options/#rebasewhen), [`minimumReleaseAge`](https://docs.renovatebot.com/configuration-options/#minimumreleaseage), [`vulnerabilityAlerts`](https://docs.renovatebot.com/configuration-options/#vulnerabilityalerts).
- crates.io: `parking_lot` 0.13.0 and `sysinfo` 0.39.0 declare `rust-version = 1.95`.
