# ADR-0064: A tool's label in each language, optional in the manifest

- Status: Proposed
- Date: 2026-12-09
- Ticket: JAR-238

## Context

The activity showed a tool's technical name (`settings.set`) when it had no summary, and the summaries of the manifests are in French only. A call needs a short description in Jarvis's language, French or English, English by default. The HUD guesses nothing: the words must come with the call.

## Decision

- A tool declares `label = { en = "…", fr = "…" }` in its manifest (`ToolPolicy::label`); the core's own tools declare theirs in the core.
- The permission gate copies it into `ToolCall::label`, refused calls included. Whatever a call came with is replaced.
- Both languages travel with the call, and the HUD picks the one of `CoreSettings::language`. A change of language renames the steps shown, and a recorded call keeps both.
- A label with a blank language is refused with the manifest. A tool with no label is accepted and warned about when its plugin starts: refusing it would reject manifests that were valid for plugin API `1`. A test requires a label from every tool of this repository.
- The activity shows the label, else the summary, else the tool's name. The permission card and the history keep the summary, which names what the step acts on.

## Consequences

- In the activity, a labelled step no longer shows its arguments ("Search the web", not what is searched).
- The summaries stay in French; wording them per language is not decided here ([ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) does).
- `PROTOCOL_VERSION` is 28.
