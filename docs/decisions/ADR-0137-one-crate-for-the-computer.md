# ADR-0137: One crate for the computer, which chooses the system once

- Status: Proposed
- Date: 2026-12-24
- Ticket: JAR-529
- Completes: [ADR-0092](ADR-0092-paths-as-a-model-writes-them-and-system-plugin.md), which left open the volume and the applications on Linux and macOS, and the battery on macOS

## Context

The system plugin read the battery on Windows and Linux only, and set the volume and opened applications on Windows only. Each of these needs chose its system on its own, so a new need added a choice, and a gap on one system was easy to miss.

No library covers the three needs on the three systems. Checked on crates.io and in their sources on 2026-12-24:

- `volumecontrol` 0.1 (MIT): every release within five days, none since, under 1,000 recent downloads. `cpvc` is under the GPL.
- `applications` 0.3 (MIT): panics without `HOME`, walks every icon of the computer, and reads no translated name.
- `starship-battery` 0.12 (ISC, well used and maintained) covers the three systems and leaves accessories out, but reads less than each system's own interface: on Windows it skips a battery that counts in relative units; on Linux one unreadable file drops the whole battery; on macOS its charge may differ from Apple's ([issue 126](https://github.com/starship/rust-battery/issues/126)). It does not join several batteries either.

## Decision

1. **`jarvis-desktop` holds what Jarvis needs from the computer**: `read_battery`, `read_volume`, `set_volume`, `applications`, `open_application`, `open_folder`. A caller never names a system.
2. **The system is chosen once, in `lib.rs`**, for the whole crate: `windows/`, `linux/` or `macos/`, a file per need. `contract.rs` holds one trait per need (never one `Platform` trait), so a system that lacks one does not build.
3. **The formats and protocols come from libraries**, the crate only joins them:
   - Linux: `pulseaudio` (MIT, pure Rust) for the volume, whose protocol PipeWire also speaks; `freedesktop-desktop-entry` (MPL-2.0) for the menu's `.desktop` files; `gio launch`, `GLib`'s launcher, to open one. `xdg-open` opens a file with the program for its type, so it may show a `.desktop` file instead of launching it.
   - macOS: the `objc2` bindings of `IOKit` and Core Audio, already in the lock file; an application is a `.app` bundle.
4. **An application opened on Linux gets its own process group**: Jarvis kills a plugin's group when it stops, and the application lives on.
5. **What is opened on Linux gets the user's environment back** (`linux/environment.rs`): an AppImage points a score of variables (`LD_LIBRARY_PATH`, `GTK_PATH`, `PATH`…) to its own libraries and themes, and forces `GTK_THEME` and `GDK_BACKEND`; every process inherits them. The paths in the image are taken out, and what the image forces is removed. `open` does not do it, so in an AppImage a folder is opened by `gio open`; elsewhere `open` still chooses the launcher.
6. The rule of ADR-0092 holds on every system: a name only picks one of the applications the system lists, and nothing the model writes is run.
7. **Only what powers the computer is its battery**: Linux lists a mouse's or a headset's battery beside it, marked `scope` = `Device`, which is left out. Several batteries are read as one, by what each can hold; the charge is unknown when they do not count it the same way.

## Consequences

- A new need is a trait and a file per system; a new system is a folder. The plugin does not change.
- Linux is built and tested by CI. The volume was also tried on a real PulseAudio 15 server against `pactl`; PipeWire was not tried.
- macOS is linted for `aarch64-apple-darwin` from another system, and **was never run on a Mac** ([ADR-0069](ADR-0069-macos-out-of-ci.md)).
- Limits: opening an application on Linux, or a folder from the AppImage, needs `gio` (Debian and Ubuntu: `libglib2.0-bin`), and a missing one is said. On macOS an application is known by its bundle's name, in English for Apple's own.

## Sources

- [Desktop Entry Specification](https://specifications.freedesktop.org/desktop-entry-spec/latest/), [`pulseaudio`](https://docs.rs/pulseaudio), [`freedesktop-desktop-entry`](https://docs.rs/freedesktop-desktop-entry).
- What an AppImage sets: [its runtime](https://github.com/AppImage/type2-runtime/blob/main/src/runtime/runtime.c), [`AppRun`](https://github.com/AppImage/AppImageKit/blob/master/src/AppRun.c), [`linuxdeploy-plugin-gtk`](https://github.com/tauri-apps/linuxdeploy-plugin-gtk/blob/master/linuxdeploy-plugin-gtk.sh).
- Linux: [`power_supply`](https://docs.kernel.org/power/power_supply_class.html).
- Apple: [`IOPSCopyPowerSourcesInfo`](https://developer.apple.com/documentation/iokit/1523839-iopscopypowersourcesinfo), [`kAudioHardwareServiceDeviceProperty_VirtualMainVolume`](https://developer.apple.com/documentation/audiotoolbox/kaudiohardwareservicedeviceproperty_virtualmainvolume).
