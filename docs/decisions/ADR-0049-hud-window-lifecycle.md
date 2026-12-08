# ADR-0049: Closing hides Jarvis to the notification area; what is on screen is seen

- Status: Proposed
- Date: 2026-12-08
- Ticket: JAR-187 (after JAR-186's icon)
- Supersedes: [ADR-0044](ADR-0044-hud-windows-per-system.md)'s decision 4 (closing the main window
  ends Jarvis) and the part of its decision 5 where the pages alone say what is seen

## Context

On the Windows tower, the human found that closing the window left Jarvis with no visible way back,
and asked that closing hide it to the notification area while it goes on listening, that
minimizing be an ordinary minimize, and that the orb stay a mode the user chooses. The telemetry
and sound levels of § 6.7 must still run only while the HUD is seen (ENF-02).

A page cannot be trusted to know its window is gone: Microsoft documents that WebView2 « does not
get window messages when the top window is minimized or restored » and that the host should set
`IsVisible` itself, and wry 0.58.2 does not (it only skips `SIZE_MINIMIZED` when resizing the
webview).

## Decision

1. **Closing the main window hides it** (`CloseRequested`, `prevent_close`, `hide`), the orb
   staying hidden: Jarvis keeps listening. The way back is the notification area's icon
   (ADR-0048): « Ouvrir Jarvis » or a left click, and also « Jarvis, plein écran », which reaches
   the same `ui.show`.
2. **Without the icon, closing the main window still ends Jarvis**: when `tray::install` failed,
   hiding it would leave Jarvis running with no way back.
3. **« Quitter Jarvis »** in the icon's menu is how to end it (`AppHandle::exit`, which asks no
   window to close).
4. **Minimizing is the system's** (task bar, Win+D): the shell does nothing to the windows. The
   orb shows only on Escape, « Réduire », the icon's « Mode orbe » or a `ui.show` of the orb.
5. **Closing the orb** still brings the main window back (ADR-0044).
6. **Bringing the main window back unminimizes it** (`show`, `unminimize`, full screen, focus),
   in the HUD's switch and in the shell: showing a minimized window leaves it in the task bar.
   Both capabilities grant `core:window:allow-unminimize`.
7. **A window is seen while its page says so and the shell finds it on screen** (shown and not
   minimized). The shell looks at both windows on `Resized` (Windows' minimize and restore),
   `Focused` and each `hud.visibility` (which the HUD's switch sends again once it has moved the
   windows), and marks the main window hidden as it closes it.
   `HudPresence` counts the HUD visible while one window is seen, and one task tells the core's
   telemetry each change, in order.

## Consequences

- No event says a window was shown or hidden: the HUD's switch has its page report again once it
  is over, and the shell looks at both windows then.
- **A hidden or minimized page may still draw** on Windows: this ADR stops the core's telemetry
  and levels, not the page's animations (§ 6.5). Setting the webview's visibility with the
  window's, as Microsoft advises, is left to a follow-up that can be checked on Windows.
- A permission card or a notice that comes while Jarvis is hidden is not seen. The card can be
  answered by voice, except one that names untrusted sources (ADR-0030): the window must then be
  brought back.
- Nothing stops a second Jarvis from being started while the first is hidden (follow-up).
- On Linux, an AppIndicator may be created with no host to display it (ADR-0048): closing then
  hides Jarvis with no icon in view. « Jarvis, plein écran » still brings it back.
- macOS keeps its Dock icon; a click on it does not bring the window back yet.

## Sources

- Microsoft, `ICoreWebView2Controller`, `IsVisible`:
  <https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller>
- wry 0.58.2 `src/webview2/mod.rs` (`parent_subclass_proc`).
- tao 0.38.0: Windows `WM_SIZE` sends `Resized` for a minimize too, `set_minimized` reads the
  real state first; Linux `set_focus` does nothing on a minimized window.
