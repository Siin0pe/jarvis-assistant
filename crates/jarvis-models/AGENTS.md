# AGENTS.md: crates/jarvis-models/

Rules for installed models: manifest, downloads, `models.lock`, catalogue; see [AGENTS.md](../../AGENTS.md), [docs/rules/](../../docs/rules/).

- **A `ready` phase speaks only for the models the installer listed**: language model and projector join later; download step and `onboarding.finish` wait for active profile's models to be `ready`, never the phase alone.
- **Re-read what a download changes when `models.state` changes**: a list read at mount goes stale; the voice step re-reads `voice.list` on voice state changes so a new voice is usable at once.
- **Read the network while the disk writes, and measure the disk with `fsync` before judging a download**: a bounded queue feeds a blocking hash-and-write thread; download time needs disk speed first.
- **Declare a new catalogue format's internal markup**: a model whose chat template differs from `crates/jarvis-core/src/model_markup.rs` adds its format there, or its tags escape call refusal and voice muting.
