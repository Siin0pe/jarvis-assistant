# ADR-0062: A manifest that names a turn hook is refused until something calls it

- Status: Abandoned (JAR-620): the `hooks` field, `HookTopic` and `HooksNotCalled` are removed; a manifest that declares `[engine].hooks` is refused with its section named (`ManifestError::RetiredSurface`).
- Date: 2026-12-08
- Ticket: JAR-207

## Context

The manifest accepted `hooks = ["turn.before", "turn.after"]` (spec §6.2, steps 2 and 7), and nothing in the core called them: such a plugin loaded and was never told of a turn. JAR-207 asks either to define how a hook reaches the plugin, or to refuse `hooks` when the manifest is validated. No plugin of the build uses a hook.

## Decision

A manifest whose `hooks` is not empty is refused (`ManifestError::HooksNotCalled`). The field and its two topics stay in the protocol, so that calling them later changes no manifest format.

The protocol of the hooks is decided with the first plugin that needs one: what it sends, what it gets back and how long it may take. What is already settled by the ticket holds then: `turn.before` context is read-only and treated as text from outside (ADR-0030), `turn.after` is told once per turn, and a slow or failing hook never holds up a turn.

## Consequences

- A plugin cannot rely on a hook that would silently do nothing.
- The delay a hook gets is not in the specification: it is to be chosen with that first plugin.
