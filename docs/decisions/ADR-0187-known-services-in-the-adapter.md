# ADR-0187: Move the connection catalogue and official services list from the core to `jarvis-plugins`

- Status: Proposed
- Date: 2026-12-29
- Tickets: JAR-724
- Supersedes (in part): point 1 of [ADR-0104](ADR-0104-connection-catalogue.md) ("The catalogue lives in the core") and point 4 of [ADR-0140](ADR-0140-mcp-server-search.md) ("« Officiel » comes from a list written in the core")

## Context

`jarvis-core` carried two provider tables: the six Google MCP servers offered by `connection.catalogue` (`connections/catalogue.rs`, [ADR-0104](ADR-0104-connection-catalogue.md)), along with their search aliases in `connections/search.rs`, and the eleven services whose official MCP registry entry and serving domain Jarvis verifies (`connections/official.rs`, [ADR-0140](ADR-0140-mcp-server-search.md)). The core should hold no provider-specific data (spec §5, principle 1; [ADR-0023](ADR-0023-core-without-system-access.md)), and Google's endpoints already had their OAuth configuration beside them in `jarvis-plugins` (`connection/google.rs`).

## Decision

1. **A protocol value, not a port.** `jarvis-protocol` defines `KnownServices { servers, official }`, `KnownServer { entry, before, also, suggestion }` and `OfficialService { names, entry, domain }` (`connection/known.rs`). The list is static data, passed as a value like skills ([ADR-0023](ADR-0023-core-without-system-access.md)), never serialized on the wire (no `Serialize`, no `Deserialize`, no `Default`).
2. **Rules live with the data.** `KnownServices` provides `entries()`, `server(url)` (whole-URL match, keeping the permission gate's identity check strict), `suggestion(url, tool)` (the request offered at rest, ADR-0167), `moved(connection)` (updating `/mcp/v1self` to `/mcp/v1` while leaving local connections untouched), and `official(service)`; `OfficialService::serves(host)` checks exact domain or subdomain matching. Search aliases (`"drive"`, `"google-mail"`, …) travel with each `KnownServer` in `also`.
3. **Required constructor parameter, one shared value.** `ConnectionHost::new` and `ServerSearch::new` both require `Arc<KnownServices>` so omitting it fails at compile time. `jarvis-shell` (`assembly/connections.rs`) constructs one value from `jarvis_plugins::known_services()` and shares it between both.
4. **Provider data lives in `jarvis-plugins`.** `jarvis-plugins` (`connection/known.rs` and `connection/known/official.rs`) holds the six Google catalogue entries and the eleven official registry services, logging unreadable entries as before. Its tests check that every catalogue entry has a matching origin in `google_servers()` and that `jarvis_protocol::mock::known_services()`, which the core's tests use, stays in step with them.

## Consequences

- `jarvis-core` no longer holds Google endpoints, search aliases, or official registry service tables; `connections/catalogue.rs` and `connections/official.rs` are removed.
- Wire protocol (`PROTOCOL_VERSION` unchanged), stored data, offered order, endpoints, and host checks (`ServerSearch::catalogued`) are unchanged.
- Adding an official registry service touches only `crates/jarvis-plugins/src/connection/known/official.rs` (plus `jarvis-protocol`'s mock if a core test searches for it).
- `account_name`, `connections/policy.rs` and `connections/words.rs` remain in `jarvis-core` (out of scope here).

## Alternatives considered

- **Define a `ServiceCatalogue` trait port.** Unnecessary indirection and mock boilerplate for a fixed list of data ([ADR-0023](ADR-0023-core-without-system-access.md)).
- **Add catalogue methods to `McpConnector`.** Mixes connecting to a remote server with describing which services Jarvis knows.
- **Let `jarvis-core` depend on `jarvis-plugins`.** Forbidden by the crate dependency graph (`.github/scripts/check-crate-graph/graph.mjs`).

## Sources

- `crates/jarvis-protocol/src/connection/known.rs`, `crates/jarvis-protocol/src/mock/known.rs`, `crates/jarvis-plugins/src/connection/known.rs`, `crates/jarvis-plugins/src/connection/known/official.rs`, `crates/jarvis-core/src/connections.rs`, `crates/jarvis-core/src/connections/search.rs`, `crates/jarvis-shell/src-tauri/src/assembly/connections.rs`.
