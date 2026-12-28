# ADR-0048: An icon in the notification area, and what each system lets it do

- Status: Proposed
- Date: 2026-12-07
- Ticket: JAR-186 (blocks JAR-187, JAR-188, JAR-189)
- Supplements: [ADR-0014](ADR-0014-windows-linux-macos.md)'s state of the port, and
  [ADR-0044](ADR-0044-hud-windows-per-system.md)'s windows, with the tray icon

## Context

Once its window was closed or hidden, Jarvis offered no way back (seen on a Windows
computer). JAR-186 asks for an icon in the notification area: a left click opens the main window, the
right click's menu opens it, reduces Jarvis to the orb, pauses or resumes listening, opens the
settings and quits. Tauri 2 has a tray (`tauri::tray`, feature `tray-icon`, crate `tray-icon`
0.27 under tauri 2.13), implemented differently per system. The HUD only displays and acts through
commands (ADR-0005), and the shell holds no business logic.

## Decision

1. **The shell builds the icon and its menu from Rust**, in `setup` (`jarvis-shell/src/tray.rs`),
   with the bundle's icon (`default_window_icon`) and a tooltip that says whether Jarvis listens
   (« Jarvis · à l'écoute », « écoute en pause », « en veille »). No JavaScript API is used, so no
   window's capability grants anything for it: the tray's permissions (`core:tray:*`,
   `core:menu:*`) are for a page that builds a tray, and stay out of `capabilities/`.
2. **Every item is a protocol command**, never a window moved by the shell:
   - « Ouvrir Jarvis », « Mode orbe » and « Réglages » send the new command `hud.show` with a
     `screen` (`fullscreen`, `orb`, `settings`, `history`) and a `page` for the settings only.
     Flat fields, not a `HudView`: the unit variants of an internally tagged enum take any field
     (AGENTS.md), and a plugin's widget is not a screen to open from here. The core publishes it
     as `ui.show`, which the
     HUD already follows for « Jarvis, plein écran » (JAR-136): the main window comes back
     according to the display settings ([ADR-0136](ADR-0136-display-settings.md)), or the HUD
     reduces itself to the orb. During the first launch, which a `ui.show`
     never leaves (JAR-158), the full screen asked still brings the main window back on it.
     `PROTOCOL_VERSION` goes to 19.
   - The listening item sends `listen.pause` while a conversation listens (« Mettre l'écoute en
     pause »), and `listen.wake` while it is paused (« Reprendre l'écoute ») or at rest
     (« Écouter »): at rest a pause changes nothing (`ListenController::pause`). Its words follow
     the core's `listen.state`, read again from `status` after a lag on the bus; the state it
     chooses by changes on the main thread with its words, where a click runs, so its choice
     always does what its words said.
   - The commands go through a bounded, ordered queue built as the shortcuts' presses' is
     (`shortcuts::to_core`, 1,024, named `tray` in its logs), since a menu event runs on the main
     thread, which must not wait.
3. **« Quitter Jarvis » ends the application** (`AppHandle::exit(0)`): `run_return` returns, `run`
   stops the core (`Jarvis::stop`), then drops the log guard, so the last lines are written
   (AGENTS.md, « Tauri's `run` never returns »).
4. **A missing tray never stops Jarvis**: a failure is logged and Jarvis runs without its icon.

### Per system

| | Windows | Linux | macOS |
|---|---|---|---|
| Icon | `Shell_NotifyIcon` | AppIndicator (`libayatana-appindicator3`, loaded at run time) | `NSStatusItem`, in the menu bar |
| Left click opens the window | yes (`Click`, button up) | **no**: an AppIndicator reports no click, any click opens the menu, so « Ouvrir Jarvis » is the way back | yes; `show_menu_on_left_click(false)` keeps the menu for the right click |
| Tooltip | yes | **no** (AppIndicator has none) | yes |
| Always in view | **the user decides**: Windows hides a new icon in the overflow, and only the user can promote it (Settings, Taskbar, « Other system tray icons »); no API lets an application do it | depends on the desktop: GNOME shows AppIndicators only with its AppIndicator extension | always shown in the menu bar, unless the bar is full |

- On Linux, `libappindicator-sys` 0.10 panics when neither `libayatana-appindicator3.so.1` nor
  `libappindicator3.so.1` loads. The shell catches that panic around the icon's construction, logs
  it, and runs without the icon. Tauri's `linux-ksni` feature (StatusNotifierItem over D-Bus, with
  left clicks) would lift the click gap; it is not taken here (a new dependency tree to check under
  `deny.toml`), and stays a follow-up.
- A Wayland session shows the AppIndicator through the desktop's own host, as on X11.

## Consequences

- Jarvis can always be brought back from the notification area, also once JAR-187 makes closing
  the main window hide it instead of quitting.
- The menu's views reach the HUD as a spoken `ui.show` does, so a view opened from the tray and one
  asked aloud cannot drift apart; a `ui.show` is a last value the HUD follows once per event.
- The menu's and the tooltip's language is the answers' language in use
  (`CoreSettings::language`): they follow `settings.changed` without a restart, and a
  shortcut's notice is written in the language in use when it is shown (JAR-754).
- On Linux without an AppIndicator host (a bare X server), the icon exists but nothing displays
  it: the captures of JAR-186 run under Xvfb with a tray host.

## Sources

- Tauri 2.13 source: `src/tray/mod.rs` (`TrayIconEvent` « Linux: Unsupported by default »,
  `show_menu_on_left_click`), `src/menu/mod.rs` (`run_item_main_thread!` waits for the main
  thread).
- `libappindicator-sys` 0.10.0 source, `src/lib.rs` (the library loaded at run time, a panic when
  it is missing).
- Microsoft, « Notification Area » (Windows User Experience Guidelines): icons are hidden by
  default and promoted by the user only; « there is no way for your program to perform this
  promotion automatically ».
  <https://learn.microsoft.com/en-us/windows/win32/uxguide/winenv-notification>
- Microsoft, « Notifications and the Notification Area »:
  <https://learn.microsoft.com/en-us/windows/win32/shell/notification-area>
