# ADR-0050: Jarvis starts with the computer on the user's yes, hidden in the notification area

- Status: Proposed; point 5 superseded by [ADR-0113](ADR-0113-orb-at-computer-start.md): the entry still passes `--hidden`, which opens the orb
- Date: 2026-12-08
- Tickets: JAR-189 (after JAR-186's icon and JAR-187's closing)

## Context

Jarvis should start with the computer; until now that took a shortcut put by hand in the
Windows Startup folder. JAR-189 asks for a setting read from the system, a question
at the first launch whose refusal is remembered, a start with no window, and no more permissions
than needed. It proposes `tauri-plugin-autostart`.

## Decision

1. **`auto-launch` 0.6.1 directly, not `tauri-plugin-autostart` 2.7.0.** The plugin is a wrapper
   over that crate and does not pass `set_windows_enable_mode`, whose default (`Dynamic`) writes
   `HKEY_LOCAL_MACHINE` when Jarvis has the right to, so that Jarvis run as an administrator
   would start for every user of the computer. The shell asks for `CurrentUser`. It also needs
   no plugin command in the webview: the HUD uses the core's one `command`, and no capability
   changes.
2. **Two protocol commands, handled by the shell** (`autostart.rs`), as the shortcuts are:
   `autostart.get` and `autostart.set { enabled }`, both answered with
   `{ enabled, ask }`. `enabled` is read from the system at each answer. The orb may send neither.
   `PROTOCOL_VERSION` goes to 23.
3. **`config.toml` keeps one thing, `autostartAsked`**: the user answered. A « no » is recorded
   even when the system then fails; a « yes » only once the system took it. `ask` is true while
   there is no answer and no entry.
4. **Nothing is registered without an answer.** The full screen shows the question, « Oui » put
   forward; « Réglages, Fonctions » holds the switch, and the journey's last step shows the same one.
5. **The entry passes `--hidden`.** The shell then builds the main window hidden, without focus
   and not full screen; the notification area's icon, or « Jarvis, plein écran », brings it back
   full screen as after a close (ADR-0049). When the icon cannot be installed, the window is
   shown: nothing else would bring it back.
6. **A development build has no entry** (`tauri::is_dev()`): its pages come from the dev server.
   Its commands answer `unavailable`, and no question is asked.

### Per system

| | Where | `enabled` means |
|---|---|---|
| Windows | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Jarvis`, the program's path quoted | the value exists (here or in the machine's key) and Task Manager did not turn it off |
| Linux | `~/.config/autostart/Jarvis.desktop` (XDG Autostart); the AppImage's path when run from one | the file exists |
| macOS | launch agent `~/Library/LaunchAgents/Jarvis.plist` | the file exists |

## Consequences

- On Windows only the addition is limited to the user: `auto-launch` also reads a `Jarvis` value
  of the machine's key, and removing the entry deletes it too when Jarvis has the right to.
- A hidden start probably does not tell the page it is hidden on Windows (the limit ADR-0049
  notes for a closed window), so its animations may keep drawing: to be measured there.
- The entry names the executable that was running when the user said yes. A Jarvis moved
  elsewhere still reads as enabled: turning the switch off and on writes the new path.
- On Linux, `auto-launch` writes under `~/.config` whatever `XDG_CONFIG_HOME` says, and an entry
  disabled by a `Hidden=true` or a desktop's own key still reads as enabled.
- On macOS, a launch agent shows in Login Items under the program's name; a signed bundle could
  use `SMAppService` later.
- On Linux with no host for the AppIndicator (ADR-0048), a hidden start shows nothing; the wake
  word and « Jarvis, plein écran » still work.
- **Nothing stops a second Jarvis** (already noted by ADR-0049), now easier to reach: the user
  may start Jarvis by hand while the hidden one runs, or keep a hand-made shortcut in the Startup
  folder besides this entry. A single-instance guard is a follow-up.

## Sources

- `auto-launch` 0.6.1 source: `src/lib.rs` (`WindowsEnableMode::Dynamic` by default),
  `src/windows.rs`, `src/windows_command_line.rs`, `src/linux.rs`, `src/macos.rs`.
- `tauri-plugin-autostart` 2.7.0 source, `src/lib.rs` (`Builder` has no Windows mode).
- Microsoft, « Run and RunOnce Registry Keys »:
  <https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys>
- freedesktop.org, « Desktop Application Autostart Specification »:
  <https://specifications.freedesktop.org/autostart-spec/latest/>
