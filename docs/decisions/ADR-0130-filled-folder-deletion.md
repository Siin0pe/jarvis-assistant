# ADR-0130: A filled folder is deleted only once the user allowed it in the settings, asked each time, and goes to the recycle bin

- Status: Proposed; amends point 5 of [ADR-0063](ADR-0063-files-plugin.md) (`files.delete` never removes a tree); point 4 amended by [ADR-0217](ADR-0217-no-window-opens-by-itself.md)
- Date: 2026-12-23
- Ticket: JAR-522

## Context

`files.delete` removes one file or one empty folder ([ADR-0063](ADR-0063-files-plugin.md)). Asked to delete a filled folder, Jarvis shows a card, takes the « oui », then fails with the system's error 145 (« The directory is not empty »): the user confirmed a step that could never succeed.

A filled folder holds more than its name says, so one misheard sentence costs far more than for one file. The user asked for a setting that is off by default, for Jarvis to open it the first time it is needed, and for a confirmation said in everyday words, which [ADR-0157](ADR-0157-card-answered-by-voice.md) gives every card.

## Decision

1. **A setting, off by default**: `PermissionSettings::folder_deletion` (`folderDeletion` in `permissions.toml`), « Supprimer les dossiers remplis » (« Delete folders that are not empty ») in « Réglages, Confidentialité ». A file without the key reads as off.
2. **The gate decides, not the plugin**: for a tool that confirms with a deletion (`PermissionReason::deletes`), it asks the `PathResolver` whether a path is a folder that holds entries (`holds_entries`). A folder it cannot read is refused, never taken for an empty one. So is a link (a junction on Windows) to a filled folder: the gate resolves it, and the folder it leads to would go in place of the link the user sees.
3. **What the gate approved is what the tool may do.** The manifest names the argument (`contentBy`, `/withContent` for `files.delete`) where the gate writes, over whatever the model sent, whether the folder goes with its content. The plugin leaves a filled folder as it is without it. The check alone would not hold: a move earlier in the same step can fill the folder after the gate looked, with no card and the setting off.
4. **Off, the call is refused with no card**, the model is told why, and the core opens the setting (`ui.show`, page `folders`), once per step. Turning the setting on deletes nothing: the user asks again. After text from outside in the same turn, the call is refused and the settings do not open: a web page or a file must not make Jarvis point at the switch (the model may still open any page of the settings with `ui.show`). File names are such text, so « trouve le dossier Vacances et supprime-le » does not open them either; the same request in the next turn does.
5. **On, every deletion is asked** (`PermissionReason::DeleteFolder`), whatever the tool's permission or an `allow` rule says, with no « always » on the card. The card, Jarvis's sentence and the receipt ([ADR-0132](ADR-0132-receipt-after-each-action.md)) say « et tout ce qu'il contient ». The card and the sentence add, before the « oui », that it goes « définitivement si la corbeille est désactivée ou trop petite »: aloud, once after the folders and never after another step, not counted in the announcement's bound, and in the same sentence, as one of two sentences is answered on screen after text from outside (ADR-0106, point 2). « oui » and « oui, supprime-le » answer it, as any deletion. Past the announcement's bound ([ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), point 3), Jarvis still names each such folder, two of the same name twice, and the protected ones it holds. The switch turned off while the card is open, a « oui » deletes nothing.
6. **A filled folder goes to the system's recycle bin**, whole, and the result says so. With no bin for that place (a network share, some removable disks), the call fails and the folder stays in its place. The plugin reads the outcome on the disk, not in the system's answer: « can be restored » is said only of a folder seen in the bin, a refusal says that the folder is still in its place, and otherwise the user is told to look in the bin. A file and an empty folder are still deleted for good, as before.
7. **The bin is reached through [`dua-trash`](https://docs.rs/dua-trash)**, in `jarvis_files::bin` only. `trash`, the usual crate, is declared unmaintained by its author, who points to it. `dua-trash` asks Windows to recycle and nothing else (`ITransferSource::RecycleItem`, where `IFileOperation::DeleteItem` deletes for good what it cannot recycle), moves to the freedesktop.org trash on Linux, and uses `NSFileManager` on macOS.

## Consequences

- `dua-trash` is recent and before 1.0, with one version: one module knows it, and its updates are to be read. It is patched from `vendor/dua-trash` to take `jiff` 1, as its own `jiff` 0.2 would be locked beside it ([ADR-0164](ADR-0164-dependency-checks.md)); Windows does not use `jiff`.
- A folder filled after the gate looked is not deleted: the plugin says so, and the model asks again. One already approved with its content goes to the bin with what was added since.
- Microsoft does not document what `RecycleItem` does when the user turned the bin off for a drive, or when the folder is larger than the bin. It is to be tried by hand on Windows; were the folder deleted for good, Jarvis would say that it was not seen in the bin, after the fact. The switch's description, the card and Jarvis's question warn of both cases. The gate does not refuse them: no documented way was found to read whether a drive's bin is off, nor its size.
- A file is still deleted for good, so the content of a folder can go file by file, each asked unless the user set `files.delete` to « Toujours », the switch off included. The model is told not to; files sent to the bin too would close it, in a ticket of its own.
- A deletion in a protected folder keeps the protected folder's card ([ADR-0028](ADR-0028-protected-folders-asked.md)); « oui » and « supprime-le » answer it.
- `PermissionSettings`, `PermissionReason` and `ToolPolicy` change: `PROTOCOL_VERSION` is 86.

## Sources

- [`ITransferSource::RecycleItem`](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-itransfersource-recycleitem).
- [System error codes, `ERROR_DIR_NOT_EMPTY` (145)](https://learn.microsoft.com/windows/win32/debug/system-error-codes--0-499-).
- [FreeDesktop.org Trash specification](https://specifications.freedesktop.org/trash-spec/latest/).
- [`trash`](https://crates.io/crates/trash) and [`dua-trash`](https://crates.io/crates/dua-trash), their READMEs and sources.
