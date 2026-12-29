# ADR-0063: What `jarvis.files` may do, and how guarded folders hold

- Status: Proposed
- Date: 2026-12-08
- Tickets: JAR-23, JAR-213

## Context

The permission gate judges the paths a call names ([ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0028](ADR-0028-protected-folders-asked.md)). It does not see what a tool reads below them: a read-only tool that goes down from a parent folder could return what a forbidden folder or Jarvis's data folder holds, and no list of these folders reaches a plugin (JAR-213).

## Decision

1. **One level for read-only tools.** `files.list` lists one folder, `files.read` reads one file.
2. **The recursive tool is not declared read-only.** `files.search` matches names only and follows no link. As a change, it is judged on a folder that holds a guarded one ([ADR-0054](ADR-0054-parents-of-guarded-folders.md)): asked for a protected folder, refused for a forbidden one or the data folder. Not read-only, every search is announced before it runs; it says `changesNothing`, so « Fonctions » shows it as a read ([ADR-0107](ADR-0107-tool-that-changes-nothing.md)).
3. **Every path argument is in the manifest's `paths`.** A batch rename takes one folder and bare names, so no path hides inside a list.
4. **Nothing is overwritten but by `files.write`**, which returns the unified diff and refuses a file it could not show (not UTF-8, over the limit, read-only). A rename or a move onto an existing path fails; a move does not cross volumes.
5. **`files.delete` always confirms** (`delete_file`) and removes one file or one empty folder, never a tree.
6. **The server fails closed** on what a canonical path never is: relative, holding `..`, or a link.
7. **Off by default** until the core guards the installation folder, where a write could change a plugin's manifest (consequence of ADR-0060, open pull request of JAR-175).
8. **Limits** (an image is opened up to 8 MiB since [ADR-0126](ADR-0126-attached-files.md), a text since [ADR-0179](ADR-0179-long-file-read-in-parts.md)): a text file written or compared up to 256 KiB (about 87,000 tokens at 3 bytes a token, past any profile's context); 1,000 entries listed; 100 search results; 100,000 entries visited by a search. They are round bounds on memory and time, not measured.

## Consequences

- A search is announced as a step. It is asked when the user sets the tool to « Demander » ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)) or when its folder holds a protected one.
- A search of the home folder is refused where it holds the data folder: the user searches a folder inside it.
- Left open: the card does not name the protected folder a parent holds (JAR-213 point 3); `system.run`'s working folder (point 1); between the gate's check and the call, another local process could replace a parent folder by a link.
- Left open: the HUD's popup does not read the diff yet.

## Sources

- Project specification EF-07, EF-08 (as cited by JAR-23).
- [`renamore`](https://docs.rs/renamore): `renameat2(RENAME_NOREPLACE)`, `renamex_np(RENAME_EXCL)`, `MoveFileExW` without replace.
