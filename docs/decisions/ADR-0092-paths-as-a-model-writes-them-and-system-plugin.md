# ADR-0092: A path is read as a model writes it before the gate checks it, and the system plugin is a closed list of commands

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-401

## Context

A small local model asked to list the desktop does not know the user's folder: it writes `bureau`, `~/Desktop`, `"C:\Users\Desktop"` or a name in the wrong case, and the files plugin refuses every path that is not absolute. It also has no way to answer « combien de place reste-t-il ? » or « ouvre la calculatrice ».

The permission gate canonicalizes every declared path and gives the tool the path it checked ([ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0028](ADR-0028-protected-folders-asked.md)). A plugin that turned `bureau` into a folder itself would act on a path the gate never saw.

## Decision

1. **The gate's resolver reads a path as a model writes it** (`system_paths/spelling.rs` in the shell), before it canonicalizes it: quotes and spaces around it are taken off; a first part that is `~` or a usual folder's name, in French or in English, case and accents ignored, with or without « mon », « mes », « le », « my » (`bureau`, `desktop`, `documents`, `téléchargements`, `downloads`, `images`, `pictures`, `musique`, `music`, `vidéos`, `videos`, `dossier personnel`, `home`) becomes that folder, as the system gives it (`dirs`: the Known Folders API on Windows, which follows a folder moved into OneDrive; the XDG user folders on Linux); a name that does not exist becomes the one name of its folder that differs only by case, when there is exactly one. The gate checks the result and the tool gets it, so nothing is widened: a text that is none of these is still refused unless absolute.
2. **A path where nothing is names the closest ones.** The files plugin answers a missing path with up to 5 paths of the nearest existing folder whose names are closest to the missing one (one holds the other, or a Levenshtein distance of at most a third of the letters, two at least, `strsim`), or that folder itself, so the model can try again. Only names one level down are read, as `files.list` gives them.
3. **Examples where the model reads them.** Every tool description of the files and system plugins ends with one or two calls (« quels fichiers sur mon bureau ? » → `{"path":"bureau"}`), every path argument names the usual folders, and the system prompt says a path may be a usual folder's name and gives two calls of tools « when the tool is offered ».
4. **`jarvis.system` is a closed list of typed commands, never a shell.** `system.time`, `system.calculate` (JAR-567), `system.disks`, `system.machine` (system, processor, memory, battery), `system.programs` (each program once, the 30 largest in memory) and `system.volume` only read and are `readOnly`. `system.set_volume { level }` (0 to 100), `system.open_app { name }` and `system.open_folder { path }` change something and follow each tool's permission ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)). An application's name only picks one of the Start menu's shortcuts (the user's and every user's, uninstallers left out); a folder is in `paths`, so the gate judges it, and the plugin opens it only when it is a folder, never a file its handler would run. No argument is ever run as a command. The plugin starts on (`defaultEnabled`): what it reads is the machine's state, and what it changes asks.
5. **Per system.** Windows reads the battery with `GetSystemPowerStatus`, the volume through Core Audio (`IAudioEndpointVolume`) and the Start menu through the Known Folders API; Linux reads the battery from `/sys/class/power_supply` and refuses the volume and the applications with a reason, their port (PipeWire, the `.desktop` files) being planned; folders open with the system's handler on both (`open`).
6. **Limits, proposed:** 5 closest paths, 1,000 entries read for them (`LIST_MAX`); 30 programs; 2,000 shortcuts read, 4 folders deep. A calculation: 120 characters, 8 parentheses, 60 characters for its result, 1 s.
7. **A calculation is worked out by a library, never by the model** (JAR-567): `system.calculate` hands it to [`fend-core`](https://docs.rs/fend-core) (MIT, no dependency, units included, stopped by a deadline). What the library would misread in silence is refused first, with how to write it: by the rules of [its manual](https://github.com/printfn/fend/blob/main/documentation/chapters/expressions.md), a comma or a stray space or point inside a number, a percentage of nothing (`2349 + 20%`), « degrees C », an angle without its unit, a date, and any sign that writes a function, which could call itself for ever. A divisor and its unit get the parentheses they need, `437 km / (5 hours)`: refused, a small model often asks the user instead of trying again. Thousands set apart are joined for the same reason, `1.250.000`, `350.000` or `1 250`; `1.250` alone stays one and a quarter, and is refused beside one of them. Units are also known by their French names (`5 heures`), which the model writes although asked for English. A calculation opens 8 parentheses at most: the library reads `2(2(2(…` again at each level, 2 s for 18 of them and twice as long for each one more, without asking its interrupt. Compared on the same calculations: `cpc` answers 5,516,978 to `2349 - 35% of 2349`, panics on `1 / 0` and fetches rates by itself; `rink-core` does not read `17.5% of 2349.90`; `numbat` neither, with 185 crates. It has no currency rate and says so. `evalexpr` was left out for its AGPL license and its lack of units.

## Consequences

- A model that writes `bureau/notes.txt` reaches the desktop's file on every machine, OneDrive included, and the card shows the real path.
- The closest names come from a folder the gate allowed, one level down: they show no more than `files.list` of that folder would.
- `system.programs` lists names programs give themselves: its output is `untrustedOutput`.
- Left open: the volume and the applications on Linux and macOS; the battery on macOS; a measure of the share of right calls on the small local model before and after.

## Sources

- [`dirs`](https://docs.rs/dirs): `desktop_dir` and the others through `SHGetKnownFolderPath` on Windows and `xdg-user-dirs` on Linux.
- [`IAudioEndpointVolume`](https://learn.microsoft.com/en-us/windows/win32/api/endpointvolume/nn-endpointvolume-iaudioendpointvolume), [`GetSystemPowerStatus`](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getsystempowerstatus).
- [`sysinfo`](https://docs.rs/sysinfo/0.38): disks, memory, processes.
- [`open`](https://docs.rs/open): the system's handler, detached.
