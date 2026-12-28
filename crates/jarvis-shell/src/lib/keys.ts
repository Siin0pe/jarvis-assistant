// The names the HUD gives the keys, as the keyboard of the current language
// shows them, one reading for every screen: the settings, the journey and the
// full screen's help never name the same key differently.

import { msg } from "./language.svelte";

/** The system the HUD runs on, for the name of its Super key. */
export type KeySystem = "windows" | "macos" | "linux";

/** The Super key (the core's `Super`, `Meta`, `Command`), as each system names it. */
export const SUPER_KEY_NAMES: Record<KeySystem, string> = {
  windows: "Win",
  macos: "Cmd",
  linux: "Super",
};

/** The catalogue name of each key the core writes. */
const KEY_NAMES: Record<string, string> = {
  control: "control",
  ctrl: "control",
  shift: "shift",
  alt: "alt",
  option: "alt",
  space: "space",
  enter: "enter",
  escape: "escape",
  backspace: "backspace",
  tab: "tab",
  delete: "delete",
  insert: "insert",
  home: "home",
  end: "end",
  pageup: "pageup",
  pagedown: "pagedown",
};

/** Keys drawn as a symbol, the same in every language. */
const KEY_SYMBOLS: Record<string, string> = {
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
};

/**
 * The keys of `keys` (`Control+Shift+KeyP`), one label each: `Ctrl`, `Maj`,
 * `P` in French, on the keyboard of `system`. A key the list does not know keeps the
 * core's name.
 */
export function keyLabels(keys: string, system: KeySystem): string[] {
  return keys
    .split("+")
    .map((key) => key.trim())
    .filter((key) => key !== "")
    .map((key) => {
      if (/^(super|win|meta|command|cmd)$/i.test(key)) return SUPER_KEY_NAMES[system];
      const lower = key.toLowerCase();
      if (Object.hasOwn(KEY_NAMES, lower)) return msg(`keys-name-${KEY_NAMES[lower]}`);
      if (Object.hasOwn(KEY_SYMBOLS, lower)) return KEY_SYMBOLS[lower];
      const letter = /^Key([A-Z])$/.exec(key);
      if (letter) return letter[1];
      const digit = /^Digit(\d)$/.exec(key);
      if (digit) return digit[1];
      const pad = /^Numpad(\d)$/.exec(key);
      if (pad) return msg("keys-numpad", { digit: pad[1] });
      return key;
    });
}
