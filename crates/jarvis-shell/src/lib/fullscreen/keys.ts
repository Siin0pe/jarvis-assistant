// The full screen's keyboard hints (JAR-143): only keys that work. The
// window's own keys (typing, Escape) always do; a global shortcut is named
// only while `shortcuts.state` says it is active. Push to talk
// (`voice.ptt`) is not handled by the core yet, so « Maintiens Espace pour
// parler » of the mockup is not shown (JAR-168).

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

/** The hints of the footer, in order: the active global shortcuts, then the window's keys. */
export function keyHints(shortcuts: readonly ShortcutStatus[] | null, system: KeySystem): string[] {
  const global = (shortcuts ?? [])
    .filter((s) => s.state === "active")
    .map((s) => `${keyLabel(s.keys, system)} ${texts.keys.actions[s.action]}`);
  return [...global, texts.keys.type, texts.nav.keys];
}
