# ADR-0157: Turning off a plugin asks no confirmation and notifies what else stopped

- Status: Proposed
- Date: 2026-12-26
- Ticket: JAR-610
- Supersedes: the « Fonctions » confirmation clause of [ADR-0095](ADR-0095-plugins-that-need-others.md) (« Off with what needs it »)

## Context

[ADR-0095](ADR-0095-plugins-that-need-others.md) made « Fonctions » ask for confirmation before sending `plugin.disable` whenever another running plugin required the one being turned off. Turning a plugin off loses no data and is undone from the same switches (turning a dependent plugin back on turns its requirements back on too), so the extra confirmation added interface state and copy without protecting against data loss.

## Decision

1. **« Fonctions » sends `plugin.disable` straight away**: the switch turns off without a confirmation block in the plugin card, and `alsoOff` and its copy are removed from the HUD.
2. **The core notifies what else stopped**: after `PluginHost::disable` finishes stopping and recording every plugin in `to_disable`, if at least one dependent plugin was running and stopped (`&id != plugin_id`), it publishes one `NoticeLevel::Info` notice with `Delivery::Shown` (not spoken, no action button) in the answers' language, naming only the stopped dependents from their manifests: « J'ai aussi désactivé <names>. » in French, « I also turned off <names>. » in English, joined with « et » / « and ».
3. **Nothing is published when no dependent was running**: turning off a plugin with no running dependent stays silent.
4. The rest of [ADR-0095](ADR-0095-plugins-that-need-others.md) holds (`[plugin] requires`, `plugin.enable`, « Active aussi : … », missing requirement and cycle refusals, installer check, tool order).

## Consequences

- Turning off a dependency takes one click; the existing `NoticeStack` over « Fonctions » (`Waiting.svelte`) shows what else was turned off until the user dismisses it.
- No protocol type, command or stored value changes.
- The notice carries no « Annuler » button: Jarvis notices carry no action button, and each stopped plugin is turned back on with its switch; turning a dependent back on turns on what it needs too, not the other dependents.
