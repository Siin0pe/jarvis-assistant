# ADR-0249: Distribution and updates

## Decision

Updates come from GitHub Releases, on two channels, installed at closing or on request, never during a turn. The team's plugins are published in a signed list; installing them from it is planned.

## Why

One public source that every install can check, and an update that never cuts the user off mid-request.

## Safeguards

- A signature is required; a package that does not match it is never installed.
- Never back to an older version.
- No tool of the model installs a package.
- A third-party binary ships with its licence and notices.
- A stable release is published only after a person approved it.
