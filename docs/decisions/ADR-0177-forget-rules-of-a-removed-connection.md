# ADR-0177: A removed connection's permission rules are forgotten

- Status: Proposed
- Date: 2026-12-28
- Ticket: JAR-670
- Amends: [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), point 8; [ADR-0102](ADR-0102-connections.md), `connection.remove`

## Context

A permission rule names a tool and nothing else (`PermissionRule { tool, effect }`, ADR-0084, ADR-0161). A connected server's tools are unique among the plugins and connections while they run (ADR-0102), but removing a connection only stops its server, forgets its tokens and removes its record; its rules stay in `permissions.toml`.

The next server added under the same tool name then inherits them: « Toujours » given to server A's `create_file` lets server B's `create_file` write without a card on its first call.

Disconnecting and connecting again reaches the same server with the same tools; only removing a connection ends its identity.

## Decision

1. **Removing a connection forgets its tools' rules.** `connection.remove` asks the permission gate to remove every rule whose tool is one of the removed connection's tools. The host keeps the tool names each connection has offered in its connected states, through a disconnect or a failure, so a connection disconnected before its removal still knows them.
2. **Other rules stay.** Rules of built-in plugins and of every other tool, removed or remaining connections included, are untouched.
3. **The settings are recorded and their revision rises.** Forgetting writes the remaining settings through `PermissionStore`, as any permission change, and notifies the gate's watchers; a stale HUD copy gets `conflict` on its next `permission.update`. When no rule named one of the connection's tools, nothing is written.
4. **Disconnect and failure keep the rules.** Only removing the connection forgets them: the same server reached again is the same tool, while a removed connection can no longer speak for a tool of that name.

## Consequences

- A rule is no longer shared across two servers that happened to use the same tool name.
- Removing a connection that had a rule for one of its tools rewrites `permissions.toml` and advances the permission revision.
- A connection that has not connected since the start has no known tool names; rules left from an earlier run are not attributed to it.
- No wire change; `PROTOCOL_VERSION` stays the same.

## Considered and rejected

- **Keying a rule by owner and tool.** It would distinguish every connection without removing anything, but changes `PermissionRule`, `permissions.toml`, the HUD's settings page and the protocol, and would leave stale rules for tools no server offers.
