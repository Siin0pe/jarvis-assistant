# ADR-0215: A plugin's icon is its own SVG file, shown as an image

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-823
- Amends: « A bar of icons » of [ADR-0089](ADR-0089-plugin-windows.md)

## Context

`[plugin] icon` named one of seven drawings held by the HUD. A new plugin with a drawing of its own needed a change of the protocol and of the interface, and three shipped plugins had none.

## Decision

- **The plugin ships its drawing.** `[plugin] icon` names an `.svg` file at the root of the plugin's folder; a path or another kind of file is refused (`ManifestError::BadIcon`). A window still requires an icon. Every shipped plugin has one.
- **Read once, bounded.** `jarvis-storage` reads the file with the manifest: inside the plugin's folder, UTF-8, at most 32 KiB (`ICON_MAX_BYTES`). Missing, larger or unreadable, the plugin is accepted without it. The text goes to the HUD in `PluginInfo::iconSvg`.
- **An image, never markup.** The HUD draws it from a `data:` URL only, where a browser runs no script, follows no link and loads nothing else. Its shape masks the current colour, so it follows the theme. No file, or one that does not load, gives a neutral icon (`ui/FunctionIcon.svelte`).

## Consequences

- A new plugin brings its icon in its folder; the protocol and the interface do not change.
- The drawing is one colour: its own colours are not shown.
- The HUD's CSP is unchanged (`img-src` already allows `data:`).
- The signed list's `icon` is the file's name, not the drawing: showing an offered plugin's icon before its installation is decided with the list's reader.
- The installers and the packages hold the file. `PROTOCOL_VERSION` is 103.

## Set aside

- Serving the file under `jarvis-plugin`: it would widen the HUD's CSP.
- Putting the SVG in the page: its scripts and links would act.

## Sources

- [SVG Integration, secure static mode](https://www.w3.org/TR/svg-integration/#secure-static-mode)
- [CSS Masking, `mask-image`](https://www.w3.org/TR/css-masking-1/#the-mask-image)
