# ADR-0126: A typed request carries the paths of its files, and the model reads them with its tools

- Status: Proposed
- Date: 2026-12-23
- Tickets: JAR-465, JAR-461

## Context

The user wants to ask about a file without typing its path: a course, a spreadsheet, a photo, a capture just copied. `turn.submit` carried a text and nothing else. A first version (pull request #524) wrote a JSON block of paths and tool names inside the user's text: the history, the memory and the session's title then held words the user never wrote, and the HUD kept its own table of which plugin reads what, with its own size limits.

## Decision

1. **A typed field, paths alone.** `turn.submit { text, attachments }` and `UserInput::Text` hold `AttachedFiles`: at least one path, none empty, each once. The user's text stays as written. A request with no file is written as before, so a stored conversation still opens and no migration is needed.
2. **A path gives no right.** The gate judges each read as any other call: a protected folder is asked, a forbidden one refused.
3. **The core tells the model, the model picks the tool.** The paths follow the request in a part of their own, as JSON, so a file's name cannot leave its string. A name came with its file: an address in it was not given by the user (`agent/given.rs`). The part names no tool: each tool's description says what it reads. It comes back with the request in the next turns, since « et la deuxième partie ? » is about the same file. The same words about other files are another request.
4. **A text sent with files is always a request**, never an answer to a card nor a command said without the model: « oui » beside a document answers nothing.
5. **10 files at most in a request** (`FILES_MAX`), refused by the core with its reason. A turn has 12 steps (spec §6.2): one file read per step leaves two to answer. **Of these, 4 images at most** (`IMAGES_MAX`), told by their extension: the images a turn read take half of the conversation's room at most, which holds 4 at 1,280 tokens each when the tools take all their half. Past it, the older ones leave the request before the answer. When that still happens (an image under another name, a smaller context, tools loaded on the way), the note left in its place asks the model to say which images it answers about.
6. **The HUD holds no limit and no list of types.** A file too large or of an unknown kind is refused by the tool that opens it, in the answer.
7. **`files.read` also shows an image**: PNG, JPEG, WebP, GIF (its first frame) or BMP. What is valid UTF-8 is text; the rest is told by its bytes (`infer`), never by its name. Every image is decoded there, within the library's memory limit, turned upright as the phone that took it says, put on white where it is transparent, and brought within the 1,280 visual tokens the projector reads at most (`PIXELS_MAX`). It goes as a PNG, or as a JPEG past 1 MiB (`PNG_MAX_BYTES`, proposed): the history keeps what is sent, and llama-server decodes a picture whole before it makes it smaller. It also reads a WebP only when built with a video decoder. Another kind (HEIC, AVIF, TIFF) is refused with its name and the kinds that work, so the answer can tell the user what to do.
8. **A long text is read in parts.** `files.read` takes an optional `part`, from 1, and opens files up to 8 MiB (`READ_MAX_BYTES`); a text past 12 KiB (`PART_MAX_BYTES`) comes with a note: which part, of how many, how to ask for the next, and never to write the file back from a part. 12 KiB is what always reaches the model whole at 32,768 tokens: half of what the conversation keeps once the tools have their half and `tools.load` its tenth, 4,362 estimated tokens or 13,086 bytes, the note included.
9. **The core shortens the oldest long result first.** A turn that reads several parts passes the context after a few: the part just read stays whole, the first ones are cut (`agent::prompt::bound`).
10. **A pasted image becomes a file the user places**, since a request carries paths. The page gives the bytes to one command of the shell, `save_image`, which takes a PNG or a JPEG only, opens the system's save dialog, writes the file and answers its path. A name already taken is replaced whole, since the dialog asked the user. A copy that holds a text and its picture, as Word's and Excel's, pastes the text.
11. **Files can be sent alone.** The text is then empty: the history names the request by its files (`UserInput::preview`), the memory keeps nothing, and the core tells the model that the user wrote nothing and wants to know what the files hold (`FILES_ALONE`).

## Options rejected

- **The content in the command**: megabytes through the webview and the history, and a second way to read a file that the gate would not see.
- **Paths inside the text**: the first version, for the reasons above.
- **A plugin chosen by the HUD from the extension**: a copy of what each manifest says, wrong as soon as a plugin changes.
- **The pasted image in a folder of Jarvis's**: files the user does not see pile up, and the tools cannot read the data folder.
- **A higher limit, the text in one piece**: the core cuts a result to half of the conversation's room, so the end of the file would never reach the model, however large the limit.
- **A summary of the whole file, part by part, in the background**: the 40 parts of a 480 KiB text take as many model calls, a job of its own and not a tool's.
- **The page writes the pasted image** (`fs:allow-write-file`): a page taken over could write over any file the user attached, and a name the user agreed to replace had to be refused.
- **A question put in the user's mouth** (« Que contient ce fichier ? ») for files sent alone: the history and the memory would hold words the user never wrote.
- **PNG and JPEG sent as they are**: four photos would put tens of megabytes in the history and in each snapshot of the conversation, and a file of 1 MB can claim a gigabyte of pixels.

## Consequences

- `PROTOCOL_VERSION` is 55.
- The page writes no file, and `tauri-plugin-fs` is not registered: the scope it would check is shared by the paths chosen to open and to save ([security rules](../rules/security.md)).
- The plugins that read files are off by default: with « Fichiers » off, the model says so.
- One request holds a few parts of a long text, not all of it: the answer says which parts it comes from. A question about a word anywhere in a very long file has no tool yet.
- A text between 12 and about 36 KiB now takes two or three calls, where one could be enough with few tools on.
- A model the user brought without a vision projector cannot see an image, as with the screen's captures.

## Not decided here

- Dropping files on the window.
- HEIC, AVIF and TIFF images.
- Sound and video.

## Sources

- [`tauri-plugin-dialog` 2.9.0](https://docs.rs/crate/tauri-plugin-dialog/2.9.0/source/src/commands.rs): `open` and `save` add the chosen path to the `fs` scope.
- [`tauri-plugin-fs` 2.8.0](https://docs.rs/crate/tauri-plugin-fs/2.8.0/source/src/commands.rs): `write_file` checks that one scope, the reason it is not used.
- [`infer` 0.22](https://docs.rs/infer/0.22.0/infer/): types told by their signature.
- [`image` 0.25.10](https://docs.rs/image/0.25.10/image/struct.Limits.html): the reader's default limits hold a decode to 512 MiB.
- [llama.cpp b13098, `mtmd-helper.cpp`](https://github.com/ggml-org/llama.cpp/blob/b13098/tools/mtmd/mtmd-helper.cpp): `stb_image`, and WebP through the video decoder.
