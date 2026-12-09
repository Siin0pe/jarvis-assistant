# ADR-0071: The language model is installed at first start, one model per profile

- Status: Proposed
- Date: 2026-12-09
- Ticket: JAR-253
- Completes: [ADR-0047](ADR-0047-models-installed-by-the-application.md), [ADR-0013](ADR-0013-model-server-supervision.md)

## Context

The first start (JAR-158, ADR-0047) downloads the listening models and the voice, not the language model: ADR-0047 left the link to the profiles and the free-disk check for later. Two things were also wrong: `LlamaServerManager` read a profile's files from `<data>/models/` by bare name, while the installer writes `<data>/models/<id>/`; and nothing started the model server again once a download ended, so Jarvis stayed `down` until the next launch.

The human decided (2026-12-09) on a small catalogue, one model per GPU memory size (4, 8, 12, 16 and 32 GB). The research is in the Linear document « Catalogue des modèles de langage par taille de carte », attached to JAR-253. S1 (JAR-41) has not measured the picks yet.

## Decision

- **A profile names its files by `models.lock` id.** `ModelProfile` gains two optional fields, `modelId` and `mmprojId`. With an id, `LaunchSpec` reads the file from `<data>/models/<id>/`; the projector from its own id's folder, else from the model's. With no id the profile reads `<data>/models/` as before, for a file put by hand. An id is a plain folder name: `..` or a separator is refused. The protocol version does not change (additive, optional).
- **The catalogue is one profile per size**, `4gb`, `8gb`, `12gb`, `16gb`, `32gb` (`jarvis_models::catalogue`), each linked to a `language` entry and a `vision` entry of `models.lock`. A first start with no profile in `config.toml` uses the catalogue, with `8gb` active until the onboarding (JAR-255) lets the user choose. The default on a machine without onboarding should be the profile of the size detected, but nothing detects the video memory yet: `8gb` is a fixed middle size, not a detected one, and the detection (with its own ticket) replaces `DEFAULT_PROFILE`. The catalogue is not written to the file: a profile the user writes replaces it whole.
- **Only the selected profile's models are installed.** `SelectedModels` wraps the `ModelStore` and lists the language and vision entries the active profile names; the voice and the listening models pass untouched. The development tool `jarvis-models fetch` skips language and vision entries unless they are named, as the whole catalogue is about 80 GB.
- **A language model that becomes ready starts the server.** `ModelInstaller` tells a `ModelReady` hook when a language or vision item goes from downloading to ready; `ProfileManager` implements it and restarts the active profile's server when the id is one of its two and every id it names is ready. The orchestrator keeps owning the model's health (ADR-0013): the restart goes through the manager's usual switch, which publishes `model.health`. A model found installed at start restarts nothing. At assembly a profile whose file is not there yet is no longer an error when it names an id.
- **Free disk space is checked before a download.** `Installer` reads the free bytes of the disk that holds the models folder (`sysinfo`, feature `disk`: MIT, already in the lockfile, no new crate) and refuses a model that needs more than the free space less a 256 MiB reserve, with `ModelsError::NotEnoughSpace` and a message in gigabytes; `models.state` ends `failed` with it, and nothing was downloaded. A model's need is its files not in place, less the bytes a partial file already holds; an archive counts twice (downloaded, then unpacked). When no disk of the system holds the folder, the check is skipped with a warning (fail open: a wrong refusal is worse than a full-disk error that names the file).
- **The catalogue entries are to be confirmed by S1 (JAR-41).** `models.lock` holds the 4, 8, 12 and 16 GB picks (Qwen3.5-4B Q4_K_M, Qwen3.5-9B Q4_K_M and Q8_0, Qwen3.8-27B UD-Q3_K_XL) and Qwen4-35B-A3B Q4_K_M for 32 GB, each with its vision projector, all Apache-2.0. Every size and SHA-256 was read again from the Hugging Face tree API (`lfs.oid`) at the commit the address is pinned to, and equals the research document's. The Qwen4 pick is six days old and its Jinja template is « for backward compatibility only »; the 4 GB pick puts about 0.6 GiB on the CPU. The human confirmed on 2026-12-09 that the 16 GB default is Qwen3.8-27B UD-Q3_K_XL; its file name and SHA-256 are the research document's and were checked again on Hugging Face. The challenger, still to be measured by S1, is ISTA-DASLab's GSQ-RCO IQ3_XXS of Qwen4-35B-A3B: it is **not** in `models.lock`, because the research document gives no sourced entry for it (address, size, SHA-256); S1 adds it with its entry if it wins. S1 may change any of them: a pick changes by one entry and one line of the catalogue.

## Consequences

- On a fresh machine the first launch downloads the 8 GB profile's model and its projector with progress, and Jarvis answers with no manual step.
- Until the model is installed the server cannot start, so `model.health` is `down` and a spoken notice is given at the first start (as before this ADR). Showing `downloading` instead is a follow-up for the onboarding.
- Switching to another size installs nothing by itself: the selection and the download of its model belong to the onboarding (JAR-255).
- Licences of the models are not covered by `cargo deny`, which reads crates; each entry names its licence in `models.lock`, and a test requires Apache-2.0 for the catalogue's. There is no notices file for models yet; the research document is the record.
- A model that is downloaded stays in `<data>/models/<id>/` after a switch: removing it is not handled here.
