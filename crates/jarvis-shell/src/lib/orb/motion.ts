// How the orb moves, as pure functions of the HUD's clock: a frame depends
// only on the time, the state and the sound levels, so a demo capture at
// `&t=` draws the same frame at every run (JAR-133), and a GIF is built one
// frame at a time. Values from the mockup `Orbe.dc.html` (JAR-146).

import type { OrbState } from "./state";

/** At most 30 frames a second (§6.5). */
export const FRAME_MS = 1_000 / 30;

/** One full turn of the outer ticks, in every state but pause (`.m1`). */
const TICKS_TURN_MS = 40_000;

/** One full turn of the arc, backwards (`.m2`): slow at rest, fast while thinking. */
const ARC_TURN_MS: Record<OrbState, number | null> = {
  rest: 30_000,
  paused: null,
  listening: 12_000,
  thinking: 2_500,
  speaking: 12_000,
  waiting: 12_000,
};

/** One pulse of the spectrum's lines (`.sp`), slower at rest. */
const PULSE_MS: Record<OrbState, number | null> = {
  rest: 4_000,
  paused: null,
  listening: 1_200,
  thinking: 1_200,
  speaking: 1_200,
  waiting: 1_200,
};

/** The heart beat while speaking (`.talk`): 1 to 1.06 and back, 0.5 s each way. */
const BEAT_HALF_MS = 500;
const BEAT_SCALE = 0.06;

/** A spectrum line's delay after the previous one, in a group of 8 (`.sp`). */
const PULSE_STAGGER_MS = 120;

/** Colors and strengths of each state: `c`, `so` and `co` of the mockup. */
export const LOOK: Record<OrbState, { color: string; spectrum: number; core: number }> = {
  rest: { color: "var(--color-accent)", spectrum: 0.35, core: 0.35 },
  paused: { color: "var(--color-text-muted)", spectrum: 0.15, core: 0.3 },
  listening: { color: "var(--color-accent)", spectrum: 1, core: 0.7 },
  thinking: { color: "var(--color-accent)", spectrum: 0.5, core: 0.5 },
  speaking: { color: "var(--color-text)", spectrum: 1, core: 0.95 },
  waiting: { color: "var(--color-warning)", spectrum: 1, core: 0.9 },
};

/**
 * The arc's fixed angle with less motion: thinking turns it half a turn, so
 * it differs from rest by its shape too, not only by its strength.
 */
const STILL_ARC_DEG: Record<OrbState, number> = {
  rest: 0,
  paused: 0,
  listening: 0,
  thinking: 180,
  speaking: 0,
  waiting: 0,
};

/** One frame of the orb. */
export interface OrbFrame {
  /** Rotation of the outer ticks, in degrees. */
  ticksDeg: number;
  /** Rotation of the arc, in degrees. */
  arcDeg: number;
  /** Opacity of each of the spectrum's 24 lines, 0 to 1, before the state's strength. */
  pulse: number[];
  /** Length of the spectrum's lines, 0 to 1 of their full length. */
  reach: number;
  /** Scale of the whole orb. */
  scale: number;
}

/** The spectrum's line count. */
export const SPECTRUM_LINES = 24;

/** What moves the orb besides time. */
export interface OrbInput {
  /** The state drawn. */
  state: OrbState;
  /** Microphone level, 0 to 100. */
  input: number;
  /** Jarvis's voice level, 0 to 100. */
  output: number;
  /** The user asked for less motion: one still frame per state. */
  still: boolean;
}

/** The frame at `nowMs`, on the HUD's clock. */
export function frameAt(nowMs: number, { state, input, output, still }: OrbInput): OrbFrame {
  if (still) {
    return {
      ticksDeg: 0,
      arcDeg: STILL_ARC_DEG[state],
      pulse: new Array<number>(SPECTRUM_LINES).fill(1),
      reach: 1,
      scale: 1,
    };
  }
  const arcTurn = ARC_TURN_MS[state];
  const pulseMs = PULSE_MS[state];
  return {
    ticksDeg: state === "paused" ? 0 : turn(nowMs, TICKS_TURN_MS),
    arcDeg: arcTurn === null ? 0 : -turn(nowMs, arcTurn),
    pulse: Array.from({ length: SPECTRUM_LINES }, (_, i) =>
      pulseMs === null ? 1 : pulse(nowMs - (i % 8) * PULSE_STAGGER_MS, pulseMs),
    ),
    reach: state === "listening" ? levelReach(input) : state === "speaking" ? levelReach(output) : 1,
    scale: state === "speaking" ? 1 + BEAT_SCALE * ease(bounce(nowMs, BEAT_HALF_MS)) : 1,
  };
}

/** The spectrum follows a voice: a quarter of its length in silence, all of it at full level. */
function levelReach(level: number): number {
  return 0.25 + 0.75 * Math.min(1, Math.max(0, level / 100));
}

/** Degrees turned after `ms`, one turn every `periodMs`. */
function turn(ms: number, periodMs: number): number {
  return (fraction(ms, periodMs) * 360) % 360;
}

/** `sp`: 0.2 at the start and end of each period, 1 in its middle, eased. */
function pulse(ms: number, periodMs: number): number {
  return 0.2 + 0.8 * ease(bounce(ms, periodMs / 2));
}

/** 0 to 1 over `halfMs`, then back to 0 over `halfMs`. */
function bounce(ms: number, halfMs: number): number {
  const x = fraction(ms, 2 * halfMs) * 2;
  return x <= 1 ? x : 2 - x;
}

/** Where `ms` falls in its period, 0 to 1. */
function fraction(ms: number, periodMs: number): number {
  return (((ms % periodMs) + periodMs) % periodMs) / periodMs;
}

/** CSS `ease-in-out`, as a cosine: close to `cubic-bezier(.42, 0, .58, 1)`. */
function ease(x: number): number {
  return (1 - Math.cos(Math.PI * x)) / 2;
}
