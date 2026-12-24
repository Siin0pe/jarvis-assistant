# ADR-0143: One x86 build ships, and the voice speaks in f32 there

- Status: Accepted
- Date: 2026-12-24
- Tickets: JAR-611

## Context

[ADR-0042](ADR-0042-pocket-tts-voices.md), point 4, left room for a second release built for `x86-64-v3`, whose Pocket TTS int8 kernels are compiled in. Jarvis looked for it beside its own program at each launch and handed over to it. The release never builds that second program, so the search found nothing.

## Decision

- One x86 build ships, the default `x86-64` one, and the voice speaks in f32 there. This supersedes the last paragraph of point 4 of ADR-0042; the rest of ADR-0042 stands.
- Jarvis no longer looks for a second program at launch, and the system's start entry names the program that runs.
- The int8 rule stays: int8 only where the build is compiled with AVX2 and the processor has AVX2 and FMA, which xn's kernels use.

## Consequences

An x86 processor with AVX2 speaks in f32 in the released application, as it did without the second program. Shipping that program one day takes the launch's choice back from git at commit `9e2ca7d0`: `launch.rs` and `launch/` in `crates/jarvis-shell/src-tauri/src/`, `mod launch`, the call to `launch::relaunch_if_faster` and its warning in `lib.rs`, the start entry's use of them in `autostart/system.rs`, and `CpuFeatures::rest_of_v3` (with its detection) and `CpuFeatures::runs_avx2_build` in `crates/jarvis-voice/src/kernels.rs`, which requires every `x86-64-v3` feature, not AVX2 and FMA alone.

## Sources

- [ADR-0042](ADR-0042-pocket-tts-voices.md), point 4.
- JAR-611: the audit of 2026-12-24, accepted by the maintainer.
