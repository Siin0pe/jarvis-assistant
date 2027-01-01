import { describe, expect, it } from "vitest";
import {
  advance,
  fade,
  followsLevel,
  FRAME_MS,
  frameAt,
  MAX_STEP_MS,
  startSpin,
  type OrbInput,
} from "./motion";
import { ORB_STATES, type OrbState } from "./state";

const input = (state: OrbState, more: Partial<OrbInput> = {}): OrbInput => ({
  state,
  level: 0,
  still: false,
  ...more,
});

describe("the orb's frame", () => {
  it("is the same at the same instant: a capture at &t= is repeatable", () => {
    for (const state of ORB_STATES) {
      expect(frameAt(12_345, input(state))).toEqual(frameAt(12_345, input(state)));
    }
  });

  it("the arc turns faster while thinking than listening, and slowest at rest", () => {
    // 100 ms backwards: 360° / 2.5 s, / 12 s, / 30 s.
    expect(frameAt(100, input("thinking")).arcDeg).toBeCloseTo(-14.4);
    expect(frameAt(100, input("listening")).arcDeg).toBeCloseTo(-3);
    expect(frameAt(100, input("rest")).arcDeg).toBeCloseTo(-1.2);
  });

  it("breathes when paused: the heart and every line together, once in 6 s", () => {
    const low = frameAt(6_000, input("paused"));
    const high = frameAt(9_000, input("paused"));
    expect(new Set(high.pulse).size).toBe(1);
    expect(low.pulse[0]).toBeCloseTo(0.4);
    expect(high.pulse[0]).toBeCloseTo(1);
    expect(low.core).toBeCloseTo(0.21);
    expect(high.core).toBeCloseTo(0.36);
    // The arc stays where it was; the ticks turn, three times slower than at rest.
    expect(high.arcDeg).toBe(low.arcDeg);
    expect(high.ticksDeg - low.ticksDeg).toBeCloseTo(9);
  });

  it("the spectrum follows the microphone while listening, and Jarvis's voice while speaking", () => {
    expect(followsLevel("listening")).toBe("input");
    expect(followsLevel("speaking")).toBe("output");
    expect(followsLevel("thinking")).toBeNull();
    expect(frameAt(0, input("listening", { level: 0 })).reach).toBeCloseTo(0.25);
    expect(frameAt(0, input("listening", { level: 100 })).reach).toBeCloseTo(1);
    expect(frameAt(0, input("speaking", { level: 60 })).reach).toBeCloseTo(0.7);
    expect(frameAt(0, input("thinking", { level: 100 })).reach).toBe(1);
  });

  it("the spectrum's outline drifts at rest, into another shape minutes later", () => {
    const now = frameAt(600_000, input("rest")).rays;
    const later = frameAt(900_000, input("rest")).rays;
    expect(now).toHaveLength(24);
    expect(Math.max(...now.map((r, i) => Math.abs(r - later[i])))).toBeGreaterThan(0.03);
    expect(Math.max(...now.map((r) => Math.abs(r - 1)))).toBeGreaterThan(0.05);
  });

  it("keeps the mockup's outline with less motion", () => {
    expect(frameAt(600_000, input("paused", { still: true })).rays.every((r) => r === 1)).toBe(true);
    expect(frameAt(600_000, input("rest", { still: true })).rays.every((r) => r === 1)).toBe(true);
  });

  it("drift keeps each state's strengths and pulse range", () => {
    for (const state of ORB_STATES) {
      for (let t = 0; t < 3_600_000; t += 97_000) {
        const f = frameAt(t, input(state));
        const still = frameAt(t, input(state, { still: true }));
        expect(f.spectrum).toBe(still.spectrum);
        // A paused heart breathes around its strength, a waking one fills
        // up to it from half; every other holds it.
        if (state === "paused" || state === "down") expect(Math.abs(f.core - still.core)).toBeLessThanOrEqual(0.1);
        else if (state === "waking") {
          expect(f.core).toBeLessThanOrEqual(still.core + 1e-9);
          expect(f.core).toBeGreaterThanOrEqual(still.core / 2 - 1e-9);
        } else expect(f.core).toBe(still.core);
        for (const p of f.pulse) {
          expect(p).toBeGreaterThanOrEqual(0.2 - 1e-9);
          expect(p).toBeLessThanOrEqual(1);
        }
      }
    }
  });

  it("waking, a light runs round the spectrum once in 1.6 s", () => {
    const longest = (t: number) => {
      const { rays } = frameAt(t, input("waking"));
      return rays.indexOf(Math.max(...rays));
    };
    // The light's head on the first line, then a quarter of a turn later.
    expect(longest(0)).toBe(0);
    expect(longest(400)).toBe(6);
    expect(longest(1_600)).toBe(0);
    const { rays } = frameAt(0, input("waking"));
    expect(Math.min(...rays)).toBeCloseTo(0.25);
    expect(Math.max(...rays)).toBeCloseTo(1);
  });

  it("the heart beats only while speaking, up to 1.06", () => {
    expect(frameAt(0, input("speaking")).scale).toBeCloseTo(1);
    expect(frameAt(500, input("speaking")).scale).toBeCloseTo(1.06);
    expect(frameAt(500, input("listening")).scale).toBe(1);
  });

  it("the spectrum pulses from 0.2 to 1, slower at rest", () => {
    expect(frameAt(0, input("listening")).pulse[0]).toBeCloseTo(0.2);
    expect(frameAt(600, input("listening")).pulse[0]).toBeCloseTo(1);
    expect(frameAt(600, input("rest")).pulse[0]).toBeLessThan(0.5);
    expect(frameAt(2_000, input("rest")).pulse[0]).toBeCloseTo(1);
  });

  it("with less motion, one still frame per state, whatever the time and the levels", () => {
    for (const state of ORB_STATES) {
      const still = { still: true, level: 90 };
      expect(frameAt(0, input(state, still))).toEqual(frameAt(4_321, input(state, still)));
      expect(frameAt(4_321, input(state, still)).scale).toBe(1);
    }
    // Thinking still differs from rest by the arc's place, not only its strength.
    expect(frameAt(0, input("thinking", { still: true })).arcDeg).not.toBe(
      frameAt(0, input("rest", { still: true })).arcDeg,
    );
  });
});

describe("the orb's angles from frame to frame", () => {
  it("start where a capture at the same instant draws them", () => {
    const spin = startSpin(12_345, "thinking");
    const frame = frameAt(12_345, input("thinking"));
    expect(spin.ticksDeg).toBeCloseTo(frame.ticksDeg);
    expect(spin.arcDeg).toBeCloseTo(frame.arcDeg);
  });

  it("turn on from where they were when the state changes speed", () => {
    const resting = advance(startSpin(10_000, "rest"), 10_033, "rest");
    const thinking = advance(resting, 10_066, "thinking");
    // 33 ms at thinking's speed: 360° / 2.5 s, backwards.
    expect(thinking.arcDeg - resting.arcDeg).toBeCloseTo(-4.752);
  });

  it("turn by one frame when the clock jumps, and never back", () => {
    const spin = startSpin(1_000, "rest");
    const jumped = advance(spin, 1_765_000_000_000, "rest");
    expect(jumped.ticksDeg - spin.ticksDeg).toBeCloseTo((FRAME_MS * 360) / 40_000);
    expect(advance(spin, 1_000 + MAX_STEP_MS, "rest").ticksDeg - spin.ticksDeg).toBeCloseTo(
      (MAX_STEP_MS * 360) / 40_000,
    );
    expect(advance(spin, 500, "rest").ticksDeg).toBe(spin.ticksDeg);
  });

  it("keep the pulses' time when the clock jumps", () => {
    const spin = startSpin(1_000, "listening");
    const jumped = advance(spin, 1_765_000_012_345, "listening");
    expect(frameAt(1_765_000_012_345, input("listening"), jumped).pulse).toEqual(
      frameAt(1_000 + FRAME_MS, input("listening")).pulse,
    );
  });

  it("keep the arc where it was while paused, and turn the ticks on, slower", () => {
    const spin = advance(startSpin(0, "listening"), 5_000, "listening");
    const paused = advance(spin, 5_100, "paused");
    expect(paused.arcDeg).toBe(spin.arcDeg);
    expect(frameAt(5_100, input("paused"), paused).arcDeg).toBe(spin.arcDeg);
    expect(paused.ticksDeg - spin.ticksDeg).toBeCloseTo((100 * 360) / 120_000);
  });
});

describe("the fade from one state to the next", () => {
  const rest = frameAt(600, input("rest"));
  const listening = frameAt(600, input("listening", { level: 100 }));

  it("starts on the old state's look and ends on the new one's", () => {
    expect(fade(rest, listening, 0).core).toBeCloseTo(rest.core);
    expect(fade(rest, listening, 0).reach).toBeCloseTo(rest.reach);
    expect(fade(rest, listening, 1)).toEqual(listening);
    expect(fade(rest, listening, 7)).toEqual(listening);
  });

  it("fades the outline too", () => {
    const from = frameAt(600_000, input("rest"));
    const to = frameAt(600_000, input("paused"));
    expect(fade(from, to, 0).rays).toEqual(from.rays);
    expect(fade(from, to, 1).rays).toEqual(to.rays);
  });

  it("passes through every value in between", () => {
    const half = fade(rest, listening, 0.5);
    expect(half.core).toBeCloseTo((rest.core + listening.core) / 2);
    expect(half.spectrum).toBeCloseTo((rest.spectrum + listening.spectrum) / 2);
  });
});
