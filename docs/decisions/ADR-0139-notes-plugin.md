# ADR-0139: Notes are a plugin of their own, apart from reminders and memory

- Status: Proposed, the search of point 3 superseded by [0201](ADR-0201-note-searched-by-its-text.md)
- Date: 2026-12-24
- Ticket: JAR-576 (part of JAR-547)

## Context

The user wants to say « note que le code du local a changé » and find it again later. Jarvis keeps preferences (the memory, which changes how it answers), reminders (something to do at a time) and the history, but no notes. A note must not change the way Jarvis answers.

## Decision

1. **`jarvis.notes` keeps the notes, and nothing else.** A plugin built as the mail templates' ([ADR-0098](ADR-0098-mail-templates-plugin.md)), off by default, with no right: its record is `notes.json` in its data folder.
2. **A note is a text, the day it was noted and an id** (`n1`, `n2`…). A dictated note has no name. The file keeps the number of the next note, so the id of a removed note is never given again.
3. **Five tools**: `notes.add`, `notes.list { query? }`, `notes.read`, `notes.update` and `notes.remove`. A search keeps the notes holding every word, whatever the case and the accents, elided words (« l’ », « d’ ») aside. `read`, `update` and `remove` take an id a tool gave, and a removal asks first ([ADR-0112](ADR-0112-ids-come-from-a-tool.md)).
4. **A listing is one line per note**, `- n1: « … » (date)`, the newest first: the core reads the name on a removal's card there (`agent/tool_ids.rs`), so `notes.add` and `notes.update` answer with the note's line too. `notes.read` shifts each line of the text, so a note's own text cannot pass for such a line.
5. **Note, reminder or memory is said in the tools' descriptions**, not in the core's prompt or in `memory.remember`: the model reads them only when the plugin is on.

## Consequences

- With the plugin off, Jarvis offers to turn it on as for any other ([ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md)).
- A note is the user's own words: the readers are not marked as outside text, as for reminders and mail templates, so text the model noted from a page or a mail comes back with no warning.
- A change replaces the whole text with no card by default: `notes.update` tells the model to read the note first.
- The crash-safe save is one more copy of the other plugins'.
- Whether the model picks the right tool is measured by the tools bench, not run yet.

## Sources

- [Model Context Protocol, Tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools): a tool's description is what the model reads to choose it.
