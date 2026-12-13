import { describe, expect, it } from "vitest";
import {
  BAR_COUNT,
  BAR_PHASES,
  advance,
  barLength,
  frameOf,
  sameFrame,
  startMotion,
  stillFrame,
} from "./motion";

describe("motion", () => {
  it("turns r1 once in 180 s and r2 once in 60 s the other way", () => {
    let m = startMotion("listening", 0);
    for (let t = 0; t <= 30_000; t += 33) m = advance(m, "listening", 0, t);
    m = advance(m, "listening", 0, 30_000);
    expect(m.r1).toBeCloseTo(60, 6);
    expect(m.r2).toBeCloseTo(-180, 6);
  });

  it("starts a page opened at t at the voice's level, so a stopped clock shows it", () => {
    expect(frameOf(startMotion("listening", 0, 100), "listening").length[0]).toBeCloseTo(barLength(0) * 1.5, 2);
    expect(startMotion("thinking", 0, 100).level).toBe(0);
  });

  it("starts a page opened at t where a core always in that state would be", () => {
    const m = startMotion("listening", 45_000);
    expect(m.r1).toBeCloseTo(90);
    expect(m.r2).toBeCloseTo(-270);
  });

  it("speeds the arcs up while thinking without a jump", () => {
    let m = startMotion("listening", 0);
    let before = m.r2;
    let largest = 0;
    for (let t = 33; t <= 3_000; t += 33) {
      m = advance(m, "thinking", 0, t);
      largest = Math.max(largest, Math.abs(m.r2 - before));
      before = m.r2;
    }
    // At 4.8 times its speed, r2 moves 0.95° per frame: never more.
    expect(largest).toBeLessThan(0.96);
    expect(m.speed.r2).toBeCloseTo(4.8, 2);
  });

  it("keeps a calm of its own when paused: the arcs stop, the graduations turn slowly, the spectrum breathes", () => {
    let m = startMotion("paused", 12_000);
    const first = frameOf(m, "paused");
    for (let t = 12_033; t <= 15_000; t += 33) m = advance(m, "paused", 0, t);
    const later = frameOf(m, "paused");
    expect(later.r2).toBe(first.r2);
    expect(later.sweep).toBe(first.sweep);
    // 3 s at one turn in 540 s.
    expect(later.r1 - first.r1).toBeCloseTo(2, 1);
    // Every bar breathes at once, half a breath later at its other end.
    expect(new Set(later.opacity).size).toBe(1);
    expect(Math.abs(later.opacity[0] - first.opacity[0])).toBeGreaterThan(0.1);
  });

  it("stands still when the clock stops", () => {
    const m = startMotion("listening", 10_000);
    expect(advance(m, "listening", 50, 10_000)).toMatchObject({ r1: m.r1, r2: m.r2 });
  });

  it("draws the same frame for the same instant", () => {
    const a = frameOf(advance(startMotion("speaking", 1_000), "speaking", 70, 1_500), "speaking");
    const b = frameOf(advance(startMotion("speaking", 1_000), "speaking", 70, 1_500), "speaking");
    expect(a).toEqual(b);
    expect(sameFrame(a, b)).toBe(true);
    const later = frameOf(
      advance(advance(startMotion("speaking", 1_000), "speaking", 70, 1_500), "speaking", 70, 1_533),
      "speaking",
    );
    expect(sameFrame(a, later)).toBe(false);
  });

  it("stretches the spectrum with the level it follows, and only that one", () => {
    const run = (mode: "listening" | "thinking", level: number) => {
      let m = startMotion(mode, 0);
      for (let t = 33; t <= 1_000; t += 33) m = advance(m, mode, level, t);
      return m;
    };
    const loud = run("listening", 100);
    const silent = run("listening", 0);
    expect(frameOf(loud, "listening").length[0]).toBeCloseTo(barLength(0) * 1.5, 2);
    expect(frameOf(silent, "listening").length[0]).toBeCloseTo(barLength(0) * 0.5, 2);
    const thinking = run("thinking", 100);
    expect(frameOf(thinking, "thinking").length[0]).toBe(barLength(0));
  });

  it("beats only while Jarvis speaks", () => {
    const m = startMotion("speaking", 500);
    expect(frameOf(m, "speaking").scale).toBeCloseTo(1.06);
    expect(frameOf(m, "listening").scale).toBe(1);
  });

  it("pulses each bar between the state's two opacities", () => {
    const f = frameOf(startMotion("rest", 2_000), "rest");
    expect(f.opacity).toHaveLength(BAR_PHASES);
    expect(f.length).toHaveLength(BAR_COUNT);
    for (const o of f.opacity) {
      expect(o).toBeGreaterThanOrEqual(0.1);
      expect(o).toBeLessThanOrEqual(0.35);
    }
  });

  it("draws a still frame without motion", () => {
    const f = stillFrame("speaking");
    expect(f).toMatchObject({ r1: 0, r2: 0, sweep: 0, scale: 1 });
    expect(new Set(f.opacity).size).toBe(1);
  });
});

describe("drift", () => {
  const MODES = ["rest", "listening", "thinking", "speaking", "waiting"] as const;
  const gap = (a: number[], b: number[]) => Math.max(...a.map((x, i) => Math.abs(x - b[i])));

  it("bends the spectrum's outline at rest, into another shape minutes later", () => {
    const now = frameOf(startMotion("rest", 600_000), "rest");
    const later = frameOf(startMotion("rest", 900_000), "rest");
    expect(now.shape).toHaveLength(BAR_COUNT);
    expect(gap(now.shape, now.shape.map(() => 1))).toBeGreaterThan(0.05);
    expect(gap(now.shape, later.shape)).toBeGreaterThan(0.03);
  });

  it("keeps each state's speeds, opacities and beat: a state reads as itself", async () => {
    const { MODE_MOTION } = await import("./motion");
    for (const mode of MODES) {
      const m = MODE_MOTION[mode];
      for (let t = 0; t < 3_600_000; t += 97_000) {
        const motion = startMotion(mode, t);
        expect(motion.speed).toEqual({ r1: m.r1, r2: m.r2, sweep: m.sweep });
        const f = frameOf(motion, mode);
        for (const o of f.opacity) {
          expect(o).toBeGreaterThanOrEqual(m.opacity[0]);
          expect(o).toBeLessThanOrEqual(m.opacity[1]);
        }
        for (const s of f.shape) expect(Math.abs(s - 1)).toBeLessThanOrEqual(0.35 * m.drift + 1e-3);
      }
    }
  });

  it("draws the mockup's outline with less motion", () => {
    expect(stillFrame("rest").shape.every((s) => s === 1)).toBe(true);
    expect(stillFrame("paused").shape.every((s) => s === 1)).toBe(true);
  });

  it("eases the outline into a new state's strength, without a jump", () => {
    let m = startMotion("rest", 600_000);
    let before = frameOf(m, "rest").shape;
    for (let t = 600_033; t < 602_000; t += 33) {
      m = advance(m, "waiting", 0, t);
      const now = frameOf(m, "waiting").shape;
      expect(gap(before, now)).toBeLessThan(0.03);
      before = now;
    }
    expect(m.drift).toBeCloseTo(0.3, 2);
  });

  it("drifts by one late frame when the clock jumps", () => {
    const m = startMotion("rest", 1_000);
    const jumped = advance(m, "rest", 0, 1_765_000_000_000);
    expect(jumped.ms - m.ms).toBeLessThanOrEqual(250);
  });
});

describe("pace", () => {
  it("moves a long gap as one late frame, not as a jump", () => {
    const m = startMotion("listening", 0);
    const after = advance(m, "listening", 0, 60_000);
    expect(Math.abs(after.r2 - m.r2)).toBeLessThan(2);
  });
});
