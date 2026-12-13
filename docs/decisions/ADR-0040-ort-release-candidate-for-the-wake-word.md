# ADR-0040: `ort` 2.0.0-rc.15, a release candidate, runs the openWakeWord models

- Status: Superseded by [ADR-0080](ADR-0080-wake-by-transcript.md)
- Date: 2026-12-06
- Ticket: JAR-90
- Makes an exception to: [ADR-0008](ADR-0008-dependency-version-policy.md) (stable releases only), for the `ort` and `ort-sys` crates only

## Context

openWakeWord runs three ONNX models in a row: the melspectrogram, the embedding and the wake word classifier. sherpa-onnx, which Jarvis links ([ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md)), runs only its own model families: its `KeywordSpotter` cannot load openWakeWord's models. Running an arbitrary ONNX model from Rust needs a binding to ONNX Runtime, and the Rust binding for it is `ort`, which has no usable stable release: every 1.x release and the 2.0.0 alphas are yanked, and only 2.0.0 release candidates are published. ADR-0008 forbids release candidates.

## Decision

- **`ort` and `ort-sys` at exactly `=2.0.0-rc.15`**, in the wake word adapter only, so that neither `jarvis-core` nor `jarvis-protocol` sees an `ort` type.
- **No other release candidate.** The exception covers `ort` and `ort-sys` and nothing else in the build.
- **Leaving the exception:** a stable `ort` 2.0.0, or a wake word that needs no arbitrary ONNX model.

## Consequences

- Jarvis wakes on its name read in the speech recognizer's transcript ([ADR-0080](ADR-0080-wake-by-transcript.md)): it runs no openWakeWord model and depends on neither `ort` nor `ort-sys`, so [ADR-0008](ADR-0008-dependency-version-policy.md) applies in full.

## Sources

- [`ort` on crates.io](https://crates.io/crates/ort): versions, yanked releases, `rust-version`, license.
- [`ort` 2.0.0-rc.15 release notes](https://github.com/pykeio/ort/releases/tag/v2.0.0-rc.15).
- [ADR-0008](ADR-0008-dependency-version-policy.md), [ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md).
