# ADR-0199: an application is opened by its exact name

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-797
- Supersedes: how [ADR-0147](ADR-0147-open-windows.md) reads a Store window's title (point 1) and matches a name to an application and a window (point 3); in [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), « uninstallers left out » (point 4)

## Context

`system.open_app` chose an application by a name heard the same, by the start or a part of a name, and a window by the words both names share. It then opened or raised what it had found without asking, so « word » could launch `WordPad`. Uninstallers were hidden by three words, and the application of a window with no program of its own was read after the last « - » of its title.

## Decision

1. **An application is the one whose whole name is given, case ignored.** A window is its own when its name, or what its program says of itself, is that name, whole and case ignored. What the program says is not read when the menu gives the window the name of another application than the chosen one.
2. **Any other name opens nothing**: the error gives the name of every application of the menu, and the model chooses.
3. **Every shortcut of the Start menu is listed**, uninstallers included.
4. **A window with no program of its own is named by its whole title.**

Opening an application follows the same permission as before. No tool, model call or request is added.

## Consequences

- « ouvre Word » needs the exact name, so it sometimes takes one more step, and one more confirmation when the tool asks for one.
- An application already open under another name than the menu's (« Microsoft Word » for « Word ») is started again (JAR-648).
- The list of the applications goes into the model's context after a wrong name. Its size was not measured.
- The model can open an uninstaller, after the permission of the tool: a « Toujours » given to `system.open_app` covers it too, with no card.

## Rejected

- **Keeping the comparisons until a replacement is measured**: the developer decided to remove them without replacement or measure (2026-12-30).
- **A tool that lists the applications or raises a window by its id**: no new tool.
