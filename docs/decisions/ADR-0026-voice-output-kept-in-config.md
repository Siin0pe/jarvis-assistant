# ADR-0026: The voice output is kept in `config.toml`, one key at a time

- Status: Accepted
- Date: 2026-12-05
- Tickets: JAR-102 (EF-14)
- Supersedes: in [ADR-0022](ADR-0022-composition-root.md), « the answers are not spoken (`voice_output` off) » (point 3, the voice)

## Context

EF-14 lets the user cut Jarvis's voice: the answers are then only shown. The `voice.output` command and the orchestrator's switch were built (JAR-16), but the choice was lost at each start: the composition root set `voice_output` to `false` whatever `config.toml` said, as ADR-0022 decided while the voice was a stand-in (`NoVoice`). JAR-102, decided on 5 December 2026, asks for the choice to be read at start and kept from one session to the next; `VoiceMode::Muted` stays « microphone off ».

Three findings of the review of the first version shaped the decision:

- with the setting read at start and `NoVoice` still the voice, every sentence of every answer asked `NoVoice` to speak and logged a warning;
- recording the choice held the orchestrator's lock across `tts.stop()` and the disk write, so cutting the voice could wait for a slow disk, beyond the 100 ms of §6.1;
- each record rewrote the whole `config.toml` from its parsed struct: the user's comments were lost, and every default the file left out was written into it for good, so a later version's default would never reach it. `profile.select` already did so.

## Decision

1. **Read at start**: the shell gives the orchestrator `voiceOutput` from `config.toml` (`true` by default, `CoreSettings`), with the voice stand-in or the real voice chain alike.
2. **Recorded at each change** through a `SettingsStore` port in `jarvis-protocol` (`save_voice_output`), beside `ProfileStore`. `jarvis-storage`'s `ConfigStore` (formerly `ConfigProfiles`) implements both behind one lock: two stores with their own locks would each read, change and write the whole file, and lose a change made at the same time.
3. **The change first, the record after**: the orchestrator applies the value, publishes `voice.output` and stops the voice at once, then records. Records run one at a time, each saving the value in use when it starts, so the file always ends on the value in use. A failed record keeps the change for the session, is logged, and shows a warning notice, not spoken when the voice was just cut.
4. **One key at a time**: a record edits only its key with `toml_edit` (`activeProfile`, `settings.voiceOutput`), keeping comments, layout and the keys the file leaves out. The whole file is still parsed as `Config` first: a file Jarvis could not start from is refused, never overwritten.
5. **A voice that refuses a sentence is not asked again in that turn**: the rest of the answer is only shown, with one warning. The next turn tries again. With `NoVoice`, a turn logs one warning instead of one per sentence.
6. **Voice back on speaks only what comes next**: a sentence shown while the voice was off is never read later.

## Consequences

- The voice chain (JAR-101) replaces `NoVoice` in `Jarvis::assemble` without touching the setting.
- Until then, with the default `voiceOutput = true`, each answer logs one warning that it cannot be spoken: honest, as ADR-0022 wants of a stand-in.
- `settings.update` (not built yet) records through the same `ConfigStore` and the same one-key edits.
- A new dependency, `toml_edit` (MIT or Apache-2.0, already in the lockfile through `proc-macro-crate`; Rust 1.85, under the 1.92 MSRV).

## Sources

- JAR-102 (Linear) and its decisions of 5 December 2026; the review of PR #62.
- Project specification EF-14 (voice off: text answers), §6.1 (speech stops within 100 ms), §6.6 (`config.toml`).
- [`toml_edit` 0.25 on docs.rs](https://docs.rs/toml_edit/0.25.21/toml_edit/): a format-preserving TOML editor, used by Cargo.
