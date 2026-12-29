# ADR-0084: Each tool has a permission the user sets: always, ask or never

- Status: Proposed; the « Autorisations » page of its consequences superseded by [ADR-0109](ADR-0109-permissions-shown-where-they-act.md); point 5 amended by [ADR-0161](ADR-0161-permissions-on-whole-tools-only.md); « Toujours » on a mail sent withdrawn by [ADR-0162](ADR-0162-mail-plugin-for-other-providers.md); a removed connection's rules forgotten by [ADR-0177](ADR-0177-forget-rules-of-a-removed-connection.md); spoken procedures always asked on a card by [ADR-0183](ADR-0183-spoken-procedures-in-memory.md); changes on replayed plugin ids always asked on a card by [ADR-0184](ADR-0184-earlier-plugin-ids-confirmed-on-card.md)
- Date: 2026-12-13
- Tickets: JAR-351, JAR-373
- Supersedes: ADR-0056; the validation levels of [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md) (points 3 and 4); in [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), « "Always allow" applies to one precise command, never to a whole category of actions »; in [ADR-0028](ADR-0028-protected-folders-asked.md), point 6 (« always allow » keeps one value, a system command never allowed for good); in [ADR-0085](ADR-0085-mail-plugin.md), a mail asked whatever a rule allows, with no « always » (point 8)

## Context

The settings' plugin page, « Fonctions », shows each tool of a plugin with its permission:
« Toujours », « Demander » or « Jamais ». Beside it, one validation mode for every tool (`off`,
`sensitive`, `actions`, `all`) decided which tools asked when the user had set nothing, and some
choices were locked: « Toujours » on a tool with a reason to confirm, and any « always » on a mail
sent or a system command. The user then had two places that decide the same thing, and could not
choose « Toujours » where they wanted it. The user decided: one place, the tool, and every choice
open on every tool.

## Decision

1. **A tool's permission is a rule with no argument** on that tool: `allow` (« Toujours »), `ask`
   (« Demander »), `deny` (« Jamais »). No new store and no new command: the page sends the whole
   settings with `permission.update`, on the core's revision, as « Autorisations » does.
2. **Every tool takes the three**, sending a mail (`send_mail`), inviting people (`invite`), a
   deletion and a system command included. `PermissionRule::check` refuses no whole-tool rule.
3. **A tool without such a rule keeps its default**, given by its manifest, or by the core for its
   own tools: « Demander » when it has a reason to confirm (`ToolPolicy::confirm`, and
   `confirmWhen` when it names one), « Toujours » otherwise, a read among them. The page shows the
   default, and choosing it removes the rule rather than writing one.
4. **No validation mode.** `PermissionSettings` holds the rules and the folder lists only. A
   `validation` key in `permissions.toml` is read without error and ignored, and the next save
   removes it.
5. **A `deny` rule wins over an `ask` rule, which wins over an `allow` one**, a narrower one
   included, so « Demander » asks every time. An `ask` rule covers a whole tool only: one on an
   argument is refused at start, on `permission.update`, and a save does not write over a file that
   holds one.
6. **« Toujours » on a card sets the tool to « Toujours »**: it adds the rule with no argument, as
   the page would. Not offered on the card of a tool the user set to « Demander » (they change it in
   « Fonctions »), after text from outside (ADR-0030), for `memory.remember` and `plugins.enable`.
7. **What stays asked every time is not a tool's permission**: a path in a protected folder, or a
   change to a folder that holds one (ADR-0028, ADR-0054), and a sensitive setting (ADR-0055). Their
   card offers no « always », and Jarvis's data and installation folders and the folders the user
   forbids stay refused.
8. **Only the user changes a permission**, from the settings (JAR-192): no tool of the model writes a
   rule, `settings.set` refuses every permission key, and a card's « always » adds only what it
   offered.

## Consequences

- A mail sent, an invitation or a command set to « Toujours » runs without a card, even when the
  model was steered by a text it read: the user chose it, tool by tool. The card after text from
  outside still names its sources and offers no « always ».
- The settings screen « Autorisations » lists the rules and the folders; the permissions are set in
  « Fonctions ».
- `PROTOCOL_VERSION` is 44: `PermissionSettings` loses `validation`, `AlwaysOffer` loses `value`.

## Considered and rejected

- **A permission per tool in its own list of `PermissionSettings`.** It would say again, in a second
  place, what a whole-tool rule says, and the two could disagree.
- **An `ask` rule on an argument value.** Nothing asks for it, and it would make the order between
  narrow and wide rules matter.
- **Keeping a floor that always asks** (a mail sent, a command). The user decided otherwise: the
  choice is theirs, tool by tool.
