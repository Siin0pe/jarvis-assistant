# ADR-0067: Plugin popups: a closed list of typed surfaces, a closed privacy note

- Status: Abandoned (JAR-620): the popup surfaces, their protocol types and events, `popup.close`, `PrivacyNote` and `[[front.popups]]` are removed; the guarantee stays: a plugin injects no HTML into the HUD and writes no privacy promise in Jarvis's name.
- Date: 2026-12-09
- Ticket: JAR-169

## Context

The HUD has a frame for popups beside the orb (JAR-160) and one popup per mockup (JAR-161 to JAR-163: web search, screen look, changed file, e-mail template, Office changes). They read demo data. A plugin's manifest can declare widgets in four slots, and nothing opens a popup: the popups have neither data nor a trigger.

A popup shows what a plugin did, often with text taken from the web, a file or an e-mail (ADR-0030), and says what left the computer. A plugin that could send HTML, or write « nothing left your computer » itself, would let untrusted text speak with Jarvis's voice.

## Decision

- **Declared surfaces.** A manifest lists `[[front.popups]]` with an `id` (a slug, unique in the plugin) and a `surface` taken from a closed list of the protocol: `sources`, `screen_look`, `file_change`, `office_changes`. An unknown surface is refused with the manifest. A plugin shows only the surfaces it declares, and only while it runs.
- **Typed data.** What a popup shows is `PopupSurface`, a tagged enum (`kind`) with one struct per surface, `deny_unknown_fields`, text and numbers only, never HTML. The shapes are the ones the HUD already reads. Three differ from the HUD's, on purpose: the answer's parts and the template's parts are tagged by `kind` (the HUD had `{ text } | { cite }`), a diff line has the numbers it can have (a kept line two, a removed line the old one, an added line the new one), and a file change carries its `status`.
- **The core checks the data** (`PopupSurface::check`) before it publishes: texts and lists are bounded, a source's address is `http` or `https`, a citation names a source, a template uses only its fields, line numbers start at 1, a slide's render is a `data:` PNG, JPEG or WebP of at most 2 MiB, never an address to fetch, and a surface has at most four buttons.
- **Closed privacy note.** `PrivacyNote` (`analyzed_locally_not_saved`, `only_query_sent`, `nothing_sent`, `kept_undoable`) is what a plugin picks. The HUD owns the sentences in its texts module. A new note is a protocol change.
- **Events and command.** `popup.shown { popupId, pluginId, surface, privacy }` and `popup.closed { popupId }`, published with no turn, of scope `OwnCalls` for the widgets. The HUD closes a popup with `popup.close { popupId }`, which is idempotent and handled by the status board like `notice.dismiss`. The core keeps the open popups (64 at most) only to know whether a close applies.
- **Buttons are tools.** A surface lists its actions as `{ role, tool, arguments }`, the role from a closed list the HUD words (« Annuler la modification », « Ouvrir le fichier »). Pressing one is a `tool.run` of the plugin, announced and validated like any call: the popup grants no right.
- **Showing a popup** is `PluginHost::show_popup(plugin, declared id, surface, privacy)`, which checks the plugin, its state, the declaration, the surface and the data, then publishes. Each call is a new popup with a new id (UUID v7).
- **Fixtures.** One stream per surface in `jarvis-protocol` (`popup_sources`, `popup_screen_look`, `popup_file_change`, `popup_office_changes`), to replace the HUD's demo pages.

## Not decided here

- **How a plugin's server asks the core to show a popup** (a field of a tool's result, or a notification, as for notices). `show_popup` is the core's side; the first plugin that shows one chooses the channel.
- **Updating a popup** whose data changes (the screen look's answer arriving after the look). A popup is shown whole; a new `popup.shown` is a new popup. Update by id comes with the first surface that needs it.
- **Closing a plugin's popups when it stops or is disabled.** Their buttons then fail at `tool.run`; the user closes them.
- **The HUD reading `popup.shown`** instead of the demo pages, and the window above the orb for the reduced mode (JAR-136).

## Consequences

- `PROTOCOL_VERSION` is 30: JAR-36 (the `unavailable` update phase) took 29 first.
- A plugin cannot show a popup of a shape the protocol does not know, nor say what left the computer in its own words.
- A new surface is a change of the protocol, the HUD and the fixtures together.
