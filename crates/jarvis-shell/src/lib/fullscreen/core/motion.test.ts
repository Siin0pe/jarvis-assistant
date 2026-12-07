import { describe, expect, it } from "vitest";
import {
  BAR_COUNT,
  R1_SPEED,
  R2_SPEED,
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
    expect(R1_SPEED).toBeCloseTo(360 / 180_000);
    expect(R2_SPEED).toBeCloseTo(-360 / 60_000);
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

  it("stands still when paused, and when the clock stops", () => {
    let m = advance(startMotion("paused", 10_000), "paused", 0, 20_000);
    expect(m.r1).toBe(startMotion("paused", 10_000).r1);
    m = startMotion("listening", 10_000);
    expect(advance(m, "listening", 50, 10_000)).toMatchObject({ r1: m.r1, r2: m.r2 });
  });

  it("draws the same frame for the same instant", () => {
    const a = frameOf(advance(startMotion("speaking", 1_000), "speaking", 70, 1_500), "speaking");
    const b = frameOf(advance(startMotion("speaking", 1_000), "speaking", 70, 1_500), "speaking");
    expect(a).toEqual(b);
    expect(sameFrame(a, b)).toBe(true);
    const later = frameOf(advance(startMotion("speaking", 1_000), "speaking", 70, 1_533), "speaking");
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
    expect(f.opacity).toHaveLength(BAR_COUNT);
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

describe("pace", () => {
  it("draws 30 frames a second when the core moves fast, 10 at rest, none when paused", async () => {
    const { MODE_MOTION } = await import("./motion");
    const { FRAME_MS } = await import("./frames");
    expect(MODE_MOTION.listening.frameMs).toBe(FRAME_MS);
    expect(MODE_MOTION.rest.frameMs).toBe(100);
    expect(MODE_MOTION.paused.frameMs).toBeNull();
  });

  it("moves a long gap as one late frame, not as a jump", () => {
    const m = startMotion("listening", 0);
    const after = advance(m, "listening", 0, 60_000);
    expect(Math.abs(after.r2 - m.r2)).toBeLessThan(2);
  });
});
