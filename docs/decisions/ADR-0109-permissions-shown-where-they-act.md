# ADR-0109: The permission rules shown under their tool, the folders in « Confidentialité », no « Autorisations » page

- Status: Proposed; point 2 superseded by [ADR-0161](ADR-0161-permissions-on-whole-tools-only.md)
- Date: 2026-12-14
- Ticket: JAR-442
- Supersedes: in [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), the consequence that a settings page « Autorisations » lists the rules and the folders

## Context

The rules of `permission.settings` are of two kinds. A rule with no argument is a tool's permission, set in « Fonctions » (ADR-0084). A rule on one value (`PermissionRule::argument` and `pattern`: a mail's recipient, a file) is written in `permissions.toml`; the gate applies it with the others, `deny` first (ADR-0084, point 5). The folder lists sit beside them: the folders the user forbids, the protected ones asked every time, and Jarvis's data folder, always refused (ADR-0028).

A page of their own showed the value rules and the folders apart from the tools they act on, and sent the user to « Fonctions » for the rest; with no value rule saved, it showed an empty list under its title.

## Decision

1. **No settings page « Autorisations ».** The settings sections are `functions`, `general`, `model`, `listening`, `updates` and `privacy` ([ADR-0136](ADR-0136-display-settings.md) adds `display`), in the HUD's `SETTINGS_SECTIONS` and the core's `ui.show` pages alike.
2. **A rule on one value shows under its tool in « Fonctions »**, in the tool's row: its effect and its value (« Toujours autorisé pour D:\Projets »), the value as the user wrote or said it (`globset`'s escaping undone), and « Retirer ». A tool without such a rule shows nothing more. The tool's permission stays its rule with no argument (ADR-0084).
3. **The folders show in « Confidentialité »**, after Jarvis's own folders: the forbidden ones, added from a field and each taken off with « Retirer », Jarvis's data folder, and the protected ones, each list with one sentence saying what Jarvis does there.
4. **The commands do not change.** Both pages read `permission.settings` and send the whole settings with `permission.update` on the core's revision; a `conflict` reads them again and says so, any other refusal says why and leaves the page as the core has it.

## Consequences

- A rule on one value of a tool no installed plugin or connection declares is not shown; it stays in `permissions.toml` and still applies.
- `ui.show` offers six settings pages to the model; the descriptions of `functions` and `privacy` name the rules and the folders.
- No protocol change.
