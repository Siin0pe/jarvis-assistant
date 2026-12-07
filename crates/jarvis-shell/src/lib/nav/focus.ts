// Moves the keyboard focus to a screen's heading when the screen opens, so
// a screen reader says where the user landed and Tab starts from there.

/** Svelte action: focuses `node` once it is in the page. */
export function focusOnMount(node: HTMLElement): void {
  node.focus({ preventScroll: true });
}
