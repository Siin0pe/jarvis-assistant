# ADR-0077: The installers ship the built-in plugins, and the installation folder is guarded

- Status: Proposed, decisions 1 and 3 amended by [ADR-0138](ADR-0138-team-plugins-installed-afterwards.md)
- Date: 2026-12-12
- Tickets: JAR-296 (follows JAR-175 / ADR-0060, JAR-252 / ADR-0070, JAR-213 / ADR-0063)

## Context

The beta installers `v0.1.0-beta.1` and `beta.2` shipped no plugin: `%LOCALAPPDATA%\Jarvis\plugins` was empty, and no plugin started. [ADR-0060](ADR-0060-where-the-builds-plugins-are-read.md) says how the application reads them (the `plugins/` folder of its resources, each server's program beside the executable) and says that shipping one is adding its folder to `bundle.resources` and its program to `bundle.externalBin`. Nobody did it once the plugins were written.

The same ADR noted a gap that had to be closed before a plugin that writes files ships: the permission gate refused Jarvis's data folder and the folders the user forbids, but **not the installation folder**. A tool allowed to write there could change a manifest read at the next start, and so choose which calls run without a card, or replace a program Jarvis starts.

## Decision

1. **The installation folder is refused like the data folder.** `PermissionGate::new` takes Jarvis's own folders (`OwnFolders`): the data folder and the installation's folders. A path in an installation folder is refused with no question, whatever the validation mode, the rules and the user's answer; a change to (or a walk through) a folder that holds one is refused too ([ADR-0054](ADR-0054-parents-of-guarded-folders.md)). The comparison is the one the data folder already has: canonical paths, the Unicode canonical caseless match ([ADR-0028](ADR-0028-protected-folders-asked.md)). An installation folder that cannot be resolved stops the start, as the data folder does: a gate that guards less is never started.
2. **The installation's folders** are the folder of Jarvis's executable (its programs: Jarvis, llama-server, the plugins' servers, and on Windows the resources beside them), the plugins' programs folder when it is another, and the plugins' manifests folder (`plugins/` of the resources; under `usr/lib/Jarvis/` in the AppImage and the deb package). A development build guards its own `target` folder and the folder named by `JARVIS_PLUGINS_DIR` the same way.
3. **The shipped plugins are a list in the repository**, `.github/scripts/plugins-bundle/shipped.mjs`, and every other folder of `plugins/` is held back with its reason; a test fails on a folder in neither list, so a new plugin is shipped or held by a decision, never by omission. **Shipped**: every plugin but `echo`; `reminders` and `websearch` start on, the others off until the user turns them on in Réglages, « Fonctions ». Held: `echo` (the test plugin, never shipped, ADR-0060).
4. **How they ship**: the release builds each shipped server in release for the installer's target (`cargo build --release -p <program>`), `plugins-bundle.mjs stage` copies it as a sidecar (`binaries/<program>-<triple>`, which Tauri writes beside the executable as `<program>`) and the plugin's manifest and skills folder as resources mapped to `plugins/<folder>/`, and adds both to the release's `--config` file after the model server's step, keeping what it added. Only the manifest and its declared skills folder are copied, never the plugin's sources. `tauri.conf.json` names none of it, like the model server (ADR-0070). The Windows installer empties `plugins/` and deletes every program of the installation folder named `jarvis-*.exe` before it copies the files (`NSIS_HOOK_PREINSTALL` in `src-tauri/windows/installer-hooks.nsh`): an update copies over the installed version and deletes none of its files, so a plugin folder that version shipped and this one does not would be read at the next start, and its program would stay beside Jarvis's. The uninstaller deletes the same programs (`NSIS_HOOK_PREUNINSTALL`), since Tauri's deletes the files of its own version only. Jarvis's program and each plugin's server are named `jarvis-…`, the model server is not (`installer-hooks.test.mjs` fails on one that is not). The deb package and the AppImage replace their files whole.
5. **What is built is checked.** After the build, `plugins-bundle.mjs check` lists the installer (7-Zip for NSIS, the AppImage's own `--appimage-extract`, `dpkg-deb -c` for the deb package) and fails when a shipped plugin's program is not beside the executable or its manifest is not under the resources' `plugins/<folder>/`. The release runs it after `tauri-action`, before the beta channel points at the new version; the CI of every pull request runs the same staging and check on the Windows NSIS installer and the Linux deb package it already builds, so a change that drops a plugin fails before any tag.

## Consequences

- `jarvis.files` may ship: what it writes can no longer reach the manifests or the programs. It stays off by default (`defaultEnabled = false`), turned on in « Fonctions ».
- On Linux the executable's folder is `usr/bin` of the AppImage's mount (read-only) or `/usr/bin` for the deb package: reading a file there through a plugin is refused too. A user who needs it reads it another way; Jarvis never needs it.
- **Licenses.** The shipped plugins are this repository's code (MIT) and embed no third-party binary: only Rust crates linked into the program, as in Jarvis's own executable, whose licenses `cargo deny` checks. No notice file is added for them. The license texts of the linked crates are shipped with none of Jarvis's programs, the executable included: a notice for the whole application (`cargo about` or similar) is a separate decision, proposed as a follow-up.
- The check after `tauri-action` runs once the files are uploaded: on the live channel the Release is still a draft, and on the beta channel the `beta` job, which moves the update channel, waits for it. A failed check leaves a prerelease with a broken installer, to be deleted by hand.
- The listing of an NSIS installer by 7-Zip may put a prefix such as `$INSTDIR\` before each file; the check finds it from the first program. Not seen on a real installer here: the first CI run of this change shows it.
- The recipe on a clean machine (JAR-270) gains: after installing, a plugin on by default answers (a web search, a reminder), and `jarvis.files` answers once turned on in « Fonctions ».

## Considered and rejected

- **Naming the plugins in `tauri.conf.json`**: every build, a developer's included, would need the plugins built in release first.
- **Copying the whole `plugins/<folder>/`**: it holds the sources and the tests.
- **Asking, rather than refusing, for the installation folder**: a « oui » obtained by a text the model read would let it change what runs without a card, the reason the data folder is refused (ADR-0028).
- **Checking only the configuration**: a check that reads what was asked never sees what was produced (rule « A check that reads `git diff` never sees a new file »).

## Sources

- [Tauri: embedding external binaries](https://v2.tauri.app/develop/sidecar/) and [additional files](https://v2.tauri.app/develop/resources/); `tauri-utils` 2.11.0, `resources.rs` (a map's file key goes to its exact target, a folder key keeps its tree) and `platform.rs` (`resource_dir`: beside the executable on Windows, `../lib/<productName>` on Linux).
- [tauri-action](https://github.com/tauri-apps/tauri-action): the `artifactPaths` output.
- ADR-0028, ADR-0054, ADR-0060, ADR-0063, ADR-0070.
