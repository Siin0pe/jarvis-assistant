import { describe, expect, it } from "vitest";
import { BAR_COUNT, BAR_PHASES, frameOf, startMotion } from "./motion";
import { SIZE, paint, type Paint, type Palette } from "./paint";

/** A context that records what is drawn. */
function recorder() {
  const calls: string[] = [];
  const alphas: number[] = [];
  const g = {
    globalAlpha: 1,
    strokeStyle: "",
    fillStyle: "",
    lineWidth: 1,
    lineCap: "butt",
    lineDashOffset: 0,
  } as unknown as Paint & { globalAlpha: number };
  for (const name of ["setTransform", "clearRect", "save", "restore", "translate", "rotate", "beginPath", "moveTo", "lineTo", "arc", "fill", "setLineDash"]) {
    (g as unknown as Record<string, unknown>)[name] = (...args: unknown[]) => calls.push(`${name}(${args.join(",")})`);
  }
  (g as unknown as Record<string, unknown>).stroke = () => {
    calls.push("stroke");
    alphas.push(g.globalAlpha);
  };
  return { g, calls, alphas };
}

const colors: Palette = { accent: "#6fd3f2", core: "#6fd3f2", bar: "#d8eef6", mark: "#ffb25c" };

describe("paint", () => {
  it("clears the whole canvas at the device's scale, then draws every part", () => {
    const { g, calls } = recorder();
    paint(g, frameOf(startMotion("listening", 0), "listening"), colors, 2);
    expect(calls[0]).toBe("setTransform(2,0,0,2,0,0)");
    expect(calls[1]).toBe(`clearRect(0,0,${SIZE},${SIZE})`);
    // Sweep 1, graduations 2, r2 3, spectrum one per phase, inner circle 1.
    expect(calls.filter((c) => c === "stroke")).toHaveLength(1 + 2 + 3 + BAR_PHASES + 1);
  });

  it("turns each ring by its own angle", () => {
    const { g, calls } = recorder();
    const frame = { ...frameOf(startMotion("listening", 0), "listening"), r1: 90, r2: -45, sweep: 180 };
    paint(g, frame, colors, 1);
    const rotations = calls.filter((c) => c.startsWith("rotate"));
    expect(rotations).toEqual([`rotate(${Math.PI})`, `rotate(${Math.PI / 2})`, `rotate(${-Math.PI / 4})`]);
  });

  it("draws each phase's bars in one stroke at the phase's opacity", () => {
    const { g, alphas, calls } = recorder();
    const frame = frameOf(startMotion("listening", 700), "listening");
    paint(g, frame, colors, 1);
    expect(alphas.slice(6, 6 + BAR_PHASES)).toEqual(frame.opacity);
    expect(calls.filter((c) => c.startsWith("moveTo"))).toHaveLength(1 + 180 + BAR_COUNT);
  });

  it("draws a wake's ring last, from the centre's edge outwards, at its opacity (JAR-183)", () => {
    const frame = frameOf(startMotion("listening", 0), "listening");
    const at = (spread: number, opacity: number) => {
      const { g, calls, alphas } = recorder();
      paint(g, frame, colors, 1, { spread, opacity });
      return { last: calls.filter((c) => c.startsWith("arc")).at(-1), alpha: alphas.at(-1), strokes: alphas.length };
    };
    expect(at(0, 1)).toEqual({ last: `arc(0,0,130,0,${2 * Math.PI})`, alpha: 1, strokes: 1 + 2 + 3 + BAR_PHASES + 2 });
    expect(at(1, 0.25)).toMatchObject({ last: `arc(0,0,${SIZE / 2 - 2},0,${2 * Math.PI})`, alpha: 0.25 });
  });
});
