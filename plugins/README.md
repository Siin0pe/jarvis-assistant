# Plugins

Built-in Jarvis plugins: `jarvis.files`, `jarvis.mail`, `jarvis.websearch`, `jarvis.reminders`, `jarvis.office`, `jarvis.study`, `jarvis.writing`, `jarvis.screen`, `jarvis.agenda`, and `echo`, the test plugin.
They are loaded by the core's `PluginHost`. Each plugin lives in its own folder.

- `echo/`: the test plugin, never shipped.
- `screen/`: `jarvis.screen` looks at a zone of the screen and gives the image
  to the model's vision projector, through Windows Graphics Capture. Windows
  only.
- `files/`: `jarvis.files` lists, searches, reads, writes, renames, moves and
  deletes files ([ADR-0063](../docs/decisions/ADR-0063-files-plugin.md)).
- `websearch/`: `jarvis.websearch` searches the web with `DuckDuckGo`'s HTML
  page, with no API key, and reads one public page as its article text and a
  source link; on by default, read-only, its output untrusted
  ([its README](websearch/README.md)).
- `mail/`: `jarvis.mail` reads an IMAP mailbox over implicit TLS, gathers a
  mail's conversation for its summary, keeps the user's sorting rules written
  as sentences, moves mails into folders by those rules with IMAP `MOVE`, and
  moves a sort's mails back. It keeps writing templates with fields to fill,
  writes drafts and sends a mail over SMTP, each mail asked on a card in
  every validation mode, never « always ». It sends no command that deletes
  or flags a mail and never moves one into a trash or spam folder; a sort
  and its undo ask on a card. The account is its settings, the password in the system
  credential store; its rules and latest sorts are its own file
  ([ADR-0085](../docs/decisions/ADR-0085-mail-plugin.md)).
- `reminders/`: `jarvis.reminders` creates, lists, changes and answers
  reminders in the user's local time zone, rings them as spoken notices with
  « C'est fait » and « Plus tard », and rings the missed ones at start. Its
  data is its own folder.
- `office/`: `jarvis.office` reads and edits open Word documents (with Track
  Changes forced on for every edit), reads and edits PowerPoint slides, and
  reads and writes Excel cells, through COM: Windows only, Linux and macOS
  answer « unavailable on this system ». A `.docx` that is not
  open is read and edited as OOXML on every system, as tracked changes, by
  `docx.read_file` and `docx.edit_file`
  ([ADR-0065](../docs/decisions/ADR-0065-office-files-by-path.md)).
- `study/`: `jarvis.study` reads a course PDF, Word or PowerPoint file page by
  page, writes the revision sheet and the exercises with their separate
  correction the model composed as Word `.docx` files, and runs an oral quiz
  whose questions, current one and score it keeps in memory. The documents
  are written through `jarvis-ooxml`, the OOXML code the office plugin uses;
  a write asks on a card, and the quiz has no confirmation reason.
- `writing/`: `jarvis.writing` reads the text selected in the application that
  has the focus and puts a rewritten version in its place. Windows reads the
  selection through UI Automation and falls back on the clipboard, which it
  saves and puts back afterwards; Linux and macOS answer « unavailable on
  this system ».
- `agenda/`: `jarvis.agenda` reads the local agenda (`.ics` files in its own
  folder) and the CalDAV calendar of its settings, creates an event, finds
  free periods, imports a `.ics` file as a copy, and says each event aloud
  before it starts. An event with attendees goes to the CalDAV server, which
  sends the invitations, after a card each time; nothing is deleted
  ([ADR-0086](../docs/decisions/ADR-0086-agenda-plugin.md)).

## How Jarvis finds a plugin

[ADR-0060](../docs/decisions/ADR-0060-where-the-builds-plugins-are-read.md): a release reads `plugins/<folder>/` (the manifest and the skills) from the application's resources, and runs each server's program from the folder of Jarvis's executable. A plugin ships by adding both to the bundle (`bundle.resources`, `bundle.externalBin`); which plugins ship, and how the release adds them, is [ADR-0077](../docs/decisions/ADR-0077-plugins-shipped-and-installation-guarded.md).

In a development build, try the test plugin with:

```sh
cargo build -p jarvis-echo
JARVIS_PLUGINS_DIR="$PWD/plugins" npm run tauri dev
```
