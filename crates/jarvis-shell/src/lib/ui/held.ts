/**
 * Stops an Enter that the keyboard repeats while it is held
 * (`KeyboardEvent.repeat`, W3C UI Events): a key held on one screen must not
 * press what the next one shows. Listened to on the way down (capture), before
 * a button's own press.
 */
export function stopHeldEnter(event: KeyboardEvent): void {
  if (event.key !== "Enter" || !event.repeat) return;
  event.preventDefault();
  event.stopPropagation();
}
