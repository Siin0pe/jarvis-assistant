// The full screen's keyboard hints (JAR-143): only keys that work. The
// window's own keys (push to talk held with Space, typing, Escape) always
// do; a global shortcut is named only while `shortcuts.state` says it is
// active. Push to talk is held in the window, never a global shortcut
// (JAR-168).

import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import { texts } from "../texts";

/** The system the HUD runs on, for the name of its Super key. */
export type KeySystem = keyof typeof texts.keys.superKey;

const SUPER_KEYS = new Set(["Super", "Meta", "Command", "Cmd", "Win"]);

/** The system of this browser's user agent. */
export function currentKeySystem(userAgent = navigator.userAgent): KeySystem {
  if (/Mac/.test(userAgent)) return "macos";
  if (/Windows/.test(userAgent)) return "windows";
  return "linux";
}

/** Keys as the settings hold them (`Control+Shift+KeyP`), as a keyboard shows them (`Ctrl+Maj+P`). */
export function keyLabel(keys: string, system: KeySystem): string {
  return keys
    .split("+")
    .map((key) =>
      SUPER_KEYS.has(key)
        ? texts.keys.superKey[system]
        : (texts.keys.names[key] ?? key.replace(/^(Key|Digit)(?=.)/, "")),
    )
    .join("+");
}

/**
 * Whether a key press is for a control that takes every key: a text field,
 * a list, or editable content. Push to talk leaves Space to them (JAR-168),
 * as the keyboard entry leaves its characters to them (JAR-143).
 */
export function takesKeys(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])") !== null;
}

/** The hints of the footer, in order: the active global shortcuts, then the window's keys. */
export function keyHints(shortcuts: readonly ShortcutStatus[] | null, system: KeySystem): string[] {
  const global = (shortcuts ?? [])
    .filter((s) => s.state === "active")
    .map((s) => `${keyLabel(s.keys, system)} ${texts.keys.actions[s.action]}`);
  return [...global, texts.keys.ptt, texts.keys.type, texts.nav.keys];
}
