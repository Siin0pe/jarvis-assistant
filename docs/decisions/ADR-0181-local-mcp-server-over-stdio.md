# ADR-0181: A local MCP server is a program the user confirms and Jarvis runs over stdio

- Status: Proposed
- Date: 2026-12-28
- Ticket: JAR-765 (part of JAR-440)
- Amends [ADR-0004](ADR-0004-built-in-plugins-as-mcp-servers.md), [ADR-0102](ADR-0102-connections.md) and [ADR-0105](ADR-0105-connection-proposed-by-the-model.md)

## Context

ADR-0102 made a connection an MCP server online reached by its address. A user also runs MCP servers as programs on their computer (`npx`, a binary), which Jarvis must be able to add without turning every program into a plugin of the team ([ADR-0138](ADR-0138-team-plugins-installed-afterwards.md)). A program runs with the user's rights and its arguments stay visible, so adding one is the user's own act, never the model's.

## Decision

1. **A connection is online or local.** `Connection` carries `Online { url }` or `Local { command, args, env }`, where `env` holds the variable names only. Both kinds share the same tools, states, permissions and removal; `config.toml` keeps its shape for online connections (`name`, `url`, `publisher`). A local connection is never modified: it is removed and added again.
2. **Only `connection.add_local` adds a program**, with `{ name, command, args, env: [{ name, value }] }`. `connections.add` of the model still takes only a URL, and the model receives only the names of the connections the user recorded. A local connection with the same program and the same arguments is refused with `connection_exists`.
3. **The shell confirms the exact command.** Before anything is written, the core asks a `ConnectionConsent` port; the shell shows the command and its arguments in a native dialog. A refusal, or a host with no dialog, records nothing (`connection_not_confirmed`).
4. **All variable values go to the credential store**, keyed by connection and variable name (`ConnectionSecret`, `mcp:<id>/env/<name>`); `config.toml` keeps the names only. They are kept when the connection is disconnected and erased when it is removed, a failure to erase one being logged.
5. **Related writes.** Under the host's `changes` lock, where `connection_exists` is read, the vault is written before `config.toml`; if the second write fails, the values written are erased. The dialog is awaited before taking the lock.
6. **`jarvis-process` starts the program without a shell**, with the environment reduced to the variables the MCP TypeScript SDK inherits by default (`stdio.ts`) plus the variables the user gave. The host also adds the program's folder first to the child's `PATH`. The command is looked for in `PATH`, with `PATHEXT` on Windows, or at its path; not found is `command_not_found`. On Windows, an argument Rust refuses for a `.cmd` or `.bat` script is `argument_refused`.
7. **Restarts follow a plugin.** After an unexpected stop, a local server starts again at most three times, its count forgotten after ten minutes without a crash ([ADR-0013](ADR-0013-model-server-supervision.md), §6.4); otherwise it is `failed { lost }`. Removing the connection during a restart cancels the wait and the launch.
8. **Tools and bounds.** Its tools are `online_service` changes, asked by default with « Toujours » allowed, and their output is untrusted (ADR-0030). It gets neither notices nor elicitation. Start takes 30 s at most (`CONNECT_TIMEOUT`); command and arguments hold 2,048 bytes together, at most 32 variables, each value 1,280 characters; invisible and reordering characters are refused on the command and its arguments; arguments and the server's error output are never logged.

## Consequences

- `PROTOCOL_VERSION` is 85: `Connection` becomes a tagged union, `connection.add_local`, `connection_not_confirmed` and `command_not_found` are added. Version 86 adds `argument_refused`, so that the HUD tells it apart from a server that does not answer.
- The HUD form takes the program, one argument per line and the variables apart; it reads no line of shell. A local connection is changed by removing it and adding it again.
- The local servers the window offers by name are listed in the HUD (`settings/connect/programs.ts`), not in the core's catalogue ([ADR-0104](ADR-0104-connection-catalogue.md)): choosing one fills the form, with no package version pinned, so it is added by `connection.add_local` and its dialog, and the model reads none of them.
- `docs/architecture/plugins.md`, `docs/architecture/core.md` and `docs/rules/numbers.md` describe local connections.

## Sources

- MCP TypeScript SDK v1.x, `src/client/stdio.ts`, `DEFAULT_INHERITED_ENV_VARS`: <https://github.com/modelcontextprotocol/typescript-sdk/blob/v1.x/src/client/stdio.ts>
- Rust standard library, `std::process::Command` and its Windows batch-file arguments: <https://doc.rust-lang.org/std/process/struct.Command.html>
