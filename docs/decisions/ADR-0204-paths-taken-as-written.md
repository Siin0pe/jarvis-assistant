# ADR-0204: A path is taken as written, with no usual folder name or case correction

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-736
- Supersedes: the usual folder names, `~`, quotes, wrong-case resolution and case correction of point 1 of [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), the usual folder names of path arguments and examples in point 3 of that ADR, and the clause of point 1 of [ADR-0196](ADR-0196-no-example-calls-in-the-prompt.md) that keeps « a path may be a usual folder's name » in the system prompt

## Context

The permission gate's resolver turned a usual folder's name written by the model (« bureau », `downloads`, « ma clé USB ») into the user's real folder, and corrected a wrong case to the only matching name of its folder. The developer decided on 30 December 2026 to remove these lists and this correction, with no replacement and no measure (JAR-736).

## Decision

1. **A path is taken as written.** The shell canonicalizes it with `soft-canonicalize` (links followed, dangling ones included, a relative path refused) without reading usual folder names in French or English, `~`, quotes or a USB key's name, and without correcting a name's case. A missing file is reported as missing by the plugin.
2. **The lists and their words are removed.** The French and English folder-name tables, `KnownFolders`, `usb_key`, the removable-drive reader and the case-only match leave the shell; the system prompt and the path descriptions and examples of the files and system plugins name no usual folder or USB key.
3. **What stays.** Protected and forbidden folders are judged in the core on the canonical real path, compared caseless (`Folders`, [ADR-0028](ADR-0028-protected-folders-asked.md)); the dictated-folder lookup for reads and folder opening (`PathLookup::SpokenFolders`) stays; a move that changes only a name's case keeps the target's written case ([ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md)).

## Consequences

- « mon bureau » is no longer translated to a path; a path written as a usual folder's name, with `~` or in the wrong case on a case-sensitive system, is refused or reported missing.
- A model writes an absolute path, or asks a tool for the folder's entries first. No new tool, model call or measure is added.

## Rejected

- **A closed `location` enum in the tools** (audit L9): not in the ticket, no new tool or field.
- **Keeping the lists or the case correction until a measured replacement**: refused by the developer on 30 December 2026 (project decision 4).
- **Letting the model choose after the plugin's error**: the files plugin already names the closest paths (R52/C13, another ticket).

## Sources

- [JAR-736](https://linear.app/siin0pe/issue/JAR-736).
- [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0028](ADR-0028-protected-folders-asked.md), [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), [ADR-0196](ADR-0196-no-example-calls-in-the-prompt.md).
- Audit of 29 December 2026, L9 and R51.
