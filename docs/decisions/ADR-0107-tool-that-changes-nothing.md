# ADR-0107: A tool says it changes nothing, apart from what the gate judges

- Status: Proposed
- Amended by: [ADR-0116](ADR-0116-tool-access-and-parsed-rules.md): the flags are one `access` (`reads`, `readsShallow`, `changesNothing`, `changes`), and the gate judges the tool parsed (`ToolRules`)
- Date: 2026-12-14
- Ticket: JAR-437
- Completes: [ADR-0063](ADR-0063-files-plugin.md), [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)

## Context

« Fonctions » says what each tool does to the data: « Lit seulement » for a `readOnly` tool, « Supprime tes données » for one that confirms `delete_file`, « Modifie tes données » for any other (ADR-0084). `readOnly` is a fact the gate acts on: a step made only of read-only calls that need no validation is not announced (ADR-0010 point 1).

`files.search` only reads names, but it is deliberately not `readOnly`, so that every search is announced before it runs (ADR-0063 point 2). Read from `readOnly` alone, the page would show it as a tool that changes the user's data, which it never does.

## Decision

1. **A manifest tool may say `changesNothing = true`** (`ToolPolicy::changes_nothing`, `false` by default): it changes no data although it is not `readOnly`.
2. **Only the HUD reads it.** « Fonctions » shows such a tool as « Lit seulement » (`risk` in `settings/tools.ts`). The gate does not read the field: it announces, asks and checks paths from `readOnly`, `shallow`, `confirm` and `paths` alone, so the field can neither widen nor narrow what runs without a card.
3. **It is refused beside `readOnly`**, which already says it, **and beside `confirm`**: a tool that asks for confirmation is never shown as a mere read (`ManifestError::ChangesNothingBeside`).
4. **`files.search` says it.** Its permission and its announcement do not change.

## Consequences

- The page says what a tool does to the data; whether it is announced or asked is the gate's business and stays visible where it happens (the plan and the card).
- A plugin can still mislead by declaring `changesNothing` on a tool that writes: the field is shown, never trusted, as are a tool's `label` and `summary`.
- `PROTOCOL_VERSION` goes to 49.

## Sources

- [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md) point 1, [ADR-0054](ADR-0054-parents-of-guarded-folders.md), [ADR-0063](ADR-0063-files-plugin.md) point 2, [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md).
- `crates/jarvis-core/src/permissions/review.rs`: a step is announced when a call is not `read_only` or needs validation.
