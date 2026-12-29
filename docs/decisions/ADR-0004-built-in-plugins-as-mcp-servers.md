# ADR-0004: Built-in plugins as MCP servers

- Status: Accepted, « No plugin is installed at runtime » amended by [ADR-0138](ADR-0138-team-plugins-installed-afterwards.md); a local MCP program added by the user is a connection ([ADR-0181](ADR-0181-local-mcp-server-over-stdio.md))
- Date: 2026-12-03
- Tickets: JAR-7, JAR-23 to JAR-34

## Context

Every capability of Jarvis (web search, files, Office, mail, agenda, writing, study) should be a separate module that can be enabled or disabled, without changing the core.

## Decision

- Each capability is a **plugin built into the Jarvis build**: one folder under `plugins/`, a manifest, its tests, added through a reviewed pull request.
- A plugin's engine side is an **MCP server** written in Rust with [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk), the official Rust MCP SDK, launched by the plugin host as a child process and reached over stdio.
- **No plugin is installed at runtime.** New plugins ship through the regular auto-update.
- Plugins are project code, reviewed and tested: no sandbox and no per-plugin rights enforcement. The manifest still declares the plugin's surfaces and rights, and the UI shows them (EF-11).

## Consequences

- No third-party code loaded on the fly: smaller attack surface, core and plugins always at consistent versions.
- A plugin crash does not stop the core or the other plugins (restarted three times, then disabled).
- Any new capability (launching apps, system settings…) is added as a new built-in plugin, never in the core.
- Plugin processes run with the user's rights. A separate process contains crashes, not actions: it is **not** a security boundary. Trust comes from code review only, and the Plugins screen must say so next to each plugin's declared rights (EF-11).
- Adding external MCP servers by configuration is an open point of the spec, not decided.

## Sources

- [MCP Rust SDK (rmcp)](https://github.com/modelcontextprotocol/rust-sdk): "The official Rust SDK for the Model Context Protocol".
- Project specification, §6.4.
