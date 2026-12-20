# ADR-0091: Each voice's sample is spoken by Jarvis's own voice engine when the release is built, and shipped in the HUD

- Status: Proposed
- Date: 2026-12-13
- Ticket: JAR-408

## Context

« Écouter un essai », in the first launch's « Langue et voix » step, and « Tester la voix », in the settings, ask the core to say a sentence with the chosen voice (`voice.test`). On a new installation the voices' models download with the others, after the step: the core cannot speak a voice whose model is not there, and the button would do nothing.

The voices are models of `models.lock` (`[models.voice]`): Kyutai's Pocket TTS with multiple predefined voices per language ([ADR-0042](ADR-0042-pocket-tts-voices.md); French: estelle, anna, marius, charles; English: azelma, eve, charles, marius). Their licenses allow sharing speech made with them, with attribution:

- Pocket TTS's weights: CC BY 4.0; estelle and marius voice states: CC0 (Kyutai's own recording and Unmute Voice Donation Project); azelma (VCTK p303), anna (VCTK p228), charles (VCTK p254) and eve (VCTK p361): CC BY 4.0.

## Decision

- **A sample per voice.** The voice test's sentence (`jarvis_protocol::voice_sample`, the one `voice.test` says) is spoken in its language with each voice of `models.lock`: one sentence per voice, French for the French voice, English for the English one. A voice reads one language.
- **Spoken by Jarvis's own engine when the release is built.** `jarvis-bench samples` loads each voice as Jarvis does (`jarvis-voice`'s `Voices`, warm-up included) from the folders `jarvis-models fetch` fills, each file checked against its size and SHA-256, and writes `<id>.wav`; a voice that cannot load or speak fails the run. `.github/workflows/voice-samples.yml` encodes them as Ogg Opus at 32 kbit/s (`opusenc`), a few kilobytes each, with `NOTICE.txt`, which names each voice and its license.
- **Shipped in the HUD.** The release calls that workflow once for both systems, stages its files in `crates/jarvis-shell/public/voice-samples/`, and checks after the build that the frontend the installer embeds holds every one. The files are never committed (`.gitignore`). A pull request that changes the voices, the engine or the command runs the workflow, and its artifact is there to listen to.
- **Played while a voice is not downloaded.** The HUD plays `/voice-samples/<id>.ogg` (`settings/voice-sample.ts`) when the chosen voice's model is not installed, and sends nothing to the core; once the model is installed, the test is the core's `voice.test`, the real synthesis. A HUD without the voice's sample (a development build) says the voice is not downloaded.
- **No recording of a person.** A sample is synthesized speech; the user's voice is never recorded for it.

## Consequences

- The release downloads the voices' models (about 490 MB with shared language weights reused by SHA-256 across sibling voices) and builds `jarvis-bench` and `jarvis-models` on a Linux runner, a few minutes before the systems' builds, which wait for it.
- The sample is the release's synthesis, not the user's machine's: the int8 or f32 weights Pocket TTS picks per processor ([ADR-0042](ADR-0042-pocket-tts-voices.md)) can make the user's voice differ slightly from its sample.
- `jarvis-bench` depends on `jarvis-models` (a tool on an adapter, marked to confirm in `check-crate-graph`).
- On Linux, WebKitGTK plays audio through GStreamer, and the AppImage takes the system's (Tauri's `bundleMediaFramework` is off): a system without GStreamer's Ogg and Opus plugins (`gst-plugins-base`) plays no sample, and the button says the voice is not downloaded.
- On Windows, WebView2 (Chromium) plays Ogg Opus itself.

## Sources

- Kyutai, `kyutai/pocket-tts-without-voice-cloning` (model card, license CC BY 4.0) and `kyutai/tts-voices` (README, licenses of the voice recordings).
- MDN, `HTMLMediaElement.play()`: the promise is rejected with `NotSupportedError` when no source can be played.
- Tauri, `AppImageConfig.bundleMediaFramework`: bundles GStreamer into the AppImage, off by default.
