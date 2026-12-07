import { describe, expect, it } from "vitest";
import { followsLevel, frameAt, moves, type OrbInput } from "./motion";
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

  it("stands still when paused", () => {
    const a = frameAt(1_000, input("paused"));
    const b = frameAt(7_777, input("paused"));
    expect(a).toEqual(b);
    expect(a.pulse.every((p) => p === 1)).toBe(true);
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

  it("only a paused orb, or less motion, stands still: the frame loop stops", () => {
    expect(moves("paused", false)).toBe(false);
    expect(moves("rest", true)).toBe(false);
    expect(moves("rest", false)).toBe(true);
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
