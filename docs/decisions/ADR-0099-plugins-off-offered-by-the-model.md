# ADR-0099: The model knows the plugins that are off and offers one, which the user turns on from a card

- Status: Proposed; point 4 amended 2026-12-20 (JAR-415): the newly enabled plugin's tools join the same turn; the order of point 1 superseded by [ADR-0226](ADR-0226-general-rules-only-in-the-prompt.md)
- Date: 2026-12-14
- Ticket: JAR-418, JAR-415

## Context

The plugins that write (Fichiers, Bureautique, Rédaction, Révisions) start off (`defaultEnabled = false`): they change the user's files or type into other applications. A plugin that is off gives the model no tool and no line of its prompt, so to « mets-le dans un fichier » the model answers that it cannot, and invents what it can do instead.

[ADR-0061](ADR-0061-plugins-restarted-by-voice.md) lets `plugins.enable` restart a plugin given up, never one the user left off: the model never widens its own rights. A setting changed by the model goes through the permission gate, and a sensitive one is asked on a card whatever the tool's permission ([ADR-0055](ADR-0055-listening-settings-asked.md)).

## Decision

1. **The system prompt names the plugins that are off**, one line each (its name and its manifest's description), after a line that tells the model never to say it cannot when one of them serves the request, and to call `plugins.enable` with its name. The lines are there only while `plugins.enable` is offered. A plugin given up is listed too: `plugins.enable` restarts it.
2. **`plugins.enable` turns on a plugin the user left off, only on the user's « oui » on a card.** The loop tells the gate which `plugins.enable` of a plan names a plugin that is off (`PlanFacts::plugins_off`); the gate asks each of them on a card whatever the tool's permission, as a sensitive setting (`PermissionReason::SensitiveSetting`), worded « Activer la fonction Fichiers », with no « always ». The host turns such a plugin on only when the call comes back asked and allowed (`Decision::Ask`), so a call the gate did not ask leaves it off.
3. **A plugin given up is restarted as ADR-0061 says**, with no card unless the turn read text from outside or the user set `plugins.enable` to « Demander » ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)).
4. **The plugin's tools join the same turn (JAR-415)**: `plugins.enable` waits (via a `Notify` on state changes, bounded by `PLUGIN_ENABLE_WAIT`, 20 s — strictly shorter than `TOOL_TIMEOUT`'s 30 s) until the enabled plugin and any plugins it requires reach `Running` and register their tools, then returns that the tools are available. The agent loop refreshes the turn's offered tools (`run/tools.rs`, keeping call numbering monotonic and any already-loaded deferred connection tools) so the model continues the user's request immediately without making them repeat it. If the plugin has not finished starting within the limit, it falls back to telling the model the tools come with the next request; if the plugin or a required dependency fails to start, it returns the error.

## Consequences

- To « crée-moi un fichier » with Fichiers off, the user sees a card, says « oui », and Jarvis writes the file in the same turn without asking them to repeat the request.
- Point 2 of ADR-0061 holds for a call with no « oui »: the model still never turns a plugin on alone.
- The prompt grows by about 25 tokens per plugin that is off: the five plugins shipped off take the longest system prompt near its 2,000 tokens (spec §6.2).
- The line in the prompt is not yet measured on the tools bench against Qwen3.5-9B without thinking (`crates/jarvis-core/AGENTS.md`).
- No plugin writes a PDF or a new Word document: a request for one finds no plugin to offer.
