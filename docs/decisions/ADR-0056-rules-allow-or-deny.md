# ADR-0056: A permission rule allows or denies, it cannot ask

- Status: Superseded by ADR-0084
- Date: 2026-12-08
- Ticket: JAR-197

## Context

`PermissionRule::effect` is a `Decision`: `allow`, `ask` or `deny`. The gate acts on `allow` (no
card) and `deny` (refused). An `ask` rule changed nothing: whether a card is shown then follows the
validation mode alone, so in `off`, and in `sensitive` for a tool with no reason to confirm, a call
the user wrote « ask » for ran with no card. Next to an `allow` rule on the same call, the order of
the file decided. Nothing in Jarvis writes such a rule: only a hand edit of `permissions.toml` or a
`permission.update`.

## Decision

An `ask` rule is refused like a rule that cannot match: at start, on `permission.update`, and a save
does not write over a file that holds one. The same holds for a rule whose `tool` is blank or padded
with spaces.

## Considered and rejected

- **Make `ask` force a card in every mode.** A new behaviour nothing asks for today; it can be added
  later, and the refusal says plainly until then that it is not there.
- **Only document it.** The user would still believe the call is asked.
