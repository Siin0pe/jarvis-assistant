# ADR-0238: Connections and accounts

## Decision

A connection is an MCP server you add, online (OAuth in the browser) or local. Known services are a data list in the adapter; the core names none. The model may search for a server and propose it, then resume the request once connected. A plugin declares the accounts it needs; the core signs in, keeps the long token and lends the plugin a short one at each call.

## Why

Services change faster than Jarvis: they are data and plugins, and one OAuth flow is safer than one per plugin.

## Safeguards

- Only your click adds a server or links an account.
- A local program is confirmed exactly as written in a system dialog (no invisible or reordering character), started without a shell, with a reduced environment.
- HTTPS and PKCE; the fewest rights, shown before the server is recorded.
- What a server says about itself is never believed.
- An address found by a search works for that turn only.
- « Official » requires the registry entry and the exact domain.
- A token is lent only to a team plugin, for the rights it declared; wider rights ask again.
- Secrets and local variable values stay in the system's vault.
- A client secret compiled into official builds is never in the public code or a published manifest.
