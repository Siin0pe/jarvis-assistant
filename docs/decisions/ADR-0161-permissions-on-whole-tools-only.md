# ADR-0161: A permission is a tool's, never one value's

- Status: Proposed
- Date: 2026-12-26
- Ticket: JAR-619
- Supersedes: [ADR-0058](ADR-0058-deny-rules-and-values-not-strings.md); in [ADR-0109](ADR-0109-permissions-shown-where-they-act.md), the rule on one value shown under its tool (point 2)
- Amends: [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), point 5 (an `ask` rule on an argument); [ADR-0024](ADR-0024-permission-gate.md), point 5 and the glob matching of points 2, 4 and 6

## Context

Since [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md) a permission is the tool's: « Fonctions » and « always » on a card set no other. A rule on one value (`argument`, a JSON pointer, and `pattern`, a glob) could only be typed by hand in `permissions.toml`, and it alone carried the glob matching, the reading of lists and unreadable values, a dependency (`globset`) and a list under each tool in the HUD.

## Decision

1. **`PermissionRule` holds `tool` and `effect` only.** `argument` and `pattern` remain a shape of an older `permissions.toml`, known to `jarvis-storage` alone.
2. **A `deny` on a value reads as « Jamais » on the whole tool**, however it is written (incomplete, a glob or a pointer that never matched, any type), with no second rule when the tool has one. It never gets looser.
3. **An `allow` on a value is ignored**: the tool keeps its own permission. It never gets wider.
4. **An `ask` on a value still stops the start**, naming the tool alone. An unknown key in a rule is still an error, and a tool's name that no call has is still refused by the gate.
5. **A notice at each start**, while the file holds such rules, names the tools blocked and the permissions forgotten, never a value. Ignoring an announced rule departs from « a stored value Jarvis cannot read is an error »: refusing to start would block all of Jarvis for one tool.
6. **Nothing is written at start.** The next record of the settings rewrites the rules, as any record does, keeping the comment of each table it reuses; the comment of an ignored `allow` goes with it.

## Consequences

- « Never to this address » and « always in this folder » are lost. The forbidden and protected folders remain ([ADR-0028](ADR-0028-protected-folders-asked.md)).
- A tool « Fonctions » does not show (a core tool, one of a plugin that is absent) and that a converted `deny` blocks is unblocked in `permissions.toml`, with Jarvis closed; the notice says so.
- `permission.update` refuses a rule with `argument` or `pattern`. `PROTOCOL_VERSION` is 73.
- `globset` leaves the workspace.

## Considered and rejected

- **The core reading the older rules.** The protocol, the matching and the HUD's list would stay, and « Fonctions » would show a permission other than the one applied.
- **Refusing to start on an older rule**: one tool's rule would block all of Jarvis.
- **Ignoring both kinds**: a « Jamais » would disappear in silence.
