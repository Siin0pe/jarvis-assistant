# Plugins

Built-in Jarvis plugins: `jarvis.files`, `jarvis.mail`, `jarvis.websearch`, `jarvis.reminders`, `jarvis.office`, `jarvis.study`, `jarvis.writing`, `jarvis.screen`, `jarvis.music`, `jarvis.system`, `jarvis.mail_templates`, `jarvis.notes`, `jarvis.weather`, `jarvis.outlook`, `jarvis.google`, and `echo`, the test plugin.
They are loaded by the core's `PluginHost`. Each plugin lives in its own folder.

- `echo/`: the test plugin, never shipped.
- `system/`: `jarvis.system` tells the time, works out calculations, reads the
  disks and the machine, reads and sets the volume, opens applications and
  folders, and lists, minimizes, places and closes windows (the windows are
  Windows only); on by default.
- `screen/`: `jarvis.screen` looks at a zone of the screen and gives the image
  to the model's vision projector, through Windows Graphics Capture. Windows
  only.
- `files/`: `jarvis.files` lists, searches, reads, writes, renames, moves and
  deletes files, and
  shows the model an image
  ([ADR-0240](../docs/decisions/ADR-0240-untrusted-data.md)). A tool that
  reads one file lists in `opens` the kinds it opens: no kind may have two.
  The model picks the tool for an attached file
  ([ADR-0236](../docs/decisions/ADR-0236-the-model-decides.md)); the
  list says that the tool's path names the file a call reads. It gives the
  whole text: the core
  reads a long one in parts
  ([ADR-0236](../docs/decisions/ADR-0236-the-model-decides.md)).
- `websearch/`: `jarvis.websearch` searches the web with `DuckDuckGo`'s HTML
  page, with no API key, and reads one public page as its article text and a
  source link; on by default, read-only, its output untrusted
  ([its README](websearch/README.md)).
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
 , and an Excel
  file by `xlsx.read_file`, `xlsx.write_file` and `xlsx.write_formula_file`
  ([ADR-0240](../docs/decisions/ADR-0240-untrusted-data.md)), and a
  PowerPoint one by `pptx.read_file` and `pptx.edit_file`
  ([ADR-0240](../docs/decisions/ADR-0240-untrusted-data.md)).
- `study/`: `jarvis.study` reads a course PDF, Word or PowerPoint file page by
  page, lays out the revision sheet and the exercises with their separate
  correction from the structure the model fills, as PDF (by default), Word,
  HTML or Markdown, opens the file written, and runs an oral quiz whose
  questions, current one and score it keeps in memory
 .
  A write asks on a card, and the quiz has no confirmation reason.
- `writing/`: `jarvis.writing` reads the text selected in the application that
  has the focus and puts a rewritten version in its place. Windows reads the
  selection through UI Automation and falls back on the clipboard, which it
  saves and puts back afterwards; Linux and macOS answer « unavailable on
  this system ».
- `music/`: `jarvis.music` plays, pauses and skips in the player already open
  (Spotify, a browser…) and says what is playing, through the system's media
  controls, with no account
  ([ADR-0235](../docs/decisions/ADR-0235-core-and-adapters.md)).
- `mail/`: `jarvis.mail` reads an IMAP mailbox over implicit TLS, without
  changing it, gathers a mail's conversation, and sends a mail over SMTP, each
  one asked on a card that shows it whole. The account is its settings, the
  password in the system credential store; it keeps no file
  ([ADR-0237](../docs/decisions/ADR-0237-plugins.md)).
- `mail-templates/`: `jarvis.mail_templates` keeps the user's mail templates,
  with fields written in braces (`{prénom}`), and fills one, naming the fields
  still without a value. It sends nothing: the model sends the filled mail with
  the send tool of the user's mail (`mail.send`, or the Google or
  Outlook plugin's)
 .
- `notes/`: `jarvis.notes` keeps the user's notes on the computer, lists and
  searches them, and reads, changes and removes them; its window does the same
  with the keyboard and the mouse
  ([ADR-0237](../docs/decisions/ADR-0237-plugins.md)).
- `weather/`: `jarvis.weather` shows the weather of the city the user typed
  under the full screen's date, from Open-Meteo; off by default, no tool
  ([ADR-0237](../docs/decisions/ADR-0237-plugins.md)).
- `outlook/`: `jarvis.outlook` reads, writes and sends the user's Outlook
  e-mails and manages their Outlook calendar over Microsoft Graph, with the
  accounts linked in Connexions; off by default
  ([ADR-0238](../docs/decisions/ADR-0238-connections.md)).
- `google/`: `jarvis.google` lists and changes the user's Gmail, Calendar,
  Drive, Docs, Sheets and Slides through Google's MCP servers, with the six
  accounts linked in Connexions; its cards are prepared by the plugin and its
  calendar line is read by `HomeWatch`; off by default (JAR-728).

## How Jarvis finds a plugin

[ADR-0237](../docs/decisions/ADR-0237-plugins.md): a release reads `plugins/<folder>/` (the manifest and the skills) from the application's resources, and runs each server's program from the folder of Jarvis's executable. A plugin ships by adding both to the bundle (`bundle.resources`, `bundle.externalBin`); which plugins ship, and how the release adds them, is [ADR-0240](../docs/decisions/ADR-0240-untrusted-data.md).

A plugin of `SHIPPED` or `OFFERED` is also packaged alone and listed in a signed list, for installation after the fact ([ADR-0249](../docs/decisions/ADR-0249-distribution.md); the installation itself is planned). To publish one, see [docs/setup.md](../docs/setup.md#publishing-the-plugins).

In a development build, try the test plugin with:

```sh
cargo build -p jarvis-echo
JARVIS_PLUGINS_DIR="$PWD/plugins" npm run tauri dev
```
