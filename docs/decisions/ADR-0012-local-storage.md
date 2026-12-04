# ADR-0012: Local storage

- Status: Accepted; the data folder and secrets on Linux and macOS added by [ADR-0014](ADR-0014-windows-linux-macos.md)
- Date: 2026-12-03
- Tickets: JAR-4, JAR-9, JAR-10

## Context

Jarvis keeps its configuration, conversation history, long-term memory and secrets on the user's machine (spec §6.6). The JAR-4 ticket and the spec differ on two points:

- the ticket puts the data in `%APPDATA%\Jarvis`, the roaming profile; the spec only asks for a configurable data folder;
- the ticket stores sessions, turns, memory and settings in SQLite; the spec stores one Markdown file per conversation plus an SQLite index, and the configuration in `config.toml`.

Microsoft says roaming app data "is no longer supported as of Windows 11", and that local app data is for "any information that needs to be preserved between app sessions and is not suitable for roaming app data". The data folder will also hold the models (about 13 GB, JAR-37) and the logs.

## Decision

- **Data folder**: `%LOCALAPPDATA%\Jarvis` (`FOLDERID_LocalAppData`, present on Windows 10 and 11). The `JARVIS_DATA_DIR` environment variable moves it, since the configuration cannot hold its own location. It is a protected folder (ADR-0007).
- **History and memory in SQLite** (`jarvis.db`): sessions, turns and memory items. SQLite is the single source of truth; there is no Markdown copy to keep in sync. A turn is stored as the JSON of the protocol's `Turn`, next to the columns used to sort and list, so the protocol type stays the one definition. An export to Markdown can come later.
- **Configuration in TOML**: `config.toml` (core settings, model profiles, active profile) and `permissions.toml`, parsed into the protocol types with unknown keys refused. Writes go to a temporary file then a rename, so a crash never leaves half a file.
- **Schema migrations** with `rusqlite_migration` (`PRAGMA user_version`). A released migration is never edited: a change appends a new one. The database runs in WAL mode with foreign keys on.
- **Secrets** in the Windows Credential Manager through `keyring-core` and `windows-native-keyring-store`, under the service `jarvis`. The store is passed in, not global, so tests use the `keyring-core` mock store.
- **One crate**, `jarvis-storage`, holds all of it. The core builds on it (`SessionManager` JAR-9, `MemoryStore` JAR-10) and holds no SQL.

## Consequences

- Deviates from the ticket (`%APPDATA%`, settings in SQLite) and from the spec (Markdown history). Both are recorded here.
- Every key of `config.toml` and `permissions.toml` is `camelCase` (`activeProfile`, `idleTimeoutMs`, `baseUrl`), as in the protocol types they are parsed into: one definition per type, one key style per file. `ModelProfile`, `PermissionRule` and the plugin manifest moved from `snake_case` to `camelCase` for this, which bumped `PROTOCOL_VERSION` to 2. The manifest's keys therefore differ from the spec's example: `defaultEnabled`, `readOnly` (also named `read_only` in ADR-0010), `confirmWhen`. No plugin existed yet, so nothing had to be migrated; `PLUGIN_API` stays `"1"`. `crates/jarvis-protocol/build.rs` fails the build on any `snake_case` field on the wire.
- `rusqlite` with the `bundled` feature compiles SQLite from source (3.54.1 in `rusqlite` 0.43): no system SQLite needed, at the cost of a C build in CI.
- `rusqlite::Connection` blocks: async callers wrap calls in `tokio::task::spawn_blocking`.
- History search is a `LIKE` on the first request (`SessionSummary::preview`). Full-text search (SQLite FTS5) can be added with a new migration when needed.

## Sources

- [Microsoft: store and retrieve app data](https://learn.microsoft.com/en-us/windows/apps/develop/data/store-and-retrieve-app-data): roaming no longer supported on Windows 11; local app data has no general size limit.
- [KNOWNFOLDERID](https://learn.microsoft.com/en-us/windows/win32/shell/knownfolderid): `FOLDERID_LocalAppData` is `%LOCALAPPDATA%`.
- [SQLite WAL](https://www.sqlite.org/wal.html): "readers do not block writers and a writer does not block readers".
- [rusqlite_migration](https://docs.rs/rusqlite_migration/latest/rusqlite_migration/): migrations tracked with `user_version`, `Migrations::validate()` in tests.
- [keyring-core](https://docs.rs/keyring-core/latest/keyring_core/) and [windows-native-keyring-store](https://docs.rs/windows-native-keyring-store/latest/).
- Project specification, §6.6.
