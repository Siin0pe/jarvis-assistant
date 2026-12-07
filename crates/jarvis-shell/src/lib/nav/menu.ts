// The keyboard in a side menu (JAR-150): the arrows move the focus from
// entry to entry, wrapping at the ends, Home and End go to the first and
// the last. Enter or Space then opens the entry, as any button.

const MENU_KEYS = new Set(["ArrowDown", "ArrowUp", "Home", "End"]);

/** Whether `key` moves the focus in a menu. */
export function isMenuKey(key: string): boolean {
  return MENU_KEYS.has(key);
}

/** The entry `key` moves the focus to, or `null` when the key is not the menu's. */
export function menuTarget(key: string, index: number, count: number): number | null {
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
      return (index + 1) % count;
    case "ArrowUp":
      return (index - 1 + count) % count;
    case "Home":
      return 0;
    case "End":
      return count - 1;
    default:
      return null;
  }
}
