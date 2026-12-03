# CI and distribution (JAR-3, JAR-35 to JAR-37)

## JAR-3 · CI on Windows

Checks to run on every pull request:

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`, `cargo test --doc`, `npm run check`, `npm run build`.
- Regenerate the TypeScript bindings and fail on `git diff --exit-code` ([ADR-0006](../decisions/ADR-0006-typescript-bindings-ts-rs.md)).
- Check the MSRV (1.92) and the Tauri crate/npm minor alignment ([ADR-0008](../decisions/ADR-0008-dependency-version-policy.md)).
- `cargo-deny` (advisories, licenses, bans, sources): the spec requires an open-source license review (ENF-09).
- Cache with `Swatinem/rust-cache`. `cargo-nextest` once tests grow; it does not run doctests, so keep `cargo test --doc`.
- ⚠️ sherpa-onnx downloads prebuilt libraries at build time (see [voice.md](voice.md)): cache them or set `SHERPA_ONNX_LIB_DIR`.

## JAR-35 to JAR-37 · Releases and updates

Sources: [Tauri updater](https://v2.tauri.app/plugin/updater/), [tauri-action](https://github.com/tauri-apps/tauri-action), [Tauri Windows signing](https://v2.tauri.app/distribute/sign/windows/).

- ✅ Updater keys through the `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` environment variables (`.env` files do not work). `bundle.createUpdaterArtifacts: true` makes the bundler produce updater artifacts.
- ✅ `tauri-action` uploads the updater JSON (`uploadUpdaterJson`, default `true`). `updaterJsonPreferNsis` defaults to `false`: set it to `true` to point the updater at the NSIS installer.
- ✅ The documented workflow grants `permissions: contents: write` to `GITHUB_TOKEN`.
- ✅ Windows code signing (Authenticode, what SmartScreen checks) is separate from the updater signature. Documented options: OV certificate; Azure Artifact Signing (formerly Trusted Signing) with `artifact-signing-cli` through `signCommand`; Azure Key Vault with `relic`; any tool through `signCommand`.
- ⚠️ "Since 2024, an EV Certificate no longer gives your app an immediate reputation with Microsoft SmartScreen."
- 🧪 Lead: unsigned early builds, then Azure Artifact Signing. Check its price and eligibility for an individual.
- 🧪 Beta channel through a second manifest (`latest-beta.json`): spec open point.
- 🧪 `models.lock` and background model downloads from Hugging Face with resume (JAR-37).
