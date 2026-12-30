# ADR-0207: A plugin and a service are designated by their identifier

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-841
- Supersedes: the search aliases (`also`) of `KnownServer` in [ADR-0187](ADR-0187-known-services-in-the-adapter.md)

## Context

`plugins.enable` matched a plugin by its localized name or its id without `jarvis.`, ignoring case, and `connections.find` matched catalogue services through hand-written aliases (`google-mail`, `drive`, `hotmail`, …) beside their names. The model chose names rather than identifiers, and an alias hid a service's real name.

The developer decided on 30 December 2026 to remove the aliases and name matching without replacement and without a measure.

## Decision

1. **`plugins.enable` takes the plugin's id** (`jarvis.mail`), compared without case and around spaces. `plugins.list` and the off-plugins line of the system prompt give the ids; an unknown id gives the list of ids.
2. **No service alias exists.** `connections.find` takes a catalogue service's id (`gmail`, `google_calendar`, …) or one of its names, whatever the case and word separator, or an official service's name; the registry is still searched by exact name. An unknown identifier gives the known service identifiers.
3. **`connections.link` takes the catalogue id**; an account that cannot be linked, an unknown id among them, gives the list of the ids that can.
4. **What stays**: « officiel » still requires the registry entry and the exact domain ([ADR-0140](ADR-0140-mcp-server-search.md), [ADR-0187](ADR-0187-known-services-in-the-adapter.md)); the service search after text from outside stays refused; the Microsoft Graph object ids of `microsoft/aliases.rs` are arguments, not service names, and stay.

No tool, model call or request is added, and no permission is changed.

## Consequences

- A known loss: an alias such as « google-mail » is no longer recognized; « Gmail » or `gmail` is.
- A removed alias such as « drive » is now an unknown name: the registry is searched for it and may offer a third party's server, marked not official.
- An unknown service is answered with the known identifiers, but no second search runs in the same request: its result counts as text from outside, so the user asks again.
- The model can no longer turn on a plugin by its displayed name; it reads the id from the prompt or `plugins.list`.

## Rejected

- **Replacing the aliases or keeping them until measured**: the developer decided to remove them without replacement or measure (2026-12-30).

## Sources

- `crates/jarvis-core/src/plugins_tool.rs`, `crates/jarvis-core/src/plugins/relaunch.rs`, `crates/jarvis-core/src/connections/search.rs`, `crates/jarvis-core/src/connections_tool.rs`, `crates/jarvis-core/src/account_tool.rs`, `crates/jarvis-protocol/src/connection/known.rs`, `crates/jarvis-plugins/src/connection/known.rs`
