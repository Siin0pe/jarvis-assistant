# ADR-0187: Move the connection catalogue and official services list from the core to `jarvis-plugins`

- Status: Proposed; the search aliases (`also`) of `KnownServer` are removed by [ADR-0207](ADR-0207-plugin-and-service-by-identifier.md)
- Date: 2026-12-29
- Tickets: JAR-724, JAR-793
- Supersedes (in part): point 1 of [ADR-0104](ADR-0104-connection-catalogue.md) ("The catalogue lives in the core") and point 4 of [ADR-0140](ADR-0140-mcp-server-search.md) ("« Officiel » comes from a list written in the core")

## Context

`jarvis-core` carried two provider tables: the six Google MCP servers offered by `connection.catalogue` (`connections/catalogue.rs`, [ADR-0104](ADR-0104-connection-catalogue.md)), along with their search aliases in `connections/search.rs`, and the eleven services whose official MCP registry entry and serving domain Jarvis verifies (`connections/official.rs`, [ADR-0140](ADR-0140-mcp-server-search.md)). The core should hold no provider-specific data (spec §5, principle 1; [ADR-0023](ADR-0023-core-without-system-access.md)), and Google's endpoints already had their OAuth configuration beside them in `jarvis-plugins` (`connection/google.rs`).

## Decision

1. **A protocol value, not a port.** `jarvis-protocol` defines `KnownServices { servers, official }`, `KnownServer { entry, before, also, suggestion, tools, ids, mailbox, linked_note }`, `KnownTool`, `KnownIds`, `ServiceIcon`, `ServiceLink` and `OfficialService { names, entry, domain }` (`connection/known.rs`, `connection/catalogue.rs`). The list is static data, passed as a value like skills ([ADR-0023](ADR-0023-core-without-system-access.md)), never serialized on the wire except through `CatalogueEntry` for the HUD (no `Serialize`, no `Deserialize`, no `Default` on `KnownServices`).
2. **Rules live with the data.** `KnownServices` provides `entries()`, `server(url)` (whole-URL match returning the `KnownServer`, keeping the permission gate's identity check strict), `service(id)`, `suggestion(url, tool)` (the request offered at rest, ADR-0167), `moved(connection)` (updating `/mcp/v1self` to `/mcp/v1` while leaving local connections untouched), and `official(service)`; `OfficialService::serves(host)` checks exact domain or subdomain matching. Search aliases (`"drive"`, `"google-mail"`, …) travel with each `KnownServer` in `also`.
3. **Required constructor parameter, one shared value.** `ConnectionHost::new`, `ServerSearch::new` and `PermissionGate::new` require `Arc<KnownServices>` so omitting it fails at compile time. `jarvis-shell` (`assembly.rs`) constructs one value from `jarvis_plugins::known_services()` and shares it between the three.
4. **Provider data lives in `jarvis-plugins`.** `jarvis-plugins` (`connection/known.rs`, `connection/known/tools.rs` and `connection/known/official.rs`) holds the six Google catalogue entries and the eleven official registry services, logging unreadable entries as before. Each entry declares its localized name, summary, example, link card texts and SVG icon; each service declares the words and reason of its tools, its id rule, whether it is a mailbox and what the model reads once linked. The core reads that declaration; a server outside the catalogue keeps the generic receipt and name rules. Its tests check that every catalogue entry has a matching origin in `google_servers()`, that every tool offered by a Google or Outlook service is described, and that `jarvis_protocol::mock::known_services()`, which the core's tests use, stays in step with them.

## Consequences

- `jarvis-core` no longer holds Google endpoints, search aliases, tool words, link cards or official registry service tables; `connections/catalogue.rs` and `connections/official.rs` are removed.
- `PROTOCOL_VERSION` is 97: `CatalogueEntry` carries its localized texts and `ServiceIcon`, `PermissionRequest.links` is the localized link-button label and `CatalogueId` is a text of the same stored value. No stored data migrates; offered order, endpoints, and host checks (`ServerSearch::catalogued`) are unchanged.
- Adding an official registry service touches only `crates/jarvis-plugins/src/connection/known/official.rs` (plus `jarvis-protocol`'s mock if a core test searches for it). Adding a catalogue service touches `jarvis-plugins`' `connection/known.rs` and `connection/known/tools.rs`, plus its test copy in the protocol mock; no production line of the core, protocol or HUD changes.
- `account_tool.rs`, `connections/policy.rs`, `connections/words.rs` and `permissions/connections_card.rs` remain in `jarvis-core` and read the service's declaration.

## Alternatives considered

- **Define a `ServiceCatalogue` trait port.** Unnecessary indirection and mock boilerplate for a fixed list of data ([ADR-0023](ADR-0023-core-without-system-access.md)).
- **Add catalogue methods to `McpConnector`.** Mixes connecting to a remote server with describing which services Jarvis knows.
- **Let `jarvis-core` depend on `jarvis-plugins`.** Forbidden by the crate dependency graph (`.github/scripts/check-crate-graph/graph.mjs`).

## Sources

- `crates/jarvis-protocol/src/connection/known.rs`, `crates/jarvis-protocol/src/connection/catalogue.rs`, `crates/jarvis-protocol/src/mock/known.rs`, `crates/jarvis-plugins/src/connection/known.rs`, `crates/jarvis-plugins/src/connection/known/tools.rs`, `crates/jarvis-plugins/src/connection/known/official.rs`, `crates/jarvis-core/src/connections.rs`, `crates/jarvis-core/src/connections/search.rs`, `crates/jarvis-core/src/connections/policy.rs`, `crates/jarvis-core/src/connections/words.rs`, `crates/jarvis-core/src/account_tool.rs`, `crates/jarvis-core/src/permissions/connections_card.rs`, `crates/jarvis-shell/src-tauri/src/assembly.rs`, `crates/jarvis-shell/src/lib/settings/ConnectionDialog.svelte`.
