// Moves the keyboard focus to a screen's heading when the screen opens, so
// a screen reader says where the user landed and Tab starts from there.

/** Svelte action: focuses `node` once it is in the page. */
export function focusOnMount(node: HTMLElement): void {
  node.focus({ preventScroll: true });
}

/**
 * `focusOnMount` for a node that may arrive once an approval card has: the
 * card, a dialog, keeps the focus.
 */
export function focusOnMountOutsideDialog(node: HTMLElement): void {
  if (document.activeElement?.closest("[role=dialog]") == null) focusOnMount(node);
}

const TEXT_FIELD_TYPES = new Set(["text", "password", "search", "number"]);

/**
 * Leaves a non-empty text field on Escape, so the first press only takes the
 * focus away and the next closes the screen. Returns whether it did.
 */
export function leaveFilledField(event: KeyboardEvent): boolean {
  if (event.key !== "Escape") return false;
  const target = event.target;
  if (target instanceof HTMLTextAreaElement) {
    if (target.value === "") return false;
    target.blur();
    return true;
  }
  if (!(target instanceof HTMLInputElement) || !TEXT_FIELD_TYPES.has(target.type) || target.value === "") return false;
  target.blur();
  return true;
}
