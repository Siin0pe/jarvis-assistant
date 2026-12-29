# ADR-0149: Placing, minimizing and closing open windows by voice

- Status: Proposed
- Date: 2026-12-25
- Ticket: JAR-546
- Completes: [ADR-0147](ADR-0147-open-windows.md) (open windows), [ADR-0112](ADR-0112-ids-come-from-a-tool.md) (identifiers from a tool result), [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md) (spoken « oui »)

## Context

[ADR-0147](ADR-0147-open-windows.md) gave Jarvis the list of open windows in `system.programs` and brought an open application to the front in `system.open_app`, but no tool could minimize, maximize, restore, snap to a side, move to another screen, or ask a window to close.

Two applications can be open in several windows at once (two browser windows, two documents): naming an application alone would pick its front window and could close the wrong document. Furthermore, closing a window asks for confirmation after reading `system.programs`, whose output is untrusted because titles come from web pages and e-mails; reusing `PermissionReason::SystemCommand` would force the user to click the card instead of saying « oui » aloud ([ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)).

## Decision

1. **Each open window gets an identifier in `system.programs`**: `- w<id>: « <app>: <title> »`, followed by ` (minimized)` when minimized, with `one_line` keeping each window on a single line. The result also names each listed window in `_meta["jarvis/names"]`, so the confirmation card names the window without trusting the model's words ([ADR-0112](ADR-0112-ids-come-from-a-tool.md)).
2. **Three tools join `jarvis.system`**:
   - `system.place_window { id, place }` (`minimized`, `maximized`, `restored`, `left`, `right`, `other_screen`), `ids = ["/id"]`, no `confirm` (reversible, like `system.set_volume`);
   - `system.minimize_all {}`, separate from `system.place_window` so an omitted id never minimizes everything, minimizing every open window from `open_windows()` — including past the 30 `system.programs` lists — except Jarvis's own;
   - `system.close_window { id }`, `ids = ["/id"]`, `confirm = "close_window"`.
   Every action re-reads the open windows before acting, refuses an unknown, stale or Jarvis window id with a hint to call `system.programs` again, and never repeats a window title in its response.
3. **New confirmation reason `PermissionReason::CloseWindow`** (`close_window`, `PROTOCOL_VERSION` 67): stays on the computer (`stays_on_the_computer` is true, so a spoken « oui » answers a single-sentence card after `system.programs`), defaults to « Demander », and accepts « Toujours » in « Fonctions » (`this_time_only` is false), like `DeleteFile` and `DeleteData`.
4. **Windows implementation in `jarvis-desktop`** (`place_window`, `minimize_window`, `close_window`, `Arrangement`, `CloseOutcome`):
   - `minimized`, `maximized`, `restored` call `ShowWindowAsync`, which never waits on a hung program;
   - `left`, `right`, `other_screen` first restore a minimized or maximized window and poll until it is neither (up to `FRONT_WAIT`, 500 ms; a window minimized from maximized restores as maximized and is restored once more), then call `SetWindowPos` with `SWP_ASYNCWINDOWPOS | SWP_NOZORDER | SWP_NOACTIVATE` using pure geometry in `area.rs` on `rcWork` (the same desktop coordinate space as `windows/window.rs`, never mixed with `DWMWA_EXTENDED_FRAME_BOUNDS`);
   - `other_screen` checks `EnumDisplayMonitors` first, refuses with a clear error when only one screen is connected, cycles to the next monitor keeping relative position and bounding size to the target working area, and re-maximizes a window that was maximized;
   - `close_window` posts `WM_CLOSE` via `HWND::PostMessage` (the single `unsafe` block in `windows/window/actions.rs`, documented with `// SAFETY:`), never terminates the process so unsaved-work dialogs stay intact, and polls the taskbar list for up to 2 s (`CLOSE_WAIT`, proposed) before reporting `Closed` or `StillOpen` (not an error); a disabled window, one with a dialog of its own open, is sent nothing and reported `Blocked`, an error, so the action has no receipt that says it was asked (ADR-0132) and the answer says to deal with the dialog first;
   - an elevated (administrator) window returns the system's error without retrying.
5. **Linux and macOS** report that moving or closing windows is not available on this system, matching `open_windows` and `raise_window`.

## Consequences

- Two windows of the same application stay distinct and are named on the confirmation card.
- A spoken « oui » confirms closing a window after `system.programs`, unless a page or mail title splits the announcement into two sentences (which falls back to clicking on screen, [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)).
- Two limits on what that « oui » answers: an announcement past its length says the steps without the titles, which stay on the card (ADR-0106, point 3), and a window whose title changed between two listings of the turn is not named at all ([ADR-0112](ADR-0112-ids-come-from-a-tool.md)). The application may still ask to save before it closes.
- `PROTOCOL_VERSION` bumps to 67 and `PermissionReason.ts` gains `"close_window"`.
- On Windows, `SetWindowPos` on `rcWork` can leave a thin invisible border margin on some windows because DWM shadows sit inside `GetWindowRect`; this stays to check during Windows testing.
- Out of scope: layout grids, virtual desktops, exact pixel sizing, Linux/macOS window control, and interacting inside an application's page (JAR-528).

## Rejected

- **Picking the window by application name**, like `system.open_app`: always picks the front window and can close the wrong document.
- **Sending Windows + arrow shortcuts**: acts on the foreground window, not the chosen one.
- **Reusing `PermissionReason::SystemCommand`**: refuses a spoken « oui » after `system.programs`.
- **Closing all windows at once**: too risky when a window holds unsaved work.

## Sources

- Windows: [`ShowWindowAsync`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-showwindowasync), [`SetWindowPos`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwindowpos), [`EnumDisplayMonitors`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-enumdisplaymonitors), [`PostMessageW`](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-postmessagew), [`WM_CLOSE`](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close).
- [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), [ADR-0112](ADR-0112-ids-come-from-a-tool.md), [ADR-0147](ADR-0147-open-windows.md).
