// Where a function's window sits over the full screen: beside its icon
// the first time, on the room's side of the bar, then where the user
// left it, kept per function in the HUD's storage. Every place is kept
// inside the full screen, so a window moved on a large screen still shows
// whole on a smaller one.

import type { FunctionBar } from "../protocol/FunctionBar";
import type { PluginId } from "../protocol/PluginId";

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

/** A box of the full screen: the icon that opens a window. */
export type Box = Point & Size;

/** A window's size when the full screen has room for it. */
export const WINDOW_SIZE: Size = { width: 480, height: 440 };

/** The gap between an icon and its window, and between a window and the full screen's edge (`--space-12`). */
export const GAP = 12;

/** How far an arrow key moves a window (`--space-16`). */
export const KEY_STEP = 16;

/** The key of the places in the HUD's storage. */
export const PLACES_KEY = "jarvis.functionWindows";

/** The window's size on a full screen of `room`: its own, or the room less the gaps. */
export function fit(room: Size): Size {
  return {
    width: Math.max(0, Math.min(WINDOW_SIZE.width, room.width - 2 * GAP)),
    height: Math.max(0, Math.min(WINDOW_SIZE.height, room.height - 2 * GAP)),
  };
}

/** `point` moved so a window of `size` stays whole inside `room`, `GAP` from its edges. */
export function inside(point: Point, size: Size, room: Size): Point {
  const keep = (value: number, length: number, total: number) =>
    Math.round(Math.max(GAP, Math.min(value, total - length - GAP)));
  return { x: keep(point.x, size.width, room.width), y: keep(point.y, size.height, room.height) };
}

/**
 * Where a window opens the first time: beside its icon, toward the room,
 * its top on the icon's top on a side bar, centred under the icon on the
 * top bar.
 */
export function besideIcon(side: FunctionBar, icon: Box, size: Size, room: Size): Point {
  const point: Point =
    side === "left"
      ? { x: icon.x + icon.width + GAP, y: icon.y }
      : side === "right"
        ? { x: icon.x - GAP - size.width, y: icon.y }
        : { x: icon.x + icon.width / 2 - size.width / 2, y: icon.y + icon.height + GAP };
  return inside(point, size, room);
}

/** A point read back from the storage, or `null` when it is not one. */
function readPoint(value: unknown): Point | null {
  if (typeof value !== "object" || value === null) return null;
  const { x, y, ...rest } = value as Record<string, unknown>;
  if (Object.keys(rest).length > 0) return null;
  return typeof x === "number" && Number.isFinite(x) && typeof y === "number" && Number.isFinite(y) ? { x, y } : null;
}

/**
 * The places the user left the windows in, by function. They live in the
 * HUD's own storage: where a window sits is the HUD's matter, not a
 * setting of Jarvis. A place that cannot be read is dropped, with a
 * warning, and its window opens beside its icon again.
 */
export class WindowPlaces {
  readonly #storage: Storage | null;
  readonly #places = new Map<PluginId, Point>();

  constructor(storage: Storage | null = globalThis.localStorage ?? null) {
    this.#storage = storage;
    let saved: unknown;
    try {
      saved = JSON.parse(storage?.getItem(PLACES_KEY) ?? "{}");
    } catch (e: unknown) {
      console.warn("the windows' places could not be read", e);
      return;
    }
    if (typeof saved !== "object" || saved === null || Array.isArray(saved)) {
      console.warn("the windows' places are not a table");
      return;
    }
    for (const [id, value] of Object.entries(saved)) {
      const point = readPoint(value);
      if (point === null) console.warn("a window's place could not be read", id);
      else this.#places.set(id as PluginId, point);
    }
  }

  /** Where the user left `plugin`'s window; `null` when never moved. */
  get(plugin: PluginId): Point | null {
    return this.#places.get(plugin) ?? null;
  }

  /** Keeps `plugin`'s window at `point`, for the next opening and the next start. */
  set(plugin: PluginId, point: Point): void {
    this.#places.set(plugin, point);
    try {
      this.#storage?.setItem(PLACES_KEY, JSON.stringify(Object.fromEntries(this.#places)));
    } catch (e: unknown) {
      console.warn("the window's place could not be kept", e);
    }
  }
}
