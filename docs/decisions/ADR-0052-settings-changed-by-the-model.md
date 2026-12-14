# ADR-0052: The model changes Jarvis's settings, never the permissions

- Status: Proposed; « the user's validation mode still holds » (point 5) superseded by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): `settings.set` follows its permission, « Toujours » by default
- Date: 2026-12-08
- Ticket: JAR-192

## Context

JAR-192 asks that « grosso modo chaque paramètre doit pouvoir être modifié par l'IA ». The model
also reads text from outside (web pages, mails, files), which may ask it to widen its own rights
(indirect prompt injection). ADR-0030 already rules out asking the model whether a step is safe.

## Decision

1. **Two core tools**, `settings.get` and `settings.set { key, value }`. Not a plugin: the settings
   are the core's.
2. **An allow list**, `settings_tool/table.rs`: what is not in it cannot be changed. The change the
   core carries out is a type that cannot hold a permission, a protected folder, a rule, a
   validation level or a plugin. A test fails when `CoreSettings` gets a field that is in no
   category, so a new setting is closed to the model until someone decides.
3. **Three categories**:
   - direct, with a notice: language, spoken answers, voices, theme, model profile, thinking mode,
     microphone, echo cancellation, wake word, listening delays, quiet hours,
     reduced motion, telemetry shown, shortcuts;
   - a card each time, in every validation mode, whatever a rule allows, never « always »
     (`PermissionReason::SensitiveSetting`): memory (privacy), update checks (goes online);
   - never: permissions, rules, protected and forbidden folders, validation level, plugins. The
     gate refuses them with no card, so no « oui » can be obtained for them.
4. **One path per setting**, the HUD's own, with its checks and its record.
5. **The user's validation mode still holds**: `settings.set` is a step that changes something, so
   `actions` and `all` ask for the direct settings too (ADR-0010). « Always » then covers one key,
   never the whole tool.
6. **The profile switches after the answer**: a switch restarts the model that is answering. It
   does not stop what is being said, waits for a request made meanwhile, and is announced once
   the new model runs.
7. **A change runs in a task of its own**: a turn cancelled meanwhile stops waiting for it and
   never leaves it half done.

## Consequences

- A text from outside can still lead the model to change a direct setting (theme, wake word,
  listening delays) when the validation mode asks nothing: the notice says so and how to undo it.
  Asking a card for every change that follows untrusted text is possible and not done (the ticket
  says « direct »); it stays an option.
- The shortcuts are direct, as the ticket says: the model can give one a combination other
  applications use (`Control+KeyC`), which the shell accepts since it types no text. A card for
  the shortcuts stays an option.
- Plugins can be enabled or disabled by the model, behind a card, once the application runs a
  plugin host (JAR-7): until then they are in the « never » category.
