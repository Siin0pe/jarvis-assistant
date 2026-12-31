# ADR-0089: A plugin's window is its own page, in a sandboxed frame, that runs only its own tools

- Status: Proposed; the messages between the page and the HUD (« Its own tools », « Its own calls' events ») follow [ADR-0093](ADR-0093-function-window-contract.md); the icon of « A bar of icons » is amended by [ADR-0215](ADR-0215-plugin-icon-is-its-own-svg-file.md); the place a window opens at is amended (JAR-850)
- Date: 2026-12-13
- Ticket: JAR-362

## Context

The full screen's function chips opened the functions page of the settings, and no plugin could show anything of its own: the widgets of the specification (§6.4, « Front ») were declared and never mounted. A function such as the reminders has something to show and to act on (the reminders to come, one to add, one done or later), and only the plugin knows how to show it.

The HUD's own windows, the history and the settings, share one frame (`Frame.svelte`): a side navigation, a heading, the content, Escape and « Revenir à Jarvis » to go back.

## Decision

- **Declared in the manifest.** `[front.window]` has a `page`, an `.html` file in a folder of the plugin (`window/index.html`). That folder is the window's whole content; a page at the plugin's root is refused (`ManifestError::BadWindowPage`), so the manifest and the skills are never served.
- **A bar of icons.** The full screen's bar of functions holds one icon per plugin on, starting or restarting that declares a window, down the left side, across the top or down the right side as `CoreSettings::functionBar` says (« Général » in the settings, left by default). Each plugin names its icon in `[plugin] icon`, one of `PluginIcon`'s, which the HUD draws in its own stroke (`ui/FunctionIcon.svelte`), so a plugin brings no drawing; a window without an icon is refused (`ManifestError::WindowWithoutIcon`). A plugin without a window works by voice alone and has no icon in the bar.
- **Over the full screen.** A window opens over the full screen, in the cards' frame, in its place beside the core, which moves aside for it (`fullscreen/geometry.ts`): by the bar when it is on the left and the screen has room, else on the right; a window the user moved pushes nothing, and a waiting card hides the windows; its title bar moves it with the mouse and its handle with the arrow keys, always whole inside the full screen. Where the user leaves it is kept per function in the webview's storage (`function-window/place.ts`), not in `config.toml`: it is the HUD's matter, and a move raises no revision of the settings. Several windows can be open at once; a click brings one to the front (by `z-index`, never by moving its frame in the page, which would load the page again), and its icon, its cross or Escape closes it.
- **Served by the shell, with its own CSP.** The shell serves each declared page folder under the `jarvis-plugin` scheme (`http://jarvis-plugin.localhost/<plugin id>/<file>` on Windows, `jarvis-plugin://localhost/…` elsewhere), resolved inside the folder, a path that leaves it answered 404, every answer with the page's CSP: scripts, styles, images and fonts from its own folder, `connect-src 'none'`, no frame, no form. The HUD's CSP allows that scheme in `frame-src` only.
- **Sandboxed.** The HUD loads the page in an `iframe` with `sandbox="allow-scripts"`: an opaque origin, so the page reaches neither the HUD's page nor its IPC. It speaks to the HUD through `postMessage` alone, and the HUD reads only the messages of that frame.
- **Its own tools, nothing else.** The page sends `{ type: "tool.run", requestId, tool, arguments, label }`; the HUD refuses a tool its manifest does not list and sets the plugin's id itself (`function-window/host.ts`). The core's `tool.run` starts a turn (`UserInput::Action`) whose engine runs that one call, reviewed by the gate, announced and validated like any other, without the model (`agent/run/action.rs`), and fails the turn for a tool that is not a running tool of that plugin. The model's health does not hold it: no model is asked.
- **Its own calls' events.** The HUD forwards the page `tool.plan`, `tool.call`, `tool.progress` and `tool.result` of its plugin's calls, and `turn.ended` of the turns it started; nothing of the conversation. The page hears a turn's events after the answer to the `tool.run` that started it: the core starts the turn, then answers, so the HUD holds those events until the answer.
- **Jarvis's look.** At load and at each change of theme the HUD sends `{ type: "hello", api, lang, theme, colorScheme, style, fonts }` (`function-window/host.ts`, [ADR-0093](ADR-0093-function-window-contract.md)): the values of a fixed list of its tokens (colours, glow, type scale, spacing, shapes, motion); the frame's colour scheme; the sheet of the HUD's text, buttons, fields and lists (`function-window/kit.css`), which reads only those tokens; and the Saira files that sheet names, as bytes. The page sets the tokens and the scheme on its root, puts the sheet in a `<style>` and adds the fonts with `FontFace`, which fetches nothing, so its CSP stays `font-src 'self'` (`jarvis-window.js` does it for the page). A page in plain HTML (`button`, `.primary`, `.field`, `.list`, `.status`, `.panel`) looks like Jarvis, on the window's own ground: the page stays transparent.
- **The frame's colour scheme is the page's.** The frame inherits the HUD's `color-scheme`, and the page's root takes it from `hello`: when the two differ, the browser paints the page's canvas opaque in its own scheme (CSS Color Adjustment 1, `color-scheme`), a dark square on the window. The frame stays hidden until the page answers `{ type: "ready" }`, so it never shows with another scheme or without its look.
- **First window: the reminders.** `plugins/reminders/window/` lists the reminders from `reminders.list`'s text, adds one (`reminders.create`, its button or Enter: the frame allows no form), marks one done (`reminders.done`) and moves one an hour or a day after its next occurrence (`reminders.update`), lists them again when its change's turn ended, and says in the window a list it could not read or a change that did not succeed.

## Consequences

- `PROTOCOL_VERSION` is 40: `FrontSurface` has `window`, `PluginMeta` has `icon`, `CoreSettings` has `functionBar`.
- The model can move the bar too (`settings.set`, `functionBar`), as a setting it changes directly.
- Each action of a window is a turn of the conversation, kept in the history, and it interrupts a turn that runs, as a typed request does.
- The release stages a plugin's window folder with its manifest and checks it in the built installer (`plugins-bundle/plan.mjs`).
- The widgets of the four slots stay planned; a window is the way a plugin shows its own content.

## Not decided here

- A page that hears its plugin's calls made by voice and lists them again: it would need the end of turns it did not start.
