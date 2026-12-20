# ADR-0113: Started with the computer, Jarvis opens as the orb

- Status: Proposed
- Date: 2026-12-19
- Ticket: JAR-453
- Supersedes: point 5 of [ADR-0050](ADR-0050-start-with-the-computer.md)

## Context

ADR-0050 starts Jarvis with no window when the computer starts it: only its icon shows in the notification area, and Windows 11 puts a new icon under the clock's arrow. A user of beta 8 could not tell that Jarvis was running, and asked for the orb.

The orb must not take the focus: at the opening of a session the user is already typing elsewhere. On Windows, `show()` on an existing window may activate it. A window created visible with `focus: false` is shown with `SW_SHOWNOACTIVATE`.

## Decision

1. **The start entry opens the orb alone**, at the bottom right of the primary screen. The main window is created hidden, without the focus and not full screen, as before. This is the state Escape leaves from the full screen.
2. **The orb is made visible in Tauri's configuration, before its window is created** (`hud_windows::Opening::prepare`). Nothing shows it afterwards. Its page draws nothing until its root is mounted, so the transparent window shows no square while the page loads.
3. **The argument stays `--hidden`**: entries already written pass it, and give the same result without touching the setting.
4. **While the first-launch journey is open, no window shows**, as under ADR-0050: the icon brings the main window back, and with no icon the main window is shown.
5. **The orb is a way back by itself**: a click opens the full screen and so does its menu ([ADR-0051](ADR-0051-orb-menu.md)). With the orb shown, a missing icon no longer opens the main window.

A start by hand still opens the full screen.

## Consequences

- The orb is an exception to the rule that a window is created hidden and shown once its page has loaded (`crates/jarvis-shell/AGENTS.md`).
- The orb counts as seen from the start, so the telemetry and sound levels of § 6.7 run as they do in orb mode.
- On Linux, not taking the focus is asked for, not guaranteed: tao 0.38 only withholds the window's accept-focus until its first draw (`src/platform_impl/linux/window.rs`), then the window manager or the Wayland compositor decides. Not checked on a desktop.
- On Linux under Wayland the system places the orb ([ADR-0044](ADR-0044-hud-windows-per-system.md)), so the setting's text gives no place there.
- The orb opens at its usual place, not where the user last moved it.

## Rejected

- Reducing the main window at start (`hud_windows::reduce`): it shows the orb afterwards, and could hide a full screen the user had just opened.
- A new argument: the entries already written would not pass it.
- A setting « orb or nothing »: one behaviour was asked for.

## Sources

- tao 0.38.0, `src/platform_impl/windows/window_state.rs` (`SW_SHOWNOACTIVATE` while `MARKER_DONT_FOCUS` is set) and `window.rs` (the marker set at the creation of a window without the focus, removed at its end).
- tauri-runtime-wry 2.13.0, `src/lib.rs`, and tauri-runtime 2.13.0, `src/webview.rs`: the configuration's `focus` reaches the window and its webview; wry 0.58.2, `src/webview2/mod.rs`, moves the focus to a webview only when it is asked.
