# ADR-0051: The orb's menu is HTML, in the orb window

- Status: Proposed
- Date: 2026-12-08
- Tickets: JAR-188, JAR-460 (the voice cut and restored) (after JAR-186's tray icon, JAR-148's window that grows)
- Supplements: [ADR-0044](ADR-0044-hud-windows-per-system.md)'s windows and
  [ADR-0048](ADR-0048-tray-icon-per-system.md)'s menu, with the reduced window's own

## Context

The orb had no menu of its own on a right click. JAR-188 asks for
the tray icon's actions there: open the full screen, pause or resume listening,
stop the voice, open the settings, quit; with the keyboard too (the Menu key or
Shift+F10, arrows, Enter, Escape), ARIA `menu` and `menuitem` roles, and the focus
back on the orb when it closes. Each action goes through a protocol command, or the
same path the tray icon's « Quitter » takes, and the HUD decides nothing
([ADR-0005](ADR-0005-hud-svelte-vite.md)).

Two routes exist. Tauri's native menus (the ticket's `Menu::popup`, `Window::popup_menu` in
tauri 2.13) are shown from Rust, and a page reaches them through the `core:menu` JS API
(`Menu.popup`, `plugin:menu|popup`), granted per window in `capabilities/`. An HTML menu
is drawn by the orb's page, which already has the one command that reaches the core
(`command`), the feed and its window permissions.

## Decision

1. **The orb's menu is HTML**, in the orb's window (`src/lib/reduced/OrbMenu.svelte`,
   the choice in `reduced/orb_menu.ts`), not a native `Menu::popup`.
   - A native popup is popped from Rust, and no window event reports a right click:
     the page would have to reach the `core:menu` plugin API, whose `new`, `popup`
     and item resources add several permissions to the orb's capability for one
     menu, and whose items would have to come back to the page to send their
     command anyway. Rust could build the menu, but nothing tells it the orb was
     right-clicked without a new IPC path.
   - The HTML menu needs no permission for its keyboard handling (ENF-07); the
     roles, the roving focus, Enter, Escape and the focus back to the orb are the
     page's, and the tests drive them.
   - The orb's window grows to hold the menu and shrinks back, as it does
     for the card and the notices (`fit.ts`): the menu sits
     above the orb in `.content`, right-aligned, and the window's bottom right
     corner stays.
2. **The items are the tray icon's** (JAR-186) and Jarvis's voice, cut or restored
   (JAR-460), and each is a protocol command:
   - « Ouvrir Jarvis » and « Réglages » send `hud.show` (`fullscreen`,
     `settings`), which the core publishes as `ui.show`; the main window follows it
     and comes back according to the display settings
     ([ADR-0136](ADR-0136-display-settings.md)), as it does from the tray.
   - The listening item follows `listen.state`: `listen.pause` in a conversation,
     `listen.wake` while paused or at rest (« Reprendre l'écoute », « Écouter »), as
     the tray's item does.
   - « Arrêter la voix » sends `speech.stop`, which silences the answer without
     stopping the turn.
   - « Couper le son » and « Rétablir le son », which the tray's menu does not have,
     follow the core's `voice.output` and send it: the answers to come are written
     only, or read aloud again (EF-14), as with the full screen's button and the
     settings' switch. The item shows once the core said that value.
   - « Quitter Jarvis » calls Tauri's core `app.exit` (`@tauri-apps/api/app`'s
     `exit`), i.e. `AppHandle::exit(0)`, the path the tray's item runs: `run_return`
     returns, `run` stops the core and writes the last log lines. No Tauri app
     command is added; the orb's capability grants `core:app:allow-exit` for it.
3. **The orb's window may send those commands and no more**: `hud_windows::may_send`
   keeps a closed list (visibility, a notice, a card, `hud.show` of the full
   screen or the settings with no page, `listen.pause`, `listen.wake`, `speech.stop`,
   `voice.output`). Nothing that starts a turn, runs a
   tool or interrupts one is reachable from the reduced window.
4. **The keyboard opens and works the menu**: a right click (`contextmenu`), the Menu
   key or Shift+F10 while the orb has the focus; ArrowUp, ArrowDown, Home and End
   move the focus; Enter chooses; Escape or Tab closes; a press outside closes it,
   and so does the window losing the focus (a press on the desktop never reaches the
   page); the focus comes back to the orb. The webview's own context menu never shows.

## Consequences

- The menu is the HUD's, in French from `src/lib/texts.ts`, and its colors and
  contrast are the HUD's tokens; reduced motion drops its entrance.
- The menu's commands reach the core as the tray's do, so a view opened from the orb
  and one asked aloud cannot drift apart.
- `core:app:allow-exit` is the one new permission. On Linux and macOS the call is
  the same `AppHandle::exit`; the platform differences are the tray icon's
  (ADR-0048) and the windows' (ADR-0044), not this menu's.
- A quit from the orb cannot be undone by the core: `AppHandle::exit` asks no window
  to close, as the tray's item.

## Sources

- Tauri 2.13 `src/app/plugin.rs` (`exit` calls `AppHandle::exit`),
  `permissions/app/autogenerated/reference.md` (`core:app:allow-exit`),
  `src/menu/mod.rs` (`run_item_main_thread!` waits for the main thread) and
  `src/tray/mod.rs` (`on_menu_event` is global to the application).
- WAI-ARIA Authoring Practices, « Menu Button » and « Context Menu »:
  <https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/>,
  <https://www.w3.org/WAI/ARIA/apg/patterns/menubar/> (roving focus, Enter,
  Escape, focus returned to the trigger).
- ENF-07 (accessibility), §6.5 (motion), ADR-0005 (the HUD displays).
