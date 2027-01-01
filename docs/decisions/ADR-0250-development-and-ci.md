# ADR-0250: Development and CI

## Decision

One trunk, one pull request per ticket, squash merge. Stable versions only. No check is skipped or weakened without the maintainers' agreement; an exception says why and fails once it is useless. An unused or doubled dependency is refused. Agent rules are short and written once. An ADR is written only under the three conditions of [docs/AGENTS.md](../AGENTS.md).

## Why

The checks are what keeps a repository written largely by agents safe, and long rules are not read.

## Safeguards

- The local CI runs what GitHub runs, before each push.
- Native libraries and archives are checked by SHA-256.
- A new version waits three days; a security fix does not wait.
- A lint suppression gives its reason and fails once unused.
