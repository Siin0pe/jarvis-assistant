// Where a function's window opens and stays: beside its icon, toward the
// room, whole inside the full screen, and where the user left it.
import { describe, expect, it, vi } from "vitest";
import type { PluginId } from "../protocol/PluginId";
import { besideIcon, fit, GAP, inside, PLACES_KEY, WINDOW_SIZE, WindowPlaces } from "./place";

const ROOM = { width: 1440, height: 900 };
const SIZE = fit(ROOM);
const REMINDERS = "jarvis.reminders" as PluginId;

/** A storage in memory, as `localStorage` behaves. */
function memory(saved: Record<string, string> = {}): Storage {
  const items = new Map(Object.entries(saved));
  return {
    get length() {
      return items.size;
    },
    clear: () => items.clear(),
    getItem: (key) => items.get(key) ?? null,
    key: (index) => [...items.keys()][index] ?? null,
    removeItem: (key) => void items.delete(key),
    setItem: (key, value) => void items.set(key, value),
  };
}

describe("besideIcon", () => {
  const icon = { x: 28, y: 400, width: 44, height: 44 };

  it("opens beside a left bar's icon, its top on the icon's", () => {
    expect(besideIcon("left", icon, SIZE, ROOM)).toEqual({ x: 28 + 44 + GAP, y: 400 });
  });

  it("opens to the left of a right bar's icon", () => {
    const right = { ...icon, x: 1368 };
    expect(besideIcon("right", right, SIZE, ROOM)).toEqual({ x: 1368 - GAP - SIZE.width, y: 400 });
  });

  it("opens centred under a top bar's icon", () => {
    const top = { x: 698, y: 24, width: 44, height: 44 };
    expect(besideIcon("top", top, SIZE, ROOM)).toEqual({ x: 720 - SIZE.width / 2, y: 24 + 44 + GAP });
  });

  it("stays whole on the screen when the icon is near an edge", () => {
    const low = { ...icon, y: 800 };
    expect(besideIcon("left", low, SIZE, ROOM).y).toBe(ROOM.height - SIZE.height - GAP);
  });
});

describe("inside and fit", () => {
  it("keeps a window moved past an edge inside the full screen", () => {
    expect(inside({ x: -300, y: 5000 }, SIZE, ROOM)).toEqual({ x: GAP, y: ROOM.height - SIZE.height - GAP });
  });

  it("shrinks the window to a small full screen, never past it", () => {
    expect(fit(ROOM)).toEqual(WINDOW_SIZE);
    expect(fit({ width: 400, height: 300 })).toEqual({ width: 400 - 2 * GAP, height: 300 - 2 * GAP });
  });
});

describe("WindowPlaces", () => {
  it("keeps where each window was left, for the next start", () => {
    const storage = memory();
    new WindowPlaces(storage).set(REMINDERS, { x: 300, y: 120 });
    expect(new WindowPlaces(storage).get(REMINDERS)).toEqual({ x: 300, y: 120 });
    expect(new WindowPlaces(storage).get("jarvis.files" as PluginId)).toBeNull();
  });

  it("drops a place it cannot read, and the window opens beside its icon", () => {
    const warn = vi.spyOn(console, "warn").mockImplementation(() => {});
    const saved = { [REMINDERS]: { x: "300", y: 1 }, "jarvis.files": { x: 1, y: 2, z: 3 }, "jarvis.mail": { x: 4, y: 5 } };
    const places = new WindowPlaces(memory({ [PLACES_KEY]: JSON.stringify(saved) }));
    expect(places.get(REMINDERS)).toBeNull();
    expect(places.get("jarvis.files" as PluginId)).toBeNull();
    expect(places.get("jarvis.mail" as PluginId)).toEqual({ x: 4, y: 5 });
    expect(new WindowPlaces(memory({ [PLACES_KEY]: "not json" })).get(REMINDERS)).toBeNull();
    expect(new WindowPlaces(memory({ [PLACES_KEY]: "[1]" })).get(REMINDERS)).toBeNull();
    expect(warn).toHaveBeenCalled();
    warn.mockRestore();
  });

  it("works without a storage", () => {
    const places = new WindowPlaces(null);
    places.set(REMINDERS, { x: 1, y: 2 });
    expect(places.get(REMINDERS)).toEqual({ x: 1, y: 2 });
  });
});
