// The full screen's keyboard hints: only keys that work. A
// global shortcut is named only while `shortcuts.state` says it is active;
// push to talk is held in the window, never a global shortcut.
// They are listed in the help behind the header's « ? », never on the
// screen itself, each as its
// keys and its action, so the help draws the keys.

import { keyLabels, type KeySystem } from "../keys";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import type { VoiceMode } from "../protocol/VoiceMode";
import { texts } from "../texts";

/** One line of the help: the keys pressed together, and what they do. */
export interface KeyHint {
  /** Each key as the keyboard shows it, in the order they are pressed. */
  readonly keys: readonly string[];
  /** What the keys do, as the help writes it. */
  readonly action: string;
  /** What the help's line does on a click, for a key that has no button. */
  readonly move?: "reduce" | "minimal";
}

/**
 * Whether a key press is for a control that takes every key: a text field,
 * a list, or editable content. The keyboard entry leaves its characters to
 * them, push to talk its Space.
 */
export function takesKeys(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false;
  return target.closest("input, textarea, select, [contenteditable]:not([contenteditable='false'])") !== null;
}

/** Whether `target` is the entry's field with nothing written in it. */
function emptyEntry(target: EventTarget | null): boolean {
  const field = target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement ? target : null;
  return field !== null && field.dataset.entry !== undefined && field.value === "" && !field.readOnly;
}

/**
 * Whether a Space press is push to talk: alone (Ctrl+Space is the
 * global shortcut that wakes Jarvis), and not on a control Space operates, a
 * field, a button or what the keyboard scrolls. In the entry's empty field,
 * it is.
 */
export function startsPushToTalk(event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "target">): boolean {
  if (event.key !== " " || event.ctrlKey || event.altKey || event.metaKey) return false;
  if (takesKeys(event.target)) return emptyEntry(event.target);
  return !(event.target instanceof Element && event.target.closest("button, a[href], summary, [role='button'], [tabindex='0']"));
}

/**
 * Whether a key press switches the minimal view: Ctrl+E, Cmd+E on macOS.
 * Never with Alt: AltGr+E, which Windows reads as Ctrl+Alt, types « € ».
 */
export function togglesMinimalView(
  event: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "metaKey" | "shiftKey">,
  system: KeySystem,
): boolean {
  if (event.key.toLowerCase() !== "e" || event.altKey || event.shiftKey) return false;
  return system === "macos" ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey;
}

/**
 * The hints of the help, in order: the active global shortcuts, then the
 * window's keys. The microphone cut, neither Space nor the wake shortcut
 * opens it; in push to talk, only Space does.
 */
export function keyHints(
  shortcuts: readonly ShortcutStatus[] | null,
  system: KeySystem,
  mode: VoiceMode | null = null,
): KeyHint[] {
  const wakes = mode === null || mode === "listen";
  const global = (shortcuts ?? [])
    .filter((s) => s.state === "active" && (wakes || s.action !== "wake"))
    .map((s) => ({ keys: keyLabels(s.keys, system), action: texts.keys.actions[s.action] }));
  const command = keyLabels(system === "macos" ? "Super" : "Control", system)[0];
  const minimal = { keys: [command, "E"], action: texts.keys.minimalView, move: "minimal" as const };
  const reduce = { keys: texts.keys.reduce.keys, action: texts.keys.reduce.action, move: "reduce" as const };
  return [...global, ...(mode === "muted" ? [] : [texts.keys.ptt]), texts.keys.type, reduce, minimal];
}
