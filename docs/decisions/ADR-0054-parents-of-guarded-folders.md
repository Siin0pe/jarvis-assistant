# ADR-0054: A change to a folder that holds a guarded one is judged like the guarded one

- Status: Proposed
- Amended by: [ADR-0116](ADR-0116-tool-access-and-parsed-rules.md): the flags are one `access` (`reads`, `readsShallow`, `changesNothing`, `changes`), and the gate judges the tool parsed (`ToolRules`)
- Date: 2026-12-08
- Tickets: JAR-198, JAR-213
- Completes: [ADR-0028](ADR-0028-protected-folders-asked.md)

## Context

Rule 1 asked only whether a path is a guarded folder or inside it. Deleting or moving a parent folder was therefore `Elsewhere`: removing the user's home took `.ssh` along, and removing `%LOCALAPPDATA%` took Jarvis's data folder, with no refusal and no question. No file tool is plugged in yet (JAR-23), so nothing could do it.

## Decision

For a tool whose policy is not `read_only`, or is `read_only` without being `shallow` (JAR-213), each path argument is also checked for what it holds:

1. A path that holds Jarvis's data folder or a folder the user forbids is **refused**.
2. A path that holds a protected folder is **asked**, as a path inside it (ADR-0028 points 1 and 2): every time, in every mode, with no « always ».
3. Refusals are checked first: a protected folder that holds a forbidden one is refused.

The comparison is the one of ADR-0028 point 7: canonical paths, name by name, by the Unicode canonical caseless match.

A tool that says it is `shallow` (JAR-213) does not change: it is `read_only` and reads only the folder it is given and what is directly in it, so listing the home folder is not asked. A read-only tool that does not say so is assumed to walk the tree below its paths, and a walk of a parent folder could return what is inside the data folder, a forbidden folder or a protected one: the gate fails closed and judges it as a change. Nothing is given to the plugin to check path by path.

The card says what goes with a parent folder: when a path holds protected folders, the call's sentence ends with « (contient le dossier protégé X) », or « les dossiers protégés X, Y » (JAR-213). The question is asked as for a path inside one: every time, in every mode, with no « always ».

## Consequences

- The policy does not say what a tool does with each path, so every path of a tool that is not read-only is checked, a destination included: writing into a folder given as such (a parent of a guarded folder) is refused or asked, while the path of the file to create there is not. `jarvis.files` (JAR-23) passes the paths it changes, not their parent folder.
- The root of the drive or file system that holds a guarded folder holds it: such a tool cannot take it as a path. A drive with no guarded folder is not affected.
- A working folder is a path like any other: `system.run` with `cwd` set to the user's home is refused, whatever the command, as the policy cannot tell a folder a tool works in from one it changes. The tool is given a folder that holds nothing guarded.
- A guarded folder that is itself a link is known by its target. Deleting a parent of the link removes the link, not the target, and is not seen.
- The core cannot see inside a command line: `jarvis.system`'s commands stay asked each time (ADR-0028 point 6).
