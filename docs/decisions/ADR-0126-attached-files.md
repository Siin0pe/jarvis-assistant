# ADR-0126: A typed request carries the paths of its files, and the model reads them with its tools

- Status: Proposed
- Date: 2026-12-23
- Tickets: JAR-465, JAR-461

## Context

The user wants to ask about a file without typing its path: a course, a spreadsheet, a photo, a capture just copied. `turn.submit` carried a text and nothing else. A first version (pull request #524) wrote a JSON block of paths and tool names inside the user's text: the history, the memory and the session's title then held words the user never wrote, and the HUD kept its own table of which plugin reads what, with its own size limits.

## Decision

1. **A typed field, paths alone.** `turn.submit { text, attachments }` and `UserInput::Text` hold `AttachedFiles`: at least one path, none empty, each once. The user's text stays as written. A request with no file is written as before, so a stored conversation still opens and no migration is needed.
2. **A path gives no right.** The gate judges each read as any other call: a protected folder is asked, a forbidden one refused.
3. **The core tells the model, the model picks the tool.** The paths follow the request in a part of their own, as JSON, so a file's name cannot leave its string. The part names no tool: each tool's description says what it reads. It comes back with the request in the next turns, since « et la deuxième partie ? » is about the same file. The same words about other files are another request.
4. **A text sent with files is always a request**, never an answer to a card nor a command said without the model: « oui » beside a document answers nothing.
5. **10 files at most in a request** (`FILES_MAX`), refused by the core with its reason. A turn has 12 steps (spec §6.2): one file read per step leaves two to answer.
6. **The HUD holds no limit and no list of types.** A file too large or of an unknown kind is refused by the tool that opens it, in the answer.
7. **`files.read` also shows a PNG or JPEG image**, told by its first bytes (`infer`) and not by its name, up to 8 MiB (`IMAGE_MAX_BYTES`). The model server scales it down (`--image-max-tokens`).
8. **A pasted image becomes a file the user places**, through the system's save dialog, since a request carries paths. The page writes it with `createNew`, never over a file. A copy that holds a text and its picture, as Word's and Excel's, pastes the text.

## Options rejected

- **The content in the command**: megabytes through the webview and the history, and a second way to read a file that the gate would not see.
- **Paths inside the text**: the first version, for the reasons above.
- **A plugin chosen by the HUD from the extension**: a copy of what each manifest says, wrong as soon as a plugin changes.
- **The pasted image in a folder of Jarvis's**: files the user does not see pile up, and the tools cannot read the data folder.

## Consequences

- `PROTOCOL_VERSION` is 55.
- **The page may write a file** the system's dialogs gave it, for as long as Jarvis runs: `fs:allow-write-file` cannot tell a path chosen to be saved from one chosen to be opened ([security rules](../rules/security.md)).
- The plugins that read files are off by default: with « Fichiers » off, the model says so.
- A model the user brought without a vision projector cannot see an image, as with the screen's captures.

## Not decided here

- Dropping files on the window.
- Other image types (HEIC, WebP), and the rotation a phone writes beside a photo, which is not applied.
- Sound and video.

## Sources

- [`tauri-plugin-dialog` 2.9.0](https://docs.rs/crate/tauri-plugin-dialog/2.9.0/source/src/commands.rs): `open` and `save` add the chosen path to the `fs` scope.
- [`tauri-plugin-fs` 2.8.0](https://docs.rs/crate/tauri-plugin-fs/2.8.0/source/src/commands.rs): `write_file` checks that one scope.
- [`infer` 0.22](https://docs.rs/infer/0.22.0/infer/): types told by their signature.
- [PNG signature](https://www.w3.org/TR/png-3/#5PNG-file-signature), 8 bytes.
