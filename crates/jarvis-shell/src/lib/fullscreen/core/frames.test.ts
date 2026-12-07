import { describe, expect, it } from "vitest";
import { FRAME_MS, runFrames, type FrameHost } from "./frames";

/** A host whose time and visibility the test drives. */
function fakeHost() {
  let now = 0;
  let ids = 0;
  let hidden = false;
  let listener: (() => void) | null = null;
  let lastRepaint = 0;
  const timers = new Map<number, { at: number; run: () => void }>();
  const frames = new Map<number, () => void>();
  const host: FrameHost = {
    now: () => now,
    setTimer: (run, ms) => {
      timers.set(++ids, { at: now + ms, run });
      return ids;
    },
    clearTimer: (id) => void timers.delete(id),
    requestFrame: (run) => {
      frames.set(++ids, run);
      return ids;
    },
    cancelFrame: (id) => void frames.delete(id),
    hidden: () => hidden,
    onVisibility: (run) => {
      listener = run;
      return () => {
        listener = null;
      };
    },
  };
  return {
    host,
    /** Moves time on by `ms`, 1 ms at a time, running timers due and a repaint every 1/60 s. */
    advance(ms: number) {
      const end = now + ms;
      for (; now < end; now += 1) {
        for (const [id, t] of [...timers]) {
          if (t.at <= now) {
            timers.delete(id);
            t.run();
          }
        }
        // A 60 Hz screen: one repaint every 16.7 ms.
        const repaint = Math.floor(now / (1_000 / 60));
        if (repaint !== lastRepaint) {
          lastRepaint = repaint;
          const due = [...frames.values()];
          frames.clear();
          for (const run of due) run();
        }
      }
    },
    setHidden(value: boolean) {
      hidden = value;
      listener?.();
    },
    idle: () => timers.size === 0 && frames.size === 0,
    listening: () => listener !== null,
  };
}

describe("runFrames", () => {
  it("never draws more than 30 frames a second", () => {
    const f = fakeHost();
    let drawn = 0;
    runFrames(() => void drawn++, 0, f.host);
    f.advance(1_000);
    expect(drawn).toBeLessThanOrEqual(31);
    expect(drawn).toBeGreaterThanOrEqual(28);
    expect(FRAME_MS).toBeCloseTo(33.3, 1);
  });

  it("draws at the slower pace asked for", () => {
    const f = fakeHost();
    let drawn = 0;
    runFrames(() => void drawn++, 100, f.host);
    f.advance(1_000);
    expect(drawn).toBeLessThanOrEqual(11);
    expect(drawn).toBeGreaterThanOrEqual(10);
  });

  it("draws nothing while the window is hidden, and starts again when shown", () => {
    const f = fakeHost();
    let drawn = 0;
    runFrames(() => void drawn++, 100, f.host);
    f.setHidden(true);
    expect(f.idle()).toBe(true);
    f.advance(1_000);
    expect(drawn).toBe(1);
    f.setHidden(false);
    expect(drawn).toBe(2);
  });

  it("stops for good, its listener removed", () => {
    const f = fakeHost();
    let drawn = 0;
    const stop = runFrames(() => void drawn++, 100, f.host);
    stop();
    f.advance(1_000);
    expect(drawn).toBe(1);
    expect(f.idle()).toBe(true);
    expect(f.listening()).toBe(false);
  });

  it("stops for good when draw returns false, at once or later", () => {
    const at = fakeHost();
    let drawn = 0;
    runFrames(() => (drawn++, false), 100, at.host);
    at.advance(1_000);
    expect(drawn).toBe(1);
    expect(at.idle()).toBe(true);
    expect(at.listening()).toBe(false);

    const later = fakeHost();
    drawn = 0;
    runFrames(() => ++drawn < 3, 100, later.host);
    later.advance(1_000);
    later.setHidden(true);
    later.setHidden(false);
    expect(drawn).toBe(3);
    expect(later.idle()).toBe(true);
    expect(later.listening()).toBe(false);
  });
});
