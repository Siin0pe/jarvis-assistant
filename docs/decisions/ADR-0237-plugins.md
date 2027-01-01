# ADR-0237: Plugins

## Decision

A capability is a plugin: a manifest and an MCP server in its own process, never code in the core. A plugin declares everything the core needs: texts, effect of each tool, card fields, accounts, icon, lines to show. The core offers common primitives only; one that serves a single named plugin is refused. A crashed plugin is restarted three times.

## Why

A new capability must cost its own folder, not changes in the core, the protocol and the HUD.

## Safeguards

- A plugin is a separate process, not a sandbox: trust comes from review.
- An inconsistent manifest, or one declaring something nothing reads, is refused whole.
- A tool the manifest does not describe never runs.
- A plugin never writes a privacy claim in Jarvis's name.
- A plugin you turned off comes back only with your yes on a card.
- No tool call carries your words.
- A plugin's text never reaches a log.
- A released build reads only its own plugin folder, and runs a server's program only from its installation, named without a path.
- A plugin never keeps the turn waiting on its question.
- Mail goes over TLS, its password stays in the vault, and nothing deletes mail.
- What prepares a draft or a template sends nothing.
- Closing a window asks, and never kills the program.
