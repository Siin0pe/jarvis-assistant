// The full screen's keyboard hints (JAR-143): only keys that work. The
// window's own keys (typing, Escape) always do; a global shortcut is named
// only while `shortcuts.state` says it is active. Push to talk
// (`voice.ptt`) is not handled by the core yet, so « Maintiens Espace pour
// parler » of the mockup is not shown (JAR-168).

import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import { texts } from "../texts";

/** Keys as the settings hold them (`Control+Shift+KeyP`), as a keyboard shows them (`Ctrl+Maj+P`). */
export function keyLabel(keys: string): string {
  return keys
    .split("+")
    .map((key) => texts.keys.names[key] ?? key.replace(/^(Key|Digit)(?=.)/, ""))
    .join("+");
}

/** The hints of the footer, in order: the active global shortcuts, then the window's keys. */
export function keyHints(shortcuts: readonly ShortcutStatus[] | null): string[] {
  const global = (shortcuts ?? [])
    .filter((s) => s.state === "active")
    .map((s) => `${keyLabel(s.keys)} ${texts.keys.actions[s.action]}`);
  return [...global, texts.keys.type, texts.nav.keys];
}
