// Where a function's window sits over the full screen: it opens in its place
// beside the core (`fullscreen/geometry.ts`) and goes where the user moves it,
// kept inside the full screen.

/** A point of the full screen, in px from its top left corner. */
export interface Point {
  x: number;
  y: number;
}

/** A size, in px. */
export interface Size {
  width: number;
  height: number;
}

/** The gap between a window and the full screen's edge (`--space-12`). */
export const GAP = 12;

/** How far an arrow key moves a window (`--space-16`). */
export const KEY_STEP = 16;

/** The window's size on a full screen of `room`: `wanted`, or the room less the gaps. */
export function fit(room: Size, wanted: Size): Size {
  return {
    width: Math.max(0, Math.min(wanted.width, room.width - 2 * GAP)),
    height: Math.max(0, Math.min(wanted.height, room.height - 2 * GAP)),
  };
}

/** `point` moved so a window of `size` stays whole inside `room`, `GAP` from its edges. */
export function inside(point: Point, size: Size, room: Size): Point {
  const keep = (value: number, length: number, total: number) =>
    Math.round(Math.max(GAP, Math.min(value, total - length - GAP)));
  return { x: keep(point.x, size.width, room.width), y: keep(point.y, size.height, room.height) };
}
