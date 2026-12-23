# ADR-0044: The HUD's two windows, and what each system lets them do

- Status: Proposed; decision 4, and decision 5's « the pages alone say what is seen », superseded
  by [ADR-0049](ADR-0049-hud-window-lifecycle.md); decision 3's primary screen and decision 6's
  full screen are now the defaults of [ADR-0129](ADR-0129-display-settings.md)
- Date: 2026-12-07
- Ticket: JAR-136 (parent JAR-131); full screen: JAR-181
- Supplements: [ADR-0014](ADR-0014-windows-linux-macos.md)'s state of the port, with the HUD's windows

## Context

The HUD has a main window (full screen, settings, history, first launch) and a reduced mode: the
orb alone, at the bottom right of the screen, over the other windows, out of the task bar (JAR-19,
JAR-136). Tauri 2 declares windows in `tauri.conf.json`; each option is implemented by `tao` and
`wry` per system, and some options do nothing on a system. ADR-0014 keeps Windows, Linux and
macOS working, and asks for each gap to be written down.

## Decision

1. **Two windows declared in `tauri.conf.json`**, both loading the same page: `main`, and `orb`,
   96 × 96 logical pixels, hidden at start, with `decorations: false`, `transparent: true`,
   `shadow: false`, `alwaysOnTop: true`, `skipTaskbar: true`, `visibleOnAllWorkspaces: true`,
   `resizable: false`. The page picks its root from the window's label.
2. **The HUD switches the windows itself**, through Tauri's window API: « Réduire » and Escape show
   `orb`, then hide `main`; a click on the orb shows and focuses `main`, then hides `orb`. Showing
   first means the HUD never vanishes between the two. Each window's capability grants exactly
   what it calls: `core:window:allow-get-all-windows` (to find the other window by label),
   `allow-show`, `allow-hide`, `allow-set-focus`, and `allow-set-simple-fullscreen`
   (decision 6).
3. **The shell places the orb** at start, `32` logical pixels from the bottom right corner of the
   primary screen's work area (`Monitor::work_area`, the screen without its task bar or dock).
   No configuration key places a window at a corner.
4. **Closing the main window ends Jarvis**: otherwise the hidden orb window would keep the process
   alive with no way back. The shell exits on the main window's `Destroyed` event. Closing the orb
   (Alt+F4 once it has the focus) is refused and brings the main window back instead.
5. **`hud.visibility` is the shell's**: each window sends it on its page's `visibilitychange`, and
   the shell's `HudPresence` records it under the sending window's label; the HUD counts as
   visible while one window is. The telemetry and sound levels of § 6.7 (JAR-140) are to follow
   `HudPresence::subscribe`, relayed to the core's telemetry by whichever of JAR-136 and JAR-140
   lands second. The orb's window may send `hud.visibility` only; the shell refuses any other
   command from it as `unavailable`, until the approval card (JAR-19) answers from there.

6. **`main` fills the screen** (JAR-181), as the mockup's full screen board shows it: no title
   bar, no border, nothing behind the task bar. On Windows and Linux, `fullscreen: true` in
   `tauri.conf.json`. On macOS, that option is the native full screen, which moves the window to
   a Space of its own that hiding it for the orb would leave black: `tauri.macos.conf.json`
   leaves it out (Tauri replaces the whole `windows` array from it, so a front test checks it
   differs by that key only), and the shell asks `set_simple_fullscreen` at start, the full
   screen without a Space. Its 1280 × 800 size and 960 × 600 minimum stay for a system that does
   not honour the request. Bringing `main` back (a click on the orb, a `ui.show`, a close of the
   orb) shows it, asks `set_simple_fullscreen(true)` (the full screen on Windows and Linux), then
   focuses it. It is asked every time: a system may drop it while the window is hidden, and
   tao 0.38's Linux `fullscreen()` only returns the last request, so asking it first proves
   nothing; tao returns at once on Windows when the mode does not change, and GTK's request is
   idempotent. A refusal is logged and the window still comes back.

## Consequences

What each option does per system, from the Tauri 2.13 sources (`tauri-utils` 2.11 `config.rs`,
`tao` 0.38 `window.rs`):

| Option | Windows | Linux | macOS |
|---|---|---|---|
| No border (`decorations: false`) | yes | yes | yes |
| Transparent | yes (WebView2) | yes (WebKitGTK); seeing through needs a compositing window manager | yes: the private API it needs is always on since Tauri 2.12.1 (`macOSPrivateApi` is a no-op) |
| Always on top | yes | X11: a request the window manager may ignore; **Wayland: unsupported** | yes |
| Out of the task bar (`skipTaskbar`) | yes | yes | no task bar: the app keeps its Dock icon, which hides no window |
| On every virtual desktop | **unsupported** | yes | yes |
| Placed at the bottom right (`set_position`) | yes | X11 yes; **Wayland: no application may place its windows**, the compositor chooses | yes |
| No shadow | yes | unsupported, none drawn | yes |
| `visibilitychange` when hidden | to check | see JAR-136's run under Xvfb | to check |
| Full screen | `fullscreen: true`: a borderless window over the whole monitor, task bar included; kept while hidden | `fullscreen: true`: a request to the window manager (`gtk_window_fullscreen`), honoured by X11 and Wayland ones, **by none without a window manager** (JAR-181's run under Xvfb uses Openbox) | `set_simple_fullscreen` at start: no Space of its own, the menu bar and Dock hidden while the app is in front; **to check on a Mac** |

- Where a page does not report `visibilitychange` on hide, telemetry keeps running while the HUD
  is reduced: a cost, not a fault; the window switch would then also send `hud.visibility`.
- On a Wayland session the orb opens where the compositor puts it and is not kept on top: the same
  sessions where global shortcuts are off (JAR-108). A layer-shell window would fix both and is out
  of Tauri's reach today.
- A transparent window takes the clicks on its transparent pixels too: the orb's window is sized to
  the orb, and the notices and the approval card grow it while they show.
- The HUD needs no Rust command to switch windows, so the rule of one app command (JAR-138) holds.

## Sources

- Tauri 2.13 `tauri-utils` `WindowConfig` doc comments (`transparent`, `skip_taskbar`, `shadow`,
  `visible_on_all_workspaces`, `macos_private_api`) and `tao` 0.38 `Window::set_always_on_top`.
- [Tauri: Window customization](https://v2.tauri.app/learn/window-customization/) and
  [Capabilities](https://v2.tauri.app/security/capabilities/).
- Project specification § 6.5 (animations frozen when hidden), § 6.7 (telemetry while visible).
