# ADR-0128: The models can live in a chosen folder, guarded and left out of the data folder

- Status: Proposed
- Date: 2026-12-23
- Tickets: JAR-514, JAR-515, JAR-516, JAR-452
- Completes: [ADR-0012](ADR-0012-local-storage.md) (where the models live), [ADR-0072](ADR-0072-onboarding-journey.md) (the folder chosen before the first downloads, built in JAR-516)

## Context

Jarvis keeps its models under `<data>/models/`, in `%LOCALAPPDATA%\Jarvis` on Windows, on the system disk. The language models weigh more than 11 GB. A user with a second disk could move the whole data folder only with `JARVIS_DATA_DIR`; the models alone could not leave the system disk.

The data folder holds `config.toml`, so the chosen models folder cannot be kept outside the data folder in a pointer that replaces it: the key goes in `config.toml` (`modelsFolder`, `<chosen>/Jarvis/models`). Models are what is big; the database, the settings and the logs stay in the data folder (ADR-0012).

## Decision

1. **One optional key, `modelsFolder`**, in `config.toml`: an absolute path ending in `Jarvis/models`, `<chosen>/Jarvis/models` (or `<chosen>/models` when `<chosen>` is already named `Jarvis`). Without the key the models stay in `<data>/models/` and nothing changes. A relative path, a path with `..`, or one that does not end in `Jarvis/models` is an error at start, like any other key `config.toml` cannot read. `ConfigStore` writes the key alone with `toml_edit`, keeping the file's comments and its other keys.
2. **`DataDir` reads the key at start** (`DataDir::resolve` / `DataDir::open`). `DataDir::models_dir()` returns the chosen folder, and `DataDir::create` never creates a chosen folder: its disk may be absent. The default `<data>/models/` is still created when the key is absent.
3. **A missing chosen folder lets Jarvis start.** The model store refuses to list or install the models with `ModelFailure::Folder` when the folder is not there: no folder is recreated and nothing is downloaded, and `models.state` says it. A GGUF the user brought and a catalogue profile whose files are not installed do not stop the start either.
4. **The models folder is Jarvis's own folder.** `OwnFolders` gains `models` beside `data` and `installation` (ADR-0077): a tool path in it is refused with no question, even when the folder does not exist yet, and a change to a folder that holds it is refused too. When its disk is absent and the path cannot be resolved, the gate keeps the configured path instead of refusing to start (ADR-0028's comparison is the canonical caseless match).
5. **Windows uninstallation follows the key.** At each start Jarvis writes the chosen path in `<data>/models-folder.txt` as UTF-16LE with a BOM and a line end, and removes the file when the key is absent (`config.toml` is the truth). When « Delete app data » is checked and the uninstaller does not run as an update, it reads the file before removing the data folder; if the path ends in `\Jarvis\models`, it removes only that folder recursively, then the `Jarvis` parent when it is empty. Other files of the chosen folder stay, and Linux removes no user data.
6. **Moving the models** (`JAR-515`): a port `ModelsRelocation` (`jarvis-protocol`), implemented by `jarvis-models` (`DiskModelsLocation`), copies the current folder to the destination the user chose (or the default `<data>/models/`), one file at a time to `.part` then renamed, each file verified by SHA-256 and never overwritten: a destination file with the same name and SHA-256 is reused, a different one refuses the move. Symbolic links are refused; a destination without write permission, without room for the folder's size plus `RESERVE`, or inside Jarvis's data folder, installation folders or the current models folder is refused before any copy. The source folder stays intact and in use; its `.lock` is held for the whole copy, so `jarvis-models` running there is refused as busy. The core holds one move at a time, pauses `ModelInstaller` and waits for its run to end, refuses `models.download`, profile switches and recognition changes while moving, and resumes the installer after a cancel or failure. Once every copy is verified, `config.toml` records `modelsFolder` (absent for the default), `previousModelsFolder` (an absolute path ending in `models`, without `..`) and, when `customModel` pointed inside the old folder, its new path in one atomic write; then Jarvis stops and restarts after the logs are written. At the next start, files in `previousModelsFolder` that are identical in the current folder are deleted, empty folders removed, and `previousModelsFolder` cleared only when it still names the cleaned folder; an overlapping previous and current folder is refused, and the old folder stays otherwise. Commands are `modelsFolder.check` (the current folder and, when asked, the destination with its free and needed bytes), `modelsFolder.move { folder }` (`null` returns to the default) and `modelsFolder.cancel`, with the `modelsFolder.state` event. A missing chosen disk starts no move copy: choosing another folder writes the choice and lets the models download there, and `default` returns to `<data>/models/`. The settings' « Général » line shows the folder and its size, opens it (`JarvisFolder::Models`), moves with progress and cancel, and offers retry, another folder and the default when the folder is missing. `jarvis-models fetch` reads the same `models-folder.txt` pointer when `--dest` is omitted.
7. **Choosing the folder at the start of the onboarding** is JAR-516. This ADR fixes the key, the folder and move rules, and the uninstaller they rely on.

## Consequences

- The default stays `<data>/models/`; an existing installation is untouched without `modelsFolder`.
- A user who edits `config.toml` by hand with a bad `modelsFolder` gets a refused start whose message names the key; the HUD does not guess a default.
- A chosen disk that is absent at start does not recreate directories or start a download: the models report the folder failure until the disk is back or the user chooses another folder (JAR-515).
- On Windows the uninstaller deletes only the models folder Jarvis records, never siblings of `<chosen>/Jarvis`, even when the checkbox is checked; the small pointer file is rewritten at every start and deleted with the key removed.
- `jarvis-models`' command-line tool and the settings' folder line read the same `models-folder.txt` pointer or `modelsFolder` key.

## Sources

- JAR-514, JAR-452 and its design note « Choisir où vont les modèles, à l'installation et dans les réglages » (2026-12-23).
- [ADR-0012](ADR-0012-local-storage.md), [ADR-0072](ADR-0072-onboarding-journey.md), [ADR-0077](ADR-0077-plugins-shipped-and-installation-guarded.md), [ADR-0028](ADR-0028-protected-folders-asked.md), [ADR-0026](ADR-0026-voice-output-kept-in-config.md).
- NSIS documentation, `FileReadUTF16LE`: reads UTF-16LE lines and skips a BOM at the start of the file (https://nsis.sourceforge.io/Docs/Chapter4.html).
