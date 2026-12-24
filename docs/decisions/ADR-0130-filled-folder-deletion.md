# ADR-0130: A filled folder is deleted only once the user allowed it in the settings, after a spoken confirmation, and goes to the recycle bin

- Status: Proposed; amends point 5 of [ADR-0063](ADR-0063-files-plugin.md) (`files.delete` never removes a tree)
- Date: 2026-12-23
- Ticket: JAR-522

## Context

`files.delete` removes one file or one empty folder ([ADR-0063](ADR-0063-files-plugin.md)). Asked to delete a filled folder, Jarvis shows a card, takes the « oui », then fails with the system's error 145 (« The directory is not empty »): the user confirmed a step that could never succeed.

A filled folder holds more than its name says, so one misheard sentence costs far more than for one file. The user asked for a setting that is off by default, for Jarvis to open it the first time it is needed, and for a confirmation said in everyday words.

## Decision

1. **A setting, off by default**: `PermissionSettings::folder_deletion` (`folderDeletion` in `permissions.toml`), « Supprimer les dossiers remplis » in « Réglages, Confidentialité ». A file without the key reads as off.
2. **The gate decides, not the plugin**: for a tool that confirms with a deletion (`PermissionReason::deletes`), it asks the `PathResolver` whether a path is a folder that holds entries (`holds_entries`). A folder it cannot read is refused, never taken for an empty one.
3. **What the gate approved is what the tool may do.** The manifest names the argument (`contentBy`, `/withContent` for `files.delete`) where the gate writes, over whatever the model sent, whether the folder goes with its content. The plugin leaves a filled folder as it is without it. The check alone would not hold: a move earlier in the same step can fill the folder after the gate looked, with no card and the setting off.
4. **Off, the call is refused with no card**, the model is told why, and the core opens the setting (`ui.show`, page `folders`), once per step. Turning the setting on deletes nothing: the user asks again. After text from outside in the same turn, the call is refused and the settings do not open: a web page or a file must not bring the user to the switch. File names are such text, so « trouve le dossier Vacances et supprime-le » does not open them either; the same request in the next turn does.
5. **On, every deletion is asked** (`PermissionReason::DeleteFolder`), whatever the tool's permission or an `allow` rule says, with no « always » on the card. The step says « et tout ce qu'il contient ». Past the announcement's bound ([ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), point 3), Jarvis still says it, with the number of folders: « Supprimer 3 dossiers et tout ce qu'ils contiennent, d'accord ? ».
6. **The confirmation is said in everyday words.** To any card, « oui » is also « ouais », « vas-y », « je confirme », « go ahead »… (`DirectCommand::Yes`). To a card that only deletes, « supprime-le », « tu peux supprimer », « vas-y supprime » and « delete it » answer too (`DirectCommand::ConfirmDeletion`). With any other card, or none, these words are a request and go to the model. Silence and anything else delete nothing.
7. **« supprime » alone and « d'accord » are not a confirmation**: Jarvis's own announcement holds both (« Je vais supprimer…, d'accord ? »), and an echo the microphone lets through would answer the card.
8. **A filled folder goes to the system's recycle bin**, whole, and the result says so. With no bin for that place (a network share, some removable disks), the call fails and nothing is deleted. The plugin reads the outcome on the disk, not in the system's answer: « can be restored » is said only of a folder seen in the bin, « not deleted » only of one still in its place, and otherwise the user is told to look in the bin. A file and an empty folder are still deleted for good, as before.
9. **The bin is reached through [`dua-trash`](https://docs.rs/dua-trash)**, in `jarvis_files::bin` only. `trash`, the usual crate, is declared unmaintained by its author, who points to it. `dua-trash` asks Windows to recycle and nothing else (`ITransferSource::RecycleItem`, where `IFileOperation::DeleteItem` deletes for good what it cannot recycle), moves to the freedesktop.org trash on Linux, and uses `NSFileManager` on macOS.

## Consequences

- `dua-trash` is recent and before 1.0: its version is held by `Cargo.lock`, and one module knows it.
- A folder filled after the gate looked is not deleted: the plugin says so, and the model asks again. One already approved with its content goes with what was added since, and can be taken back.
- Microsoft does not document what `RecycleItem` does when the user turned the bin off for a drive, or when the folder is larger than the bin. It is to be tried by hand on Windows; were the folder deleted for good, Jarvis would say that it was not seen in the bin.
- A file is still deleted for good, so the content of a folder can go file by file, each asked unless the user set `files.delete` to « Toujours ». The model is told not to; files sent to the bin too would close it, in a ticket of its own.
- « supprime-le » said after a click on the card starts a new request, which ends the running turn, as before this decision.
- A deletion in a protected folder keeps the protected folder's card ([ADR-0028](ADR-0028-protected-folders-asked.md)): « oui » and « je confirme » answer it, « supprime-le » does not.
- After text from outside, [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md) holds: the spoken confirmation counts only if Jarvis said the step aloud.
- `PermissionSettings`, `PermissionReason` and `ToolPolicy` change: `PROTOCOL_VERSION` is 59.

## Sources

- [`ITransferSource::RecycleItem`](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-itransfersource-recycleitem).
- [System error codes, `ERROR_DIR_NOT_EMPTY` (145)](https://learn.microsoft.com/windows/win32/debug/system-error-codes--0-499-).
- [FreeDesktop.org Trash specification](https://specifications.freedesktop.org/trash-spec/latest/).
- [`trash`](https://crates.io/crates/trash) and [`dua-trash`](https://crates.io/crates/dua-trash), their READMEs and sources.
