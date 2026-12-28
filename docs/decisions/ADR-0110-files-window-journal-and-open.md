# ADR-0110: The files' window shows the plugin's journal of its changes and opens « Confidentialité » on a click

- Status: Proposed
- Date: 2026-12-14
- Ticket: JAR-439
- Amends: [ADR-0063](ADR-0063-files-plugin.md), [ADR-0093](ADR-0093-function-window-contract.md)

## Context

A function's window shows what its plugin holds ([ADR-0089](ADR-0089-plugin-windows.md)). `jarvis.files` holds nothing of its own: it acts on the user's files, and the folders it may reach are the core's settings (protected and forbidden folders, `allow` rules, [ADR-0028](ADR-0028-protected-folders-asked.md), [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)), which a page cannot change: its only request is a call of its own plugin's tools ([ADR-0093](ADR-0093-function-window-contract.md)). The history keeps every change as a step of a turn, among the rest of the conversation, and the window cannot read it (a page hears no core event).

## Decision

1. **The plugin keeps a journal of the changes it made.** After a `files.write`, `files.rename`, `files.move` or `files.delete` that succeeded, the server adds the kind of change, its path, the new path of a rename or a move, and the time; never a content, a diff or an argument other than a path. The journal keeps the last 50 changes (`JOURNAL_MAX`, the oldest goes), in `plugin-data/jarvis.files/files-journal.json` of the data folder, on this computer only, written crash safe as the other plugins write their files. A journal that cannot be saved leaves the change done and says so in its result; a journal file this build cannot read leaves the other tools working, is never written over, and `files.recent` gives the reason.
2. **`files.recent` reads it**, newest first, as JSON. It takes no argument and names no path, so it is `readOnly` and the window reads it unseen ([ADR-0093](ADR-0093-function-window-contract.md) §2), under the plugin's `files` permission and the user's rules.
3. **The window lists the journal and offers the folders' settings.** It reads `files.recent` at its start and on each `changed` (which every change of the plugin sends, by voice included), and its button « Ouvrir Confidentialité » opens the settings' « Confidentialité » scrolled to « Accès aux dossiers », where the folders Jarvis may reach are set ([ADR-0109](ADR-0109-permissions-shown-where-they-act.md)): the screen `settings` takes `folders`, as « Fonctions » takes `plugin`.
4. **A page may ask the HUD to open a place, on the user's click only.** The contract gains `{ type: "open", place }` (`FromPage`), `place` one of a fixed list (`PLACES` in `function-window/host.ts`: `privacy`). The HUD opens it only while the page's frame has the focus, which a click in the page gives it, so a page never moves the HUD on its own; any other place is ignored. `WINDOW_API` stays 1: a page that never sends `open` is unchanged, and the HUD answers nothing to it.

## Consequences

- The window shows the plugin's own changes only: a file the user changed by hand, or another plugin's change, is not in it, nor is a call that failed.
- The journal holds the user's file names and folders: it is the plugin's data, under the data folder like the history, and nothing of it leaves the computer.
- A page can ask for no other screen than those of `PLACES`; a new place is a change of `host.ts` and of this ADR.
- The page's side of the contract (`jarvis-window.js`) has `open(place)`; its one source lives under the HUD and is copied into each plugin's window folder, so every plugin's copy carries it.

## Not decided here

- A way to clear the journal from the window.

## Sources

- [ADR-0093](ADR-0093-function-window-contract.md): the contract this amends.
- [HTML, `document.activeElement`](https://html.spec.whatwg.org/multipage/interaction.html#dom-document-activeelement): when the focus is in a child navigable (a frame's page), the parent's `activeElement` is the frame's element, so the HUD reads that the user is in the page.
