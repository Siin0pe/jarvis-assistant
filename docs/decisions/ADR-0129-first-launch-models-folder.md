# ADR-0129: The first launch asks where the models live before any download

- Status: Proposed
- Date: 2026-12-23
- Tickets: JAR-516, JAR-452
- Completes: [ADR-0128](ADR-0128-models-in-a-chosen-folder.md)
- Amends: [ADR-0072](ADR-0072-onboarding-journey.md) §5

## Context

ADR-0128 lets the models live outside the data folder, in `<chosen>/Jarvis/models`, with the `modelsFolder` key in `config.toml`. The first launch still downloads the listening and voice models at start and the language model once its model step is left, before the user has said where the heavy models should go. A fresh install therefore writes them to the system disk even when a second disk is available.

## Decision

1. **A folder step first.** `OnboardingStep::Folder` is the journey's first step and the other steps keep their order after it; `onboarding` still records the furthest step reached, so the folder step itself is never written. A first launch or a relaunch opens it; an existing journey opened at a later step keeps where it stopped.
2. **No download before it is left.** `policy::downloads_allowed` is false while the journey has not started or stands on the folder step; the selection lists no listening or voice model and the language model keeps waiting for its own model step (ADR-0072 §5). Leaving the folder step for the first time reads the folder and its free space again and is refused (`ModelsFolderRefused`, `disk_full`) while the disk has no room for the missing models of even the lightest model plus the reserve, the default folder included; the user frees some space or picks another folder, and tries again. Leaving the folder step for welcome publishes the state and tells the installer to check again; from there the listening and voice models download as ADR-0072 §5 says, and the language model still starts after the model step.
3. **The step shows the folder and its disk.** `OnboardingState.modelsFolder` carries the models folder in use, its disk's root, the free space of that disk, the bytes the active or proposed profile, listening with the recommended recognition model, and the voices still need there, computed from `models.lock` model by model (one the folder already holds counts for nothing), whether another folder may still be chosen, and whether a lighter model than the card's is proposed for lack of room (`lighterModel`); `None` until the core has read the folder. One list (`onboarding/room.rs`), from the card's model down to the lightest, gives all of it: the first the disk has room for is the one proposed (`machine.proposedProfile`) and counted, each model of the catalogue says whether the disk has room for it (`fitsDisk`), and leaving the model step checks the chosen one again, the disk read anew. Once the user has chosen a model, that one alone is counted. `Onboarding::refresh_models_folder` reads it through the `ModelsLocation` port (`jarvis-protocol`, implemented by the shell over `ConfigStore` and the file system), on the blocking pool.
4. **A new folder is checked and recorded alone.** `onboarding.models_folder { folder }` takes the folder the system's picker gave, on the folder step before the journey has left it. The adapter requires an existing directory, refuses a symlink, `..` or a folder inside Jarvis's data or installation folder, derives `<choice>/Jarvis/models` (or `<choice>/models` when the choice is already named `Jarvis`, or the choice itself when it is already a `Jarvis/models`, whose models are found again), checks that the disk has room for the models that folder does not hold yet, with the lightest model at least, plus `jarvis-models`' `RESERVE` before creating anything, creates it, checks that it is writable, and records it with `SettingsStore::save_models_folder` (or removes the key when the folder is the default `<data>/models/`). The refusal is a typed `ModelsFolderRefused` error (`invalid`, `own_folder`, `not_writable`, `disk_full`, `unavailable`); nothing else is moved and no model is copied. The shell exits through the application's exit request and relaunches after `run_return`, the core stopped and the logs flushed, so the next start resolves the chosen folder everywhere; a later choice after the journey left the step is refused with `onboarding_refused`.
5. **Moving an installed models folder stays JAR-515's.** Its verified copy, `modelsFolder.move|cancel` and settings row are unchanged; this decision only covers the first-launch choice before any model exists.

## Consequences

- A fresh install on a second disk writes no model on the system disk: the choice is recorded before the first byte and the restarted application builds the model store, voice and model server from it.
- Changing the folder at the first launch restarts Jarvis once; the folder step is shown again with the chosen folder and no download has started.
- Going back to the folder step after leaving it still shows the folder and its space, but no longer offers another one.
- ADR-0072 §5 is unchanged after the folder step; its listening and voice downloads start once the folder step is left instead of at the launch itself.

## Sources

- JAR-516, JAR-452 and its design note (2026-12-23), decision 2.
- [ADR-0005](ADR-0005-hud-svelte-vite.md), [ADR-0047](ADR-0047-models-installed-by-the-application.md), [ADR-0072](ADR-0072-onboarding-journey.md), [ADR-0128](ADR-0128-models-in-a-chosen-folder.md).
- `crates/jarvis-core/src/onboarding/policy.rs`, `crates/jarvis-shell/src-tauri/src/assembly/models_location.rs`.
