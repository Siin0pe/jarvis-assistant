# ADR-0136: The settings « Affichage »: mode, screen and resolution of the main window

- Status: Proposed; amended by [ADR-0210](ADR-0210-lines-under-the-clock.md) (the hidden lines are a list per source); points 8 and 10 amended by [ADR-0217](ADR-0217-no-window-opens-by-itself.md) (a display setting opens no window)
- Date: 2026-12-23
- Ticket: JAR-521 (decision 1 amended by JAR-541, decision 10 added by JAR-545)
- Supersedes: in [ADR-0044](ADR-0044-hud-windows-per-system.md), decision 3's « primary screen » and decision 6's « `main` fills the screen », which become the defaults; and JAR-194's header without a « Réduire » button

## Context

The main window always fills the primary screen, and only Escape and the notification area's icon lead to the orb: a user who does not know them finds no way to reduce Jarvis. The user asks for a visible button, and for a settings section to choose between full screen, windowed and borderless, the resolution, and the screen Jarvis is on.

Tauri 2.13 lets an application fill a given screen (`set_fullscreen_on_monitor`), move, resize and frame its windows, and enlarge a page (`set_zoom`). It exposes no change of a screen's video mode; tao 0.38 has one (`Fullscreen::Exclusive`, `ChangeDisplaySettingsExW` on Windows), which Tauri does not pass on.

## Decision

1. **A button in the full screen's top right corner, « Réduire en orbe »**, beside the settings, the history and the help, does what Escape does. Its icon is a screen with a disc at its bottom right.
2. **Three modes** (`DisplayMode`): `fullscreen`, the default, over the task bar; `borderless`, the screen's work area with no frame, so the task bar stays; `windowed`, in the system's frame.
3. **The screen** is the system's primary one unless another is chosen, and the orb sits on it too. A chosen screen that is unplugged keeps its place in the settings: the primary one stands in, and Jarvis goes back when it returns. The screens are named by the system: `\\.\DISPLAY1` on Windows, the model on Linux, with its position when two share it.
4. **« Résolution » is the one Jarvis is drawn for, not the screen's**: a smaller one enlarges the page by the ratio of the two (`set_zoom`), and the system's resolution never changes. It exists in the two full modes. Only common sizes of the screen's shape (within 1 %) are offered.
5. **« Taille de la fenêtre »** is the inner size a window opens at, among the common sizes that fit beside the task bar; 1280 × 800 logical pixels by default (`tauri.conf.json`). A size the user drags is not recorded.
6. **No size leaves the page less than 960 × 600 logical pixels**, the main window's minimum: a smaller choice is not offered, and one kept from a larger screen is limited to it.
7. **The shell applies the settings** (`hud_windows/display.rs`), at start, when they change, and when a window comes back on screen. It compares what is asked with what it last applied, so a window the user moved stays there, unless the screen it was on is gone. The window enters another screen small, then takes its size: Windows resizes a window that enters a screen of another scale, full screen included. It never changes the main window while it is hidden, except at start before it is made to fill a screen: Windows may show a hidden window whose placement changes.
8. **`display.screens`** gives the HUD the screens, the one Jarvis takes (`current`) and the sizes offered for each, so the rules stay in the shell. A resolution or a window size is kept when the screen changes, within the limit of point 6. The model may change the mode only (`displayMode`), at once, as it does the function bar; the description of `settings.set` names it with its three values, since the model says it cannot change a setting that is not named there. A mode or the minimal view asked for also shows the main window, the one in use included: from the orb, nothing would be seen; the settings table declares both. `ui.show` tells the model when the window it opens is not in full screen, so that a request for full screen goes on with `settings.set`. The model reads that view as `large`, not `fullscreen`: under the latter name it was told as a full screen in every mode. The settings table (`settings_tool/table.rs`) declares the values and labels of each setting; `settings.set` refuses any other value with the list of allowed ones.
9. **Under Wayland the screen is not offered** (`placeable: false`): no application places its windows there.
10. **« Vue épurée » (`display.minimalView`) is a recorded setting of the full screen, not a screen of its own**: the orb, the request and the answer stay, with what asks for the user (the approval card, the messages, the model's state while it is not ready, a microphone that is cut, missing or failed) and « Tout afficher » in the corner. What it takes away is hidden where it holds something to lose (the answer's scroll, the draft, the functions' windows, the recent exchanges), so a switch during an answer keeps everything. It is switched by the corner's button, by Ctrl+E in the window (Cmd+E on macOS, never with Alt, as AltGr+E types « € »), by its switch in « Affichage » and by the model (`settings.set` `minimalView`), at once, which also shows the main window. « Écrire » is hidden, typing still opens the field, and « Arrêter » shows while there is an answer to cut, never « Pause », which keeps its global shortcut. A file recorded before it reads « off ».

The common sizes, in `display/sizes.rs`: 3840 × 2160, 3440 × 1440, 2560 × 1600, 2560 × 1440, 2560 × 1080, 1920 × 1200, 1920 × 1080, 1680 × 1050, 1600 × 900, 1440 × 900, 1366 × 768, 1280 × 800, 1280 × 720 and 1024 × 768. The list, the 1 % and the 40 logical pixels kept for a title bar are proposed in [numbers.md](../rules/numbers.md).

## Consequences

- A smaller resolution keeps the text sharp, since the page is drawn at the screen's own pixels, and costs no less to draw.
- A screen plugged or unplugged sends no event in Tauri. The system moves the windows off a screen that is gone: the shell then puts the orb in the corner of the screen that stands in, and has the main window cover it in the two full modes. A window in its frame stays where the system puts it. A screen plugged back in moves nothing: Jarvis goes back when a window next comes back on screen. The steps move the main window too, so a move runs them only for another plan, never again for a place the system refuses.
- On Linux under X11, the window manager places a hidden window anew when it shows, and GTK's positions lag behind: the shell puts the orb back in its corner when it shows, hides or changes size.
- A mode asked for by voice while the settings or the history are open leaves them for the full screen, as « plein écran » does.
- After a change of mode made while the orb shows (by voice), the main window may be seen for an instant as it was.
- A chosen screen is found again by its name: Windows may number its screens anew after one is unplugged, and on Linux two screens of one model lose the choice when they are moved. The settings then show « Écran introuvable », as for an unplugged one.
- On a screen under 960 × 600 logical pixels beside its task bar (Full HD at 200 %), borderless and windowed go past the task bar, since the main window has a minimum size.
- On Linux, borderless uses the work area GTK gives, and the window manager has the last word on places and sizes.
- macOS is written from Tauri's interface and not checked ([ADR-0069](ADR-0069-macos-out-of-ci.md)).

## Rejected

- For the minimal view, a screen of its own (the answer and the draft would start again), a view of `ui.show` (it is not recorded) and a larger orb window (the view asked for is not the small bubble).
- Changing the screen's video mode: every return to the orb would switch it back and forth with a black screen, it moves the user's other windows, a crash could leave the screen changed, and Tauri does not offer it.
- One button per mode in the header: the mode is chosen once, not at each use.
- Recording the window's last place and size: not asked for, and a place may be off every screen the next day.

## Sources

- tauri 2.13.0, `src/webview/webview_window.rs` (`set_fullscreen_on_monitor`, `set_simple_fullscreen`, `set_shadow`, `set_zoom`); tauri-runtime-wry 2.13.0, `src/lib.rs` (the screen found from a position).
- tao 0.38.0, `src/platform_impl/windows/window.rs` (`set_fullscreen`, `set_inner_size` and the hidden offsets of a window with a shadow and no frame) and `src/platform_impl/linux/monitor.rs` (the model as the name).
- Microsoft, [ICoreWebView2Controller](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2controller) (`ZoomFactor`).
- Wikipedia, [Display resolution standards](https://en.wikipedia.org/wiki/Display_resolution_standards), for the common sizes.
