# ADR-0084: Each tool has a permission the user sets: always, ask or never

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-351
- Supersedes: ADR-0056

## Context

The settings' plugin page shows each tool of a plugin with its permission: « Toujours », « Demander »
or « Jamais ». The rules of `permissions.toml` already cover a whole tool with `allow` and `deny`.
« Demander » had nothing to write: ADR-0056 refused an `ask` rule because it changed nothing, the
validation mode alone deciding whether a card was shown, and left « make `ask` force a card in every
mode » for when something asked for it. The page asks for it.

## Decision

1. **A tool's permission is a rule with no argument** on that tool: `allow` (« Toujours »), `ask`
   (« Demander »), `deny` (« Jamais »). No new store and no new command: the page sends the whole
   settings with `permission.update`, on the core's revision, as « Autorisations » does.
2. **An `ask` rule shows a card in every validation mode**, `off` included. A `deny` rule wins over
   it; it wins over an `allow` rule, a narrower one included, so « Demander » asks every time.
3. **An `ask` rule covers a whole tool only.** One on an argument is refused at start, on
   `permission.update`, and a save does not write over a file that holds one, as ADR-0056 did for any
   `ask` rule.
4. **No « always » on the card of a tool the user asked for**: the rule it would add counts for
   nothing beside the `ask` rule.
5. **« Toujours » stays refused on a tool that asks for confirmation** (ADR-0007): the page does not
   offer it.
6. **A tool without such a rule follows the validation mode.** The page shows what the mode does for
   it. Choosing what the mode already does removes the rule rather than writing one.
7. **Only the user changes a permission**, from the settings (JAR-192): no tool of the model writes a
   rule, and a card's « always » adds only what it offered.

## Considered and rejected

- **A permission per tool in its own list of `PermissionSettings`.** It would say again, in a second
  place, what a whole-tool rule says, and the two could disagree.
- **An `ask` rule on an argument value.** Nothing asks for it, and it would make the order between
  narrow and wide rules matter.
