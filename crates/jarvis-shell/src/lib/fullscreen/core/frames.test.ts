import { describe, expect, it } from "vitest";
import { FRAME_MS, runFrames, type FrameHost } from "./frames";

/** A 60 Hz screen's repaint period. */
const REPAINT_60_MS = 1_000 / 60;

/** The gaps between successive times. */
const diffs = (times: number[]): number[] => times.slice(1).map((t, i) => t - times[i]);

/**
 * A host whose time and visibility the test drives: a screen at `hz`, and
 * timers that fire `lateMs` after their time, as on a loaded machine.
 */
function fakeHost({ hz = 60, lateMs = 0 }: { hz?: number; lateMs?: number } = {}) {
  let now = 0;
  let ids = 0;
  let hidden = false;
  let listener: (() => void) | null = null;
  let lastRepaint = 0;
  let stalledUntil = 0;
  const timers = new Map<number, { at: number; run: () => void }>();
  const frames = new Map<number, (at: number) => void>();
  const host: FrameHost = {
    now: () => now,
    setTimer: (run, ms) => {
      timers.set(++ids, { at: now + ms + lateMs, run });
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
    /** Moves time on by `ms`, 0.1 ms at a time, running timers due and a repaint every 1/`hz` s. */
    advance(ms: number) {
      const end = now + ms;
      for (; now < end; now = Math.round((now + 0.1) * 10) / 10) {
        for (const [id, t] of [...timers]) {
          if (t.at <= now) {
            timers.delete(id);
            t.run();
          }
        }
        // One repaint every 1/hz s, its frames given the repaint's time.
        const repaint = Math.floor(now / (1_000 / hz));
        if (repaint !== lastRepaint && now >= stalledUntil) {
          lastRepaint = repaint;
          const due = [...frames.values()];
          frames.clear();
          for (const run of due) run(now);
        }
      }
    },
    /** Holds every repaint for `ms`, as a busy main thread does. */
    stall(ms: number) {
      stalledUntil = now + ms;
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

  it("draws 30 frames a second by default, on every other repaint of a 60 Hz screen (JAR-226)", () => {
    const f = fakeHost({ hz: 60, lateMs: 5 });
    const at: number[] = [];
    runFrames(() => void at.push(f.host.now()), undefined, f.host);
    f.advance(10_000);
    const g = diffs(at.slice(1));
    expect(at.length).toBeGreaterThanOrEqual(299);
    expect(at.length).toBeLessThanOrEqual(301);
    expect(Math.min(...g)).toBeGreaterThanOrEqual(33);
    expect(Math.max(...g)).toBeLessThanOrEqual(34);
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

  /** The gaps between the draws of `ms` of a loop at `intervalMs` on `host`. */
  function gaps(f: ReturnType<typeof fakeHost>, intervalMs: number, ms: number): number[] {
    const at: number[] = [];
    runFrames(() => void at.push(f.host.now()), intervalMs, f.host);
    f.advance(ms);
    return diffs(at.slice(1));
  }

  it("draws on every other repaint of a 60 Hz screen, even when its timers wake late (JAR-193)", () => {
    for (const lateMs of [0, 5, 12]) {
      const g = gaps(fakeHost({ hz: 60, lateMs }), FRAME_MS, 60_000);
      expect(Math.max(...g), `timers ${lateMs} ms late`).toBeLessThanOrEqual(34);
      expect(Math.min(...g), `timers ${lateMs} ms late`).toBeGreaterThanOrEqual(33);
    }
  });

  it("keeps an even cadence on a 144 Hz screen: every 4 or 5 repaints, never fewer or more (JAR-193)", () => {
    const g = gaps(fakeHost({ hz: 144, lateMs: 5 }), FRAME_MS, 60_000);
    expect(Math.max(...g)).toBeLessThanOrEqual(35);
    expect(Math.min(...g)).toBeGreaterThanOrEqual(27);
    expect(g.reduce((a, b) => a + b, 0) / g.length).toBeCloseTo(FRAME_MS, 0);
  });

  it("draws at rest every 100 ms, on a repaint, even with late timers", () => {
    const g = gaps(fakeHost({ hz: 60, lateMs: 12 }), 100, 10_000);
    expect(Math.max(...g)).toBeLessThanOrEqual(101);
    expect(Math.min(...g)).toBeGreaterThanOrEqual(99);
  });

  it("after a stall, starts the cadence again rather than catch up under the interval (§6.5)", () => {
    const f = fakeHost({ hz: 60 });
    const at: number[] = [];
    let stallMs = 0;
    runFrames(
      () => {
        at.push(f.host.now());
        // Right after this frame, the main thread holds every repaint.
        if (stallMs > 0) f.stall(stallMs);
        stallMs = 0;
      },
      FRAME_MS,
      f.host,
    );
    f.advance(1_000);
    // The next frame, due in 33 ms, comes late by up to one interval and more.
    for (const late of [8, 20, 25, 30, 40]) {
      stallMs = FRAME_MS + late;
      f.advance(1_000);
    }
    // Never two frames on neighbouring repaints: at most half a repaint
    // under the interval, as the repaint after a stall falls off the grid.
    expect(Math.min(...diffs(at))).toBeGreaterThanOrEqual(FRAME_MS - REPAINT_60_MS / 2);
  });
});
