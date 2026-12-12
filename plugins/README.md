# Plugins

Built-in Jarvis plugins: `jarvis.files`, `jarvis.websearch`, `jarvis.reminders`, `jarvis.office`, `jarvis.study`, `jarvis.writing`, `jarvis.screen`, and `echo`, the test plugin.
They are loaded by the core's `PluginHost` (JAR-7). Each plugin lives in its own folder.

- `echo/`: the test plugin, never shipped (JAR-7, JAR-173).
- `screen/`: `jarvis.screen` looks at a zone of the screen and gives the image
  to the model's vision projector (JAR-25). Windows Graphics Capture on
  Windows; Linux and macOS capture are follow-ups.
- `files/`: `jarvis.files` lists, searches, reads, writes, renames, moves and
  deletes files (JAR-23, [ADR-0063](../docs/decisions/ADR-0063-files-plugin.md)).
- `websearch/`: `jarvis.websearch`, the Web search and page reader (JAR-24).
- `reminders/`: `jarvis.reminders` creates, lists, changes and answers
  reminders in the user's local time zone, rings them as spoken notices with
  « C'est fait » and « Plus tard », and rings the missed ones at start
  (JAR-38). Its data is its own folder; its HUD list widget is a follow-up.
- `office/`: `jarvis.office` reads and edits open Word documents (with Track
  Changes forced on for every edit), reads and edits PowerPoint slides, and
  reads and writes Excel cells, through COM (JAR-26, JAR-27): Windows only,
  Linux and macOS answer « unavailable on this system ». A `.docx` that is not
  open is read and edited as OOXML on every system, as tracked changes, by
  `docx.read_file` and `docx.edit_file` (JAR-28,
  [ADR-0065](../docs/decisions/ADR-0065-office-files-by-path.md)).
- `study/`: `jarvis.study` reads a course PDF, Word or PowerPoint file page by
  page, writes the revision sheet and the exercises with their separate
  correction the model composed as Word `.docx` files, and runs an oral quiz
  whose questions, current one and score it keeps in memory (JAR-33, JAR-34,
  EF-23, EF-24). The documents are written through `jarvis-ooxml`, the OOXML
  code the office plugin uses; a write asks on a card, and the quiz has no
  confirmation reason.
- `writing/`: `jarvis.writing` reads the text selected in the application that
  has the focus and puts a rewritten version in its place (JAR-32). Windows
  reads the selection through UI Automation and falls back on the clipboard,
  which it saves and puts back afterwards; Linux and macOS answer
  « unavailable on this system ».

## How Jarvis finds a plugin

[ADR-0060](../docs/decisions/ADR-0060-where-the-builds-plugins-are-read.md): a release reads `plugins/<folder>/` (the manifest and the skills) from the application's resources, and runs each server's program from the folder of Jarvis's executable. A plugin ships by adding both to the bundle (`bundle.resources`, `bundle.externalBin`); which plugins ship, and how the release adds them, is [ADR-0077](../docs/decisions/ADR-0077-plugins-shipped-and-installation-guarded.md).

In a development build, try the test plugin with:

```sh
cargo build -p jarvis-echo
JARVIS_PLUGINS_DIR="$PWD/plugins" npm run tauri dev
```
