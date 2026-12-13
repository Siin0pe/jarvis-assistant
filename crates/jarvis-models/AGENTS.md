# AGENTS.md: crates/jarvis-models/

Rules for work on the models installed by the application: manifest, downloads and `models.lock`. The root [AGENTS.md](../../AGENTS.md) and the theme files of [docs/rules/](../../docs/rules/README.md) apply as well.

- **A `ready` phase speaks only for the models the installer listed**: the language model and its projector join the list when the journey wants them, so a phase can read `ready` while they are not listed yet. The download step and `onboarding.finish` wait for the active profile's models to be listed `ready`, never for the phase alone.
- **Re-read what a download changes when `models.state` changes**: a list read when a step mounts goes stale as downloads end; the journey's voice step reads `voice.list` again when a voice's state changes, so a voice just downloaded can be chosen and tested at once.
- **Read the network while the disk writes, and measure the disk with `fsync` before judging a download**: the body goes through a bounded queue to a blocking thread that hashes and writes it; a download's time says nothing until the disk's own speed is known.
