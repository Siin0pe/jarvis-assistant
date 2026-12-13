# ADR-0049: The orb stays, Jarvis ends only when asked; what is on screen is seen

- Status: Proposed
- Date: 2026-12-08
- Ticket: JAR-187 (after JAR-186's icon)
- Supersedes: [ADR-0044](ADR-0044-hud-windows-per-system.md)'s decision 4 (closing the main window
  ends Jarvis) and the part of its decision 5 where the pages alone say what is seen

## Context

On Windows, a closed window would leave Jarvis with no visible way back, and a window that vanishes
while Jarvis keeps running in the notification area leaves the user unsure where it is. The orb is
Jarvis's lasting presence: a request to close a HUD window must never make Jarvis disappear, and
the only way out is one the user chooses. Minimizing must be an ordinary minimize. A session that
ends or a system that shuts down must never be held by Jarvis. The telemetry
and sound levels of § 6.7 must still run only while the HUD is seen (ENF-02).

A page cannot be trusted to know its window is gone: Microsoft documents that WebView2 « does not
get window messages when the top window is minimized or restored » and that the host should set
`IsVisible` itself, and wry 0.58.2 does not (it only skips `SIZE_MINIMIZED` when resizing the
webview).

## Decision

1. **A request to close the main window brings the orb back** (`CloseRequested`,
   `prevent_close`), as Escape does: the orb shows, then the main window hides. Jarvis keeps
   listening, and the orb, the notification area's icon (ADR-0048) and « Jarvis, plein écran »
   bring the full screen back. A request to close comes from Alt+F4, the task bar or the system.
2. **A request to close the orb is refused and changes nothing** (`prevent_close`): the orb stays
   on screen.
3. **« Quitter Jarvis »**, in the icon's menu and in the orb's (ADR-0051), is the only way to end
   it: `AppHandle::exit`, which asks no window to close, so neither rule above holds it. A session
   that ends or a system that shuts down asks no window to close either: tao 0.38.0 leaves
   `WM_QUERYENDSESSION` to Windows' default answer, which lets the session end, and ends the
   process on `WM_ENDSESSION`.
4. **Minimizing is the system's** (task bar, Win+D): the shell does nothing to the windows. The
   orb shows only on Escape, « Réduire », the icon's « Mode orbe » or a `ui.show` of the orb.
5. **The main window gone ends Jarvis** (`Destroyed`, `AppHandle::exit`): no request to close
   reaches it, so only a window destroyed by the system does.
6. **Bringing the main window back unminimizes it** (`show`, `unminimize`, full screen, focus),
   in the HUD's switch and in the shell: showing a minimized window leaves it in the task bar.
   Both capabilities grant `core:window:allow-unminimize`.
7. **A window is seen while its page says so and the shell finds it on screen** (shown and not
   minimized). The shell looks at both windows on `Resized` (Windows' minimize and restore),
   `Focused` and each `hud.visibility` (which the HUD's switch sends again once it has moved the
   windows), and marks the orb seen and the main window hidden as it brings the orb back.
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
- Without the notification area's icon, the orb's menu is the way to end Jarvis.
- macOS keeps its Dock icon; a click on it does not bring the window back yet.

## Sources

- Microsoft, `ICoreWebView2Controller`, `IsVisible`:
  <https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller>
- wry 0.58.2 `src/webview2/mod.rs` (`parent_subclass_proc`).
- Tauri 2, « Window Customization », `WindowEvent::CloseRequested` and `CloseRequestApi::prevent_close`:
  <https://docs.rs/tauri/2.13.0/tauri/enum.WindowEvent.html>
- tauri-runtime-wry 2.13.0 `src/lib.rs`: `Message::RequestExit` (`AppHandle::exit`) emits
  `RunEvent::ExitRequested`, never a window's `CloseRequested`.
- tao 0.38.0 `src/platform_impl/windows/event_loop.rs`: `WM_QUERYENDSESSION` unhandled,
  `WM_ENDSESSION` ends the process.
- tao 0.38.0: Windows `WM_SIZE` sends `Resized` for a minimize too, `set_minimized` reads the
  real state first; Linux `set_focus` does nothing on a minimized window.
