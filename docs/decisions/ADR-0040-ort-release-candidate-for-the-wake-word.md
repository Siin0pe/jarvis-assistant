# ADR-0040: `ort` 2.0.0-rc.15, a release candidate, runs the openWakeWord models

- Status: Accepted (by the human, 2026-12-06)
- Date: 2026-12-06
- Ticket: JAR-90
- Makes an exception to: [ADR-0008](ADR-0008-dependency-version-policy.md) (stable releases only), for the `ort` and `ort-sys` crates only
- Supersedes: the bullet of [ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md) that left `ort` out

## Context

The human chose openWakeWord for the MVP on 2026-12-06, whatever it takes, with its model trained on CPU from the data of JAR-89. openWakeWord runs three ONNX models in a row: the melspectrogram, the embedding and the wake word classifier. sherpa-onnx, which Jarvis links already (ADR-0025), runs only its own model families: its `KeywordSpotter` cannot load openWakeWord's models. Running an arbitrary ONNX model from Rust therefore needs a binding to ONNX Runtime, and the Rust binding for it is `ort`.

`ort` has no stable release that can be used. Checked on crates.io on 2026-12-06:

- every 1.x release (1.15.4 to 1.16.3, 2023) is yanked, and so are the 2.0.0 alphas;
- since then only release candidates have been published, from 2.0.0-rc.10 (2025-06-01) to 2.0.0-rc.15 (2026-10-19);
- crates.io reports no stable version (`max_stable_version` is empty).

ADR-0008 forbids release candidates, and ADR-0025 left `ort` out for that reason. It also measured that `ort` 2.0.0-rc.15 with `load-dynamic` loads the `libonnxruntime.so` from sherpa-onnx 2.0.3's shared archive (ONNX Runtime 1.28.2) on the reference machine and runs openWakeWord's three models there, in the same process as the static sherpa-onnx.

rc.15 is not an early preview. Its release notes say it « fixes over 30 instances of undefined behavior and adds no new features », and that it is « highly recommended to upgrade to rc.15 as soon as possible, as multiple memory leaks/memory safety issues were fixed ». Its README targets ONNX Runtime 1.31.0. Its license is `MIT OR Apache-2.0`, and its `rust-version` is 1.92, which is Jarvis's MSRV.

## Decision

- **`ort` and `ort-sys` at exactly `=2.0.0-rc.15`.** The `=` matters: a caret requirement on a pre-release lets Cargo move to a later release candidate of 2.0.0 on its own, and ADR-0008 asks for deliberate upgrades.
- **One crate depends on it.** Only the wake word adapter, the crate that implements the core's wake word port, depends on `ort`. Neither `jarvis-core` nor `jarvis-protocol` sees an `ort` type, so leaving `ort` later changes one adapter.
- **No other release candidate.** The exception covers `ort` and `ort-sys` and nothing else in the build.
- **Leaving the exception:**
  - When `ort` 2.0.0 is released stable, a pull request moves to it (Renovate proposes it). A new ADR then records the end of the exception, and ADR-0008 applies again in full.
  - A later release candidate is taken only for a fix Jarvis needs, a memory safety fix in particular, and in its own pull request that records the reason.
  - If `ort` is abandoned, or a release candidate breaks the wake word, the wake word moves to the runtime Jarvis already links: sherpa-onnx's `KeywordSpotter`, the option ADR-0025 kept open. The trained data and the port stay.

## Consequences

- The wake word can run openWakeWord's models from Rust for the MVP.
- Jarvis carries a pre-release binding with a history of memory safety fixes: rc.15 alone fixed more than 30 cases of undefined behavior. The pinned version is checked again at each Renovate proposal.
- Two ONNX Runtimes may live in one process: the static one inside sherpa-onnx, and the one `ort` loads. ADR-0025 measured this on Linux. Its memory cost on Windows is not measured: there is no Windows machine.
- The CI check of ADR-0008 must allow these two crates and only these two. The ticket that adds the dependency writes that check.

## Sources

- [`ort` on crates.io](https://crates.io/crates/ort): versions, yanked releases, `rust-version`, license (API read 2026-12-06).
- [`ort` 2.0.0-rc.15 release notes](https://github.com/pykeio/ort/releases/tag/v2.0.0-rc.15) and [README at v2.0.0-rc.15](https://github.com/pykeio/ort/blob/v2.0.0-rc.15/README.md) (ONNX Runtime v1.31.0 badge).
- [Cargo: pre-release requirements](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#pre-releases): a requirement on a pre-release matches later pre-releases of the same version.
- [ADR-0008](ADR-0008-dependency-version-policy.md), [ADR-0025](ADR-0025-sherpa-onnx-static-libraries.md) (the `load-dynamic` measure), [ADR-0034](ADR-0034-voice-models.md) (the wake word left open).
