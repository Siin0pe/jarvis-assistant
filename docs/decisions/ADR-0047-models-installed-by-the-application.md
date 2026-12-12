# ADR-0047: The application installs the models it needs, reports it as `models.state`, and trusts a record of each checked file

- Status: Proposed
- Date: 2026-12-07
- Ticket: JAR-37 (blocks JAR-158)

## Context

`models.lock` and its checked, resumable download exist since JAR-82, for the benches and the CI (`jarvis-models fetch`). The application itself downloaded nothing: a first start found no model, and the voice failed with « not installed ». The spec says the models are downloaded apart from the application, from Hugging Face, in the background, with resume, « seulement si l'empreinte change », and that an update of Jarvis downloads no model it does not need (v1 §6.8, acceptance criteria; v2 §6.6, §6.8). The HUD's first start screen (JAR-158) needs, per model, the bytes received, the size and a state (waiting, downloading, ready, error), the whole with a time left estimated by the core, and a way to pause and resume.

The spec names no event or command for this. It routes the progress through `model.health { downloading }` (v2 §6.3, §6.8), but that state is the model server's, owned by the orchestrator (ADR-0013), and carries one file: it cannot list the listening and voice models, which are not the server's.

`Installer::install` hashes every file in place before trusting it. For the language model (about 13 GB, v1 §6.8) that would cost tens of seconds at every start.

## Decision

1. **`models.lock` says which models the application installs**: an optional `app` part per model, `listening`, `voice` (only with a `[models.voice]` table), `language` or `vision`. Today: Silero VAD v6, Nemotron 1.12 s, the wake word's two models and its classifier (`listening`), Pocket TTS French and English (`voice`). A model with no `app` is a bench's or a choice in the settings (Coqui VITS). The language model and its vision projector wait for the S1 spike (JAR-41), which chooses them; no address or digest is written before.
2. **A port, `ModelStore`** (`jarvis-protocol`): `needed()` lists the models with whether each is installed, `install(id, progress, cancel)` downloads one, reporting the bytes on disk and, apart, the bytes received from the network by this call, and returns `Stopped` at once when its token fires (an archive already downloaded is unpacked first). `jarvis-models` implements it (`ModelsFolder`, on `<data>/models/`, with JAR-82's timeouts: 30 s to connect, 60 s without a byte); it takes the models folder's lock only while one model installs, so `jarvis-models fetch` can still run between two.
3. **A core service, `ModelInstaller`**: at start it reads what is installed (`checking`), then downloads what is missing one model at a time, in the manifest's order (`running`), and ends `ready`, or `failed` when a model failed; the others go on, and a failed model is not tried again by itself (JAR-82). `models.pause` cancels the run under the lock that publishes, so nothing of it is reported after `paused`, and returns at once; `models.download` reports `running` at once, waits for the paused run to end (an archive unpacking; a pause meanwhile cancels the resume), then resumes from the bytes kept, or tries the failed models again, or reads the folder again when it could not be read. A model whose install ends after a pause (an archive unpacked) is reported `ready` all the same: it is a fact about the disk. A panic of the run is reported as `failed`.
4. **`models.state { install }`** carries the whole installation: each model's id, part, language, status (`waiting`, `downloading`, `ready`, `failed { failure }`: a `ModelFailure` kind, the reason going to the log since JAR-334), bytes on disk and size, the totals, and the time left at the speed of this run (the bytes the store says it received, over the run's time: neither a resume's bytes nor a file found on disk count, and a download that starts over counts what it receives again) for the models still waiting or downloading (a failed one is not tried again in the run). A change of state is sent at once, the bytes at most once per second (`PROGRESS_TICK`, the telemetry's tick, §6.7; proposed), so a lagging HUD finds few of them in the bus's 1,024 events. The bus keeps the last one for `status` (`CoreStatus.models`). `PROTOCOL_VERSION` goes to 17.
5. **A record of each checked file**: once a file's size and SHA-256 match the manifest, `.<name>.sha256` beside it holds the digest (written to a temporary file, flushed, renamed). `installed()` reads the records and the sizes, never the files: a start of Jarvis, or of an update, does not hash gigabytes, and a model is downloaded again only when its digest in `models.lock` changes. A file installed before the records existed is hashed once by the next install and recorded, without a download. `Installer::install` itself still hashes a file in place before trusting it, as before: it is the repair path, and only runs for a model `installed()` found missing. A record's temporary file has a known prefix (`.record-`), and one a crash left is removed by the next install of its model.

## Consequences

- A file damaged after it was checked, but of the same size, passes `installed()` until an install checks it again; its loader then fails and says which model. The trade is the spec's: no start hashes 13 GB.
- The HUD's first start screen has its events (`models.state`), its commands (`models.download`, `models.pause`) and a scripted stream (`first_start`) among the protocol's fixtures.
- Not in this decision, for later tickets: starting the voice again once its models are installed (today it starts with what is there, and a restart picks the rest up); the language model in `models.lock` and its link with the profiles, whose files `LlamaServerManager` reads from `<data>/models/` by bare name while the installer writes `<data>/models/<id>/` (JAR-41, then the light profile choice of JAR-158); the check of free disk space before a download.
- `model.health { downloading }` stays the model server's own state; the installation does not publish it.

## Sources

- Spec v1 §6.8 (« Modèles à part », acceptance criteria) and v2 §6.3, §6.6, §6.8, Linear documents « Jarvis — Cahier des charges technique et DCD » and « Jarvis — Cahier des charges v2 ».
- JAR-82 (the download, its timeouts and the absence of retry), JAR-158 (what the first start screen shows).
- [ADR-0012](ADR-0012-local-storage.md) (`<data>/models/`), [ADR-0013](ADR-0013-model-server-supervision.md) (`model.health`), [ADR-0027](ADR-0027-bounded-event-bus.md) (the bus's 1,024 events).
