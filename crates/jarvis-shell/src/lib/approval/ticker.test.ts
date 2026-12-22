// The animation's last frame is always drawn, even when it comes less than
// a frame after the one before: a card stopped just short of its end would
// stay in the page, unseen and in the way.
import { afterEach, expect, it, vi } from "vitest";
import { Ticker } from "./ticker.svelte";

afterEach(() => vi.unstubAllGlobals());

it("ends on a time past the end, on a screen faster than 30 frames per second", () => {
  let frame: FrameRequestCallback | null = null;
  vi.stubGlobal("requestAnimationFrame", (next: FrameRequestCallback) => ((frame = next), 1));
  let ms = 0;
  const ticker = new Ticker({ now: () => ms });
  ticker.runUntil(110);
  // 240 frames per second, until the ticker asks for no more.
  while (frame !== null) {
    const draw: FrameRequestCallback = frame;
    frame = null;
    ms += 1000 / 240;
    draw(ms);
  }
  expect(ticker.now).toBeGreaterThanOrEqual(110);
});
