# AGENTS.md: crates/jarvis-models/

Rules for work on the models installed by the application: manifest, downloads and `models.lock`. The root [AGENTS.md](../../AGENTS.md) and the theme files of [docs/rules/](../../docs/rules/README.md) apply as well. A rule is added here in the same change that fixes the mistake ([how](../../docs/rules/README.md#adding-a-rule)).

- **A `ready` phase speaks only for the models the installer listed**: the language model and its projector join the list once the journey wants them, so the download step and `onboarding.finish` wait for those of the active profile to be listed `ready`, never for the phase alone; after the small models alone the phase was `ready` while the big one was not yet listed (JAR-263).
- **Re-read what a download changes when `models.state` changes**: the journey's voice step read `voice.list` once, so a voice that finished downloading stayed « À télécharger » and could not be chosen or tested until the step was left and mounted again; it reads the list again when a voice's state changes (JAR-266).
- **Read the network while the disk writes, and measure the disk with `fsync` before judging a download**: the body goes through a bounded queue to a blocking thread that hashes and writes it; a download's time says nothing until the disk's own speed is known.
