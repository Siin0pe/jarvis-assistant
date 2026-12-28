// The names the HUD gives the keys, as a French keyboard shows them, one
// reading for every screen: the settings, the journey and the full screen's
// help never name the same key differently.

/** The system the HUD runs on, for the name of its Super key. */
export type KeySystem = "windows" | "macos" | "linux";

/** The Super key (the core's `Super`, `Meta`, `Command`), as each system names it. */
export const SUPER_KEY_NAMES: Record<KeySystem, string> = {
  windows: "Win",
  macos: "Cmd",
  linux: "Super",
};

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
 * `P`, on the keyboard of `system`. A key the list does not know keeps the
 * core's name.
 */
export function keyLabels(keys: string, system: KeySystem): string[] {
  return keys
    .split("+")
    .map((key) => key.trim())
    .filter((key) => key !== "")
    .map((key) => {
      if (/^(super|win|meta|command|cmd)$/i.test(key)) return SUPER_KEY_NAMES[system];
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
