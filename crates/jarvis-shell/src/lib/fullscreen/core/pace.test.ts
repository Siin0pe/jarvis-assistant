// @vitest-environment happy-dom
// The central core at rest draws 30 frames a second, as in every state that
// moves (JAR-226: 10 a second made its slow rings step), and draws nothing
// while its frame does not change, as on a demo stopped at `&t=`.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { HudStore } from "../../stores/hud.svelte";
import { render } from "../../ui/test/mount";
import CentralCore from "./CentralCore.svelte";
import { FRAME_MS } from "./frames";

/** The canvas's paints: each frame drawn clears the canvas once. */
let paints = 0;

beforeEach(() => {
  paints = 0;
  // happy-dom has no 2D context: one that counts the frames and draws nothing.
  const context = new Proxy(
    {},
    {
      get: (_, name) => (name === "clearRect" ? () => void paints++ : () => {}),
      set: () => true,
    },
  );
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(context as CanvasRenderingContext2D);
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"],
  });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("the central core's pace", () => {
  it("draws 30 frames a second at rest", () => {
    const store = new HudStore({ now: () => performance.now() });
    const root = render(CentralCore, { store });
    expect(root.querySelector(".mode-rest")).not.toBeNull();
    const first = paints;
    vi.advanceTimersByTime(1_000);
    const drawn = paints - first;
    expect(drawn).toBeGreaterThanOrEqual(1_000 / FRAME_MS - 2);
    expect(drawn).toBeLessThanOrEqual(1_000 / FRAME_MS + 1);
  });

  it("draws nothing anew while the frame does not change", () => {
    const store = new HudStore({ now: () => 5_000 });
    render(CentralCore, { store });
    expect(paints).toBe(1);
    vi.advanceTimersByTime(1_000);
    expect(paints).toBe(1);
  });
});
