// The full screen's keyboard hints (JAR-143): only keys that work. A
// global shortcut is named only while `shortcuts.state` says it is active;
// push to talk is held in the window, never a global shortcut (JAR-168).
// They are listed in the help behind the header's « ? », never on the
// screen itself (decided by the user, 2026-12-08, JAR-221), each as its
// keys and its action, so the help draws the keys (JAR-228).

import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import { texts } from "../texts";

/** The system the HUD runs on, for the name of its Super key. */
export type KeySystem = keyof typeof texts.keys.superKey;

const SUPER_KEYS = new Set(["Super", "Meta", "Command", "Cmd", "Win"]);

/** One line of the help (JAR-228): the keys pressed together, and what they do. */
export interface KeyHint {
  /** Each key as the keyboard shows it, in the order they are pressed. */
  readonly keys: readonly string[];
  /** What the keys do, as the help writes it. */
  readonly action: string;
}

/** The system of this browser's user agent. */
export function currentKeySystem(userAgent = navigator.userAgent): KeySystem {
  if (/Mac/.test(userAgent)) return "macos";
  if (/Windows/.test(userAgent)) return "windows";
  return "linux";
}

/** Keys as the settings hold them (`Control+Shift+KeyP`), each as a keyboard shows it (`Ctrl`, `Maj`, `P`). */
export function keyLabels(keys: string, system: KeySystem): string[] {
  return keys
    .split("+")
    .map((key) =>
      SUPER_KEYS.has(key)
        ? texts.keys.superKey[system]
        : (texts.keys.names[key] ?? key.replace(/^(Key|Digit)(?=.)/, "")),
    );
}

/**
 * Whether a key press is for a control that takes every key: a text field,
 * a list, or editable content. The keyboard entry leaves its characters to
 * them (JAR-143), push to talk its Space (JAR-168).
 */
export function takesKeys(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])") !== null;
}

/**
 * Whether a Space press is push to talk (JAR-168): alone (Ctrl+Space is the
 * global shortcut that wakes Jarvis), and not on a control Space operates, a
 * field, a button or what the keyboard scrolls.
 */
export function startsPushToTalk(event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "target">): boolean {
  if (event.key !== " " || event.ctrlKey || event.altKey || event.metaKey) return false;
  if (takesKeys(event.target)) return false;
  return !(event.target instanceof Element && event.target.closest("button, a[href], summary, [role='button'], [tabindex='0']"));
}

/** The hints of the help, in order: the active global shortcuts, then the window's keys. */
export function keyHints(shortcuts: readonly ShortcutStatus[] | null, system: KeySystem): KeyHint[] {
  const global = (shortcuts ?? [])
    .filter((s) => s.state === "active")
    .map((s) => ({ keys: keyLabels(s.keys, system), action: texts.keys.actions[s.action] }));
  return [...global, texts.keys.ptt, texts.keys.type, texts.keys.reduce];
}
