// What the listening section shows, read from the core's answers and events,
// and the keys a press gives (JAR-152). Pure: the section only renders these.
// The core decides which keys a shortcut may have: the HUD sends what was
// pressed and shows the core's answer.

import type { CommandError } from "../protocol/CommandError";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { ShortcutState } from "../protocol/ShortcutState";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import { texts } from "../texts";
import type { SelectOption } from "../ui/Select.svelte";

/** The three commands, in the mockup's order (`ShortcutAction::ALL`). */
export const ACTIONS: readonly ShortcutAction[] = ["wake", "pause", "stop"];

/** The newer of two readings of the settings, by revision; either may be missing. */
export function newest(a: CoreSettings | null, b: CoreSettings | null): CoreSettings | null {
  if (a === null) return b;
  if (b === null) return a;
  return b.revision >= a.revision ? b : a;
}

/**
 * The shortcut of `action` as shown: its keys, written over by keys the
 * core accepted and has not reported yet.
 */
export function shortcutOf(
  statuses: readonly ShortcutStatus[] | null,
  action: ShortcutAction,
  accepted: Partial<Record<ShortcutAction, string>>,
): ShortcutStatus | null {
  const status = statuses?.find((s) => s.action === action) ?? null;
  const keys = accepted[action];
  if (keys === undefined) return status;
  return { action, keys, state: "active" };
}

/**
 * The Super key's name: Command on macOS, where the shortcuts' `Super` is
 * the ⌘ key, the Windows key elsewhere.
 */
export const SUPER_KEY = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent) ? "Cmd" : "Win";

/** Names of the keys the core writes, as a French keyboard labels them. */
const KEY_NAMES: Record<string, string> = {
  control: "Ctrl",
  ctrl: "Ctrl",
  shift: "Maj",
  alt: "Alt",
  option: "Alt",
  space: "Espace",
  enter: "Entrée",
  escape: "Échap",
  backspace: "Retour arrière",
  tab: "Tab",
  delete: "Suppr",
  insert: "Inser",
  home: "Début",
  end: "Fin",
  pageup: "Page préc.",
  pagedown: "Page suiv.",
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
};

/**
 * The keys of `keys` (`Control+Shift+KeyP`), one label each: `Ctrl`, `Maj`,
 * `P`. A key the list does not know keeps the core's name.
 */
export function keyLabels(keys: string, superKey = SUPER_KEY): string[] {
  return keys
    .split("+")
    .map((key) => key.trim())
    .filter((key) => key !== "")
    .map((key) => {
      if (/^(super|win|meta|command|cmd)$/i.test(key)) return superKey;
      const named = KEY_NAMES[key.toLowerCase()];
      if (named !== undefined) return named;
      const letter = /^Key([A-Z])$/.exec(key);
      if (letter) return letter[1];
      const digit = /^Digit(\d)$/.exec(key);
      if (digit) return digit[1];
      const pad = /^Numpad(\d)$/.exec(key);
      if (pad) return `Pavé ${pad[1]}`;
      return key;
    });
}

/** What a key press says, as a `KeyboardEvent` carries it. */
export interface Press {
  /** The physical key (`KeyP`, `Space`, `ControlLeft`). */
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  /** An input method is composing a character: the press is not a key of its own. */
  isComposing?: boolean;
}

/** The modifiers held, in the order the core writes them. */
function modifiers(press: Press): string[] {
  return [
    press.ctrlKey ? "Control" : null,
    press.altKey ? "Alt" : null,
    press.shiftKey ? "Shift" : null,
    press.metaKey ? "Super" : null,
  ].filter((m): m is string => m !== null);
}

/** A modifier key itself (`ControlLeft`, `ShiftRight`, `MetaLeft`, `AltGraph`). */
function isModifier(code: string): boolean {
  return /^(Control|Shift|Alt|Meta|OS|AltGraph)/.test(code);
}

/** What a press while the keys are recorded means. */
export type Recorded =
  /** Only modifiers so far: the keys held, to show while waiting. */
  | { kind: "holding"; keys: string }
  /** A key with its modifiers: the keys to send, in the syntax of `Shortcuts`. */
  | { kind: "keys"; keys: string }
  /** Escape alone: the user gives up. */
  | { kind: "cancel" };

/**
 * Reads one press while the keys are recorded. The physical key (`code`) is
 * sent, not the character: the system's shortcuts name keys by position
 * (`KeyP`), whatever the keyboard's layout prints on them. A key alone is
 * sent too: refusing it is the core's rule (`shortcut_invalid`), not the
 * HUD's.
 */
export function recorded(press: Press): Recorded {
  const held = modifiers(press);
  // A key the browser cannot name (some media keys, a virtual key) is no key.
  if (isModifier(press.code) || press.code === "" || press.code === "Unidentified" || press.isComposing) {
    return { kind: "holding", keys: held.join("+") };
  }
  if (press.code === "Escape" && held.length === 0) return { kind: "cancel" };
  return { kind: "keys", keys: [...held, press.code].join("+") };
}

/** The line under a shortcut that does not work, `null` when it does. */
export function stateNote(state: ShortcutState): string | null {
  return state === "active" ? null : texts.listening.state[state];
}

/** Why `shortcut.set` was refused, for the user, as the core gives it. */
export function shortcutRefusal(error: CommandError): string {
  switch (error.code) {
    case "shortcut_invalid":
      return texts.listening.refused.invalid(keyLabels(error.keys).join(" + "));
    case "shortcut_in_use":
      return texts.listening.refused.inUse(keyLabels(error.keys).join(" + "), texts.listening.commands[error.action].say);
    case "shortcut_refused":
      return texts.listening.refused.system(keyLabels(error.keys).join(" + "));
    case "shortcuts_unavailable":
      return texts.listening.refused.unavailable;
    default:
      return texts.listening.refused.other(error.code);
  }
}

/** Why `settings.update` was refused, for the user. */
export function settingsRefusal(error: CommandError): string {
  switch (error.code) {
    case "conflict":
      return texts.listening.autoPause.conflict;
    case "invalid_argument":
      return texts.listening.autoPause.invalid(error.reason);
    default:
      return texts.listening.autoPause.other(error.code);
  }
}

/**
 * The choices of the automatic pause, in ms: 1 min is the default (EF-28);
 * 10 s and 15 s were asked by the human (JAR-236). The mockup's « Jamais »
 * is left out: the core refuses 0 (`NoDelay`) and EF-28 asks for the pause.
 */
export const AUTO_PAUSE_CHOICES_MS: readonly number[] = [10_000, 15_000, 30_000, 60_000, 120_000, 300_000, 600_000];

/** A delay in words: « 30 secondes », « 1 minute », « 1 min 30 s ». */
export function delayText(ms: number): string {
  // A value set by hand off the second is written exactly, never rounded
  // onto another choice's words.
  if (ms % 1000 !== 0) return texts.listening.autoPause.seconds(Number((ms / 1000).toFixed(3)));
  const seconds = ms / 1000;
  const minutes = Math.floor(seconds / 60);
  const rest = seconds % 60;
  if (minutes === 0) return texts.listening.autoPause.seconds(seconds);
  if (rest === 0) return texts.listening.autoPause.minutes(minutes);
  return texts.listening.autoPause.mixed(minutes, rest);
}

/**
 * The automatic pause's options. A value the list lacks (set in
 * `config.toml` by hand) is shown in its place, so the list never shows
 * another value than the core's.
 */
export function autoPauseOptions(current: number): SelectOption<string>[] {
  const values = AUTO_PAUSE_CHOICES_MS.includes(current)
    ? AUTO_PAUSE_CHOICES_MS
    : [...AUTO_PAUSE_CHOICES_MS, current].sort((a, b) => a - b);
  return values.map((ms) => ({ value: String(ms), label: delayText(ms) }));
}
