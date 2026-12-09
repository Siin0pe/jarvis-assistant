# Plugins

Built-in Jarvis plugins (`jarvis.files`, `jarvis.websearch`, `jarvis.office`, `jarvis.mail`, `jarvis.screen`…).
They are loaded by the core's `PluginHost` (JAR-7). Each plugin lives in its own folder.

- `echo/`: the test plugin, never shipped (JAR-7, JAR-173).
- `screen/`: `jarvis.screen` looks at a zone of the screen and gives the image
  to the model's vision projector (JAR-25). Windows Graphics Capture on
  Windows; Linux and macOS capture are follow-ups.
- `files/`: `jarvis.files` lists, searches, reads, writes, renames, moves and
  deletes files (JAR-23, [ADR-0063](../docs/decisions/ADR-0063-files-plugin.md)).
- `websearch/`: `jarvis.websearch`, the Web search and page reader (JAR-24).
