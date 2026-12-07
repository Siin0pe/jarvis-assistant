// Where the keyboard focus goes once a row of a list is taken off (JAR-155):
// it stays in the list, so the user goes on from where they were.

/**
 * Focuses, under `list`, the `items` control that took the place of the one
 * at `index`, or the one before it when that was the last, or `fallback`
 * when none is left.
 */
export function focusAfterRemoval(list: HTMLElement, items: string, index: number, fallback: string): void {
  const left = list.querySelectorAll<HTMLElement>(items);
  (left[Math.min(index, left.length - 1)] ?? list.querySelector<HTMLElement>(fallback))?.focus();
}
