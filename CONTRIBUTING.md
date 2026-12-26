# Contributing

## Before you start

Work is planned in Linear (team JAR), which is not public. From outside the team, open a [GitHub issue](https://github.com/Siin0pe/jarvis-assistant/issues) first and describe what you want to change. Issues are public: put no personal data in them.

Set up your machine with [docs/setup.md](docs/setup.md).

## Workflow

Trunk-based ([ADR-0009](docs/decisions/ADR-0009-trunk-based-development.md)):

1. Branch from an up-to-date `main`: `feat/…`, `fix/…`, `docs/…` or `chore/…` (`feat/jar-N` when there is a ticket). One change, one pull request.
2. Write commits as short [Conventional Commits](https://www.conventionalcommits.org/), with `Refs: JAR-N` or `Fixes: JAR-N` in the footer when there is a ticket.
3. Run `npm run ci`: it runs the checks in order, and the `pre-push` hook runs it on each push. [docs/setup.md](docs/setup.md#commands) says how to install the tools it needs.
4. Open a pull request to `main`. The CI must be green; the merge is a squash.

Everything published on GitHub is in English. The interface is in French; what Jarvis says, and a plugin's tool labels, summaries and notices, exist in French and English.

## Rules

[AGENTS.md](AGENTS.md) holds the rules for people as well as coding agents, and points to [docs/rules/](docs/rules/README.md) and to the `AGENTS.md` of each crate. In short:

- No check is skipped or weakened to make a change pass.
- Every fix comes with a test that fails without it.
- Read the [ADRs](docs/decisions/) of the part you touch. An accepted ADR is not edited: a new one supersedes it.

## Proposing a plugin

A plugin is an MCP server in its own folder under `plugins/`, run as a separate process. Open an issue first: what the plugin does, its tools, what each one reads or changes, and which ones must ask before they act.

Then read [plugins/AGENTS.md](plugins/AGENTS.md) and [plugins/README.md](plugins/README.md). A new folder is listed as shipped, offered or held back in [shipped.mjs](.github/scripts/plugins-bundle/shipped.mjs), and its tool labels, summaries and notices exist in English and in French.
