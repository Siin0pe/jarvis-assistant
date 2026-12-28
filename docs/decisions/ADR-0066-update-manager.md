# ADR-0066: Jarvis updates itself from GitHub Releases, through a port and a core service

- Status: Proposed
- Date: 2026-12-09
- Ticket: JAR-36 (JAR-35 builds the releases, JAR-251 holds the signing key)

## Context

The spec (§6.8, EF-17) asks for an update that is downloaded in the background, verified, and installed with no loss of settings or history, and lists a `jarvis-update` crate. Jarvis takes the approach Tauri already supports: GitHub Releases and a static `latest.json`, read by `tauri-plugin-updater`, with no server to run. `docs/architecture.md` left open where `UpdateManager` lives.

## Decision

- **No `jarvis-update` crate.** The same split as the models' installation (ADR-0047):
  - the port `Updater` (`check`, `download(progress, cancel)`, `install`, `restart`) in `jarvis-protocol`, with the `UpdateNotes` port (the notes a version leaves for its first start);
  - its adapter in `jarvis-shell` (`updates.rs`), the only code that touches `tauri-plugin-updater`, which needs the Tauri application;
  - the service `UpdateManager` in `jarvis-core`: when to check, when to install, what to publish, what the HUD may ask.
- **Approach.** The endpoint is `https://github.com/Siin0pe/jarvis-assistant/releases/latest/download/latest.json`. It only sees published Releases that are not pre-releases, so a draft is never installed. A rollback is a later version that fixes the previous one: the updater never goes down (`allowDowngrades` is off). The beta channel is deferred: a second file, `latest-beta.json`, joined to a fixed `beta` Release and chosen by a setting, will not break this address.
- **A failed address is never « up to date ».** Each failure is logged. With no version found, the check is `failed` when the channel's own address failed, or when a fallback failed otherwise than by publishing nothing: a beta build with no stable release stays up to date. The limit: `tauri-plugin-updater` 2.14.1 answers `ReleaseNotFound` to any HTTP error status and does not give the status, so a fallback that answers 503 or 429 is logged but reads as nothing published.
- **When.**
  - A check at start, then every 6 hours, while `autoUpdateCheck` is on (the setting is read at each tick). `update.check` checks at once whatever the setting says.
  - A version found is downloaded in the background and its signature verified; `update.state` carries the progress at most once a second. A signature that does not match the key is `failed`, nothing is kept, and the next check starts again.
  - It is installed when Jarvis quits (after the sessions, the memory and the settings are written, with no restart: it runs at the next launch), or when the user sends `update.install`. The second case waits for the running turn to end: the manager runs between two turns (`Turns::between_turns`), so no turn is cut. Meanwhile the orchestrator marks the place of the running turn as installing, without holding its lock (JAR-559): a new request is refused and said so, and an interrupt or the end of Jarvis answers at once. The end of Jarvis waits for an install under way, and `Updater::restart` is apart from `Updater::install` so that this wait never includes the restart. The sessions, the memory and the settings are written first.
  - The notes of the version downloaded are kept in `<data>/update-notes.json`; the first start of that version publishes `installed` with them, once.
- **Windows.** `installMode` is `passive` (the plugin's default, set in `tauri.conf.json`): a small progress window, no click. The installer closes Jarvis itself, which is a limit documented by Tauri.
- **The key.** The public key of the update signature is not in the repository. The release workflow injects it (`plugins.updater.pubkey`, from the repository variable `TAURI_UPDATER_PUBKEY`, JAR-35). A build without it registers no plugin, because the plugin refuses to start without a key, and `update.state` says `unavailable` with the reason: not a failure, never retried. `bundle.createUpdaterArtifacts` is not in `tauri.conf.json` either: the CI's Tauri builds have no signing key, and the release workflow sets it.
- **Protocol.** `update.state` gains the `unavailable` phase (protocol version 29). `update.check`, `update.install` and `autoUpdateCheck` already existed.
- **Rust.** `tauri-plugin-updater` 2.14.1 needs Rust 1.90: the workspace's 1.92 stays.

## Consequences

- The only network access of the update is the endpoint and the file it names, once at start and every 6 hours, as the spec's principle 5 allows.
- Nothing is downloaded for the models: `models.lock` already proves each one installed, so an update of the application downloads none of them (ADR-0047).
- A package the key does not sign is never installed, but the endpoint's JSON is not itself signed: whoever could serve it could pair a newer version number with an older signed package. The plugin offers `requireSignedVersion` for that, which needs releases signed by a Tauri CLI that records the version; it is a follow-up for the release workflow (JAR-35), not turned on here.
- The recette from 0.1.0 to 0.1.1 needs the signing key (JAR-251) and two published releases: it is not done here.
- The HUD's Updates section (JAR-251's key, and the HUD's own ticket) reads `update.state` and sends the two commands; none is built here.

## Considered and rejected

- **A `jarvis-update` crate.** It would hold one service and a port, and depend on Tauri for the adapter: the models' split is smaller and already known.
- **A dynamic update server.** A server to run and secure, against « local, sans serveur ».
- **Installing at once when the download ends.** The installer may close the application: only the user's request or a quit may do that.
- **Installing by checking that no turn runs, then installing.** A turn can start between the check and the install; the orchestrator marks the install under the lock that starts a turn instead.
- **Holding that lock for the whole install.** A request or a « stop » then waited without a word, and a request was lost at the restart (JAR-559).
