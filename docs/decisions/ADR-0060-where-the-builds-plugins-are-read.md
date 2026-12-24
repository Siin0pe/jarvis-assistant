# ADR-0060: Where the application reads the build's plugins

- Status: Proposed, decisions 1 to 3 amended by [ADR-0138](ADR-0138-team-plugins-installed-afterwards.md)
- Date: 2026-12-08
- Tickets: JAR-175 (parent JAR-7)

## Context

Plugins are built into Jarvis ([ADR-0004](ADR-0004-built-in-plugins-as-mcp-servers.md)): the specification ships their programs as Tauri sidecars (§6.8) and has the `PluginHost` read `plugins.toml`, the list of the build's plugins, then the manifests (§6.4). A manifest is more than a description: its `tools` say which calls the permission gate confirms and which arguments are paths ([ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0053](ADR-0053-undescribed-tools-refused.md)). Whoever chooses the manifest chooses what runs without a card.

## Decision

1. **The list of the build's plugins is the folder the bundle ships**, not a separate `plugins.toml`: every folder of `plugins/` in the application's resources is one plugin, with its `jarvis-plugin.toml` and its skills. A second list could only disagree with it. This departs from the wording of §6.4.
2. **A server's program is a file of the folder of Jarvis's executable** (a sidecar), named by the manifest without any path. A program that is missing, or a link leading out of that folder, refuses the plugin.
3. **Only a development build** (`tauri::is_dev()`) reads another plugins' folder, from `JARVIS_PLUGINS_DIR`. A release never does: whatever starts Jarvis sets its environment.
4. **A plugin is refused whole** when its folder, manifest or a skill is unreadable, invalid, or resolves outside its own folder; two folders declaring one id are both refused. Jarvis starts without it and a notice names the folder.
5. **The user's choice** is one key per plugin under `[plugins]` of `config.toml`; a plugin it leaves out takes its manifest's `defaultEnabled` (proposed in JAR-7).

## Consequences

- Shipping a plugin is adding its folder to `bundle.resources` and its program to `bundle.externalBin`. No plugin ships yet, so neither is set.
- The test plugin `jarvis-echo` never ships; a development build reaches it through `JARVIS_PLUGINS_DIR`.
- The permission gate guards the data folder and the protected folders, **not** the installation folder: a tool allowed to write there could change a manifest read at the next start. To decide before a plugin that writes files ships.

## Sources

- Project specification §6.4 and §6.8.
- [Tauri: embedding external binaries](https://v2.tauri.app/develop/sidecar/), [embedding additional files](https://v2.tauri.app/develop/resources/).
