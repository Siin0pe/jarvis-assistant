# ADR-0116: A tool's access is one value, and the gate judges the tool parsed

- Status: Accepted
- Date: 2026-12-20
- Ticket: JAR-454 (point 2), from JAR-315 (point 4)

## Context

A tool of `jarvis-plugin.toml` said what it does to the data with three flags: `readOnly`, `shallow` and `changesNothing` ([ADR-0054](ADR-0054-parents-of-guarded-folders.md), [ADR-0063](ADR-0063-files-plugin.md), [ADR-0107](ADR-0107-tool-that-changes-nothing.md)). Their eight combinations held four meanings: `shallow` without `readOnly` was ignored, and `readOnly` with `changesNothing` was refused by `validate`. Three more rules tied other fields to them: a `confirm` only for a tool that changes something, a `confirmWhen` only beside a `confirm`, a `slow` sentence only for a read ([ADR-0108](ADR-0108-slow-tool-says-its-wait.md)). `validate` checked all of them, and the permission gate then read the same fields again at each decision, trusting that check. The Rust Book asks for the other way round: a type that cannot hold an invalid state (ch. 18, « Encoding States and Behavior as Types »).

## Decision

1. **The manifest says one `access`**: `"reads"`, `"readsShallow"`, `"changesNothing"` or `"changes"`, the default (`ToolAccess`). The old keys are refused (`deny_unknown_fields`): the plugins are the build's own (spec §6.4), all converted in the same change, so no manifest outside the repository reads them.
2. **The gate keeps the tool parsed, never the manifest's text** (« parse, don't validate »). `ToolPolicy` stays the flat text a plugin writes and the HUD reads, unchanged on the wire. `ToolRules` is the tool parsed: its `ToolEffect` holds what only one kind of tool has, `Reads { slow }`, `ReadsShallow { slow }`, `ChangesNothing`, `Changes { confirm: Option<ToolConfirmation { reason, when }> }`. A confirmation on a read, a wait sentence on a change or an argument to confirm by without a reason cannot be written in it.
3. **One parser, two uses.** `ToolRules::check(&ToolPolicy)` tells whether a tool parses, borrowed and with no allocation but its error; `validate` calls it, so a manifest still fails with the same typed error (`ReadOnlyConfirm`, `ChangesNothingBeside`, `SlowAnnounced`, `BadPointer`). `TryFrom<ToolPolicy>` builds `ToolRules`, moving the fields. The gate's `register` converts each tool once, from its own copy (the plugin host keeps its manifest for `plugin.list`), and leaves out a tool that does not parse, so it never runs ([ADR-0053](ADR-0053-undescribed-tools-refused.md)). The core's own tools are written as `ToolRules` directly.
4. **The TOML stays flat.** Putting the confirmation inside `access` in the file (`access = { changes = { confirm = … } }`) was refused: it is harder to write, and parsing it in serde would turn the typed errors into a text message.

## Consequences

- No decision of the gate can meet a combination the manifest's check refuses: the compiler holds it, not a convention.
- A manifest reads shorter: `access = "readsShallow"` for `readOnly = true, shallow = true`.
- Two types describe a tool, the text and the parsed one, with one conversion between them; a field added to a tool goes in both.

## Sources

- The Rust Book, ch. 18 (« Encoding States and Behavior as Types ») and ch. 4 (ownership: the conversion moves, the check borrows).
- Alexis King, « Parse, don't validate » (2019).
