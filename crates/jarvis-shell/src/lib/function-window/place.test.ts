// A function's window takes the room it is given and stays whole inside the
// full screen.
import { describe, expect, it } from "vitest";
import { fit, GAP, inside } from "./place";

const ROOM = { width: 1440, height: 900 };
const WANTED = { width: 400, height: 640 };
const SIZE = fit(ROOM, WANTED);

describe("inside and fit", () => {
  it("keeps a window moved past an edge inside the full screen", () => {
    expect(inside({ x: -300, y: 5000 }, SIZE, ROOM)).toEqual({ x: GAP, y: ROOM.height - SIZE.height - GAP });
  });

  it("shrinks the window to a small full screen, never past it", () => {
    expect(SIZE).toEqual(WANTED);
    expect(fit({ width: 400, height: 300 }, WANTED)).toEqual({ width: 400 - 2 * GAP, height: 300 - 2 * GAP });
  });
});
