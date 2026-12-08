// How the orb moves, as pure functions of the HUD's clock: a frame depends
// only on the time, the state and the sound levels, so a demo capture at
// `&t=` draws the same frame at every run (JAR-133), and a GIF is built one
// frame at a time. Values from the mockup `Orbe.dc.html` (JAR-146).

import type { OrbState } from "./state";

/** At most 30 frames a second (§6.5). */
export const FRAME_MS = 1_000 / 30;

/**
 * The time between two frames of `state`: at rest everything moves slowly
 * and 10 frames a second look the same as 30, at a third of the cost
 * (ENF-02; the central core does the same at rest, JAR-142). A fade runs
 * at 30.
 */
export function frameMs(state: OrbState, fading: boolean): number {
  return state === "rest" && !fading ? 100 : FRAME_MS;
}

/** One full turn of the outer ticks, in every state but pause (`.m1`). */
const TICKS_TURN_MS = 40_000;

/** One full turn of the arc, backwards (`.m2`): slow at rest, fast while thinking. */
const ARC_TURN_MS: Record<Exclude<OrbState, "paused">, number> = {
  rest: 30_000,
  listening: 12_000,
  thinking: 2_500,
  speaking: 12_000,
  waiting: 12_000,
};

/** One pulse of the spectrum's lines (`.sp`): 1.2 s, slower at rest (`.slow .sp`). */
const pulseMs = (state: OrbState): number => (state === "rest" ? 4_000 : 1_200);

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
const stillArcDeg = (state: OrbState): number => (state === "thinking" ? 180 : 0);

/** One frame of the orb. */
export interface OrbFrame {
  /** Rotation of the outer ticks, in degrees. */
  ticksDeg: number;
  /** Rotation of the arc, in degrees. */
  arcDeg: number;
  /**
   * Opacity of the spectrum's lines, 0 to 1, before the state's strength:
   * line `i` takes `pulse[i % 8]`, the lines pulse in groups of 8.
   */
  pulse: readonly number[];
  /** Length of the spectrum's lines, 0 to 1 of their full length. */
  reach: number;
  /** Scale of the whole orb. */
  scale: number;
  /** Strength of the spectrum's lines, 0 to 1 (the state's `spectrum`). */
  spectrum: number;
  /** Strength of the heart, 0 to 1 (the state's `core`). */
  core: number;
}

/** The spectrum's line count. */
export const SPECTRUM_LINES = 24;

/** Lines that pulse one after the other before the next group starts again. */
export const PULSE_GROUP = 8;

/** What moves the orb besides time. */
export interface OrbInput {
  /** The state drawn. */
  state: OrbState;
  /** The voice the spectrum follows, 0 to 100: see `followsLevel`. */
  level: number;
  /** The user asked for less motion: one still frame per state. */
  still: boolean;
}

/**
 * The sound level the spectrum follows: the microphone while listening,
 * Jarvis's voice while speaking, none otherwise. A reader passes only that
 * one, so a level that changes in another state draws nothing new.
 */
export function followsLevel(state: OrbState): "input" | "output" | null {
  return state === "listening" ? "input" : state === "speaking" ? "output" : null;
}

/** A frame that does not move: pause, and every state with less motion. */
function stillFrame(state: OrbState): OrbFrame {
  const { spectrum, core } = LOOK[state];
  return {
    ticksDeg: 0,
    arcDeg: stillArcDeg(state),
    pulse: STILL_PULSE,
    reach: 1,
    scale: 1,
    spectrum,
    core,
  };
}

const STILL_PULSE: readonly number[] = new Array<number>(PULSE_GROUP).fill(1);

/** Whether `state` moves at all: a paused orb is still. */
export function moves(state: OrbState, still: boolean): boolean {
  return !still && state !== "paused";
}

/**
 * The frame at `nowMs`, on the HUD's clock. Its angles and the time its
 * pulses and beat read are those of `spin` when given (see `advance`), else
 * the time's own, as a capture at `&t=`.
 */
export function frameAt(nowMs: number, { state, level, still }: OrbInput, spin?: Spin): OrbFrame {
  if (still) return stillFrame(state);
  const { ticksDeg, arcDeg, ms } = spin ?? startSpin(nowMs, state);
  // A paused orb stops where it was: its angles stay, nothing else moves.
  if (state === "paused") return { ...stillFrame(state), ticksDeg, arcDeg };
  const period = pulseMs(state);
  const { spectrum, core } = LOOK[state];
  return {
    ticksDeg,
    arcDeg,
    pulse: Array.from({ length: PULSE_GROUP }, (_, i) => pulse(ms - i * PULSE_STAGGER_MS, period)),
    reach: followsLevel(state) === null ? 1 : levelReach(level),
    scale: state === "speaking" ? 1 + BEAT_SCALE * ease(bounce(ms, BEAT_HALF_MS)) : 1,
    spectrum,
    core,
  };
}

/**
 * The orb's angles and time, carried from one frame to the next: each state
 * turns at its own speed, so angles computed from the time alone would jump
 * at each change of state, and the pulses at the first message of the core,
 * which sets the clock from the machine's time to the core's (`CoreClock`,
 * JAR-182).
 */
export interface Spin {
  /** The clock's time of these angles. */
  atMs: number;
  /** The time the pulses and the beat read: the clock's, less its jumps. */
  ms: number;
  /** Rotation of the outer ticks, in degrees. */
  ticksDeg: number;
  /** Rotation of the arc, in degrees. */
  arcDeg: number;
}

/**
 * The longest time between two frames: past it, the clock jumped (the
 * core's first message) or the window was hidden, and the orb moves by one
 * frame only, from where it was drawn last.
 */
export const MAX_STEP_MS = 250;

/** The time the orb moves by from `fromMs` to `toMs`: never back, one frame past `MAX_STEP_MS`. */
function stepMs(fromMs: number, toMs: number): number {
  const step = toMs - fromMs;
  return step < 0 ? 0 : step > MAX_STEP_MS ? FRAME_MS : step;
}

/** The angles and time of `state` at `nowMs` from the time alone: the first frame, as a capture at `&t=`. */
export function startSpin(nowMs: number, state: OrbState): Spin {
  return {
    atMs: nowMs,
    ms: nowMs,
    ticksDeg: state !== "paused" ? turn(nowMs, TICKS_TURN_MS) : 0,
    arcDeg: state !== "paused" ? -turn(nowMs, ARC_TURN_MS[state]) : 0,
  };
}

/**
 * `spin` turned on to `nowMs` at the speed of `state`: from where it was,
 * so a new speed never makes it jump (see `stepMs`).
 */
export function advance(spin: Spin, nowMs: number, state: OrbState): Spin {
  const step = stepMs(spin.atMs, nowMs);
  if (state === "paused") return { ...spin, atMs: nowMs, ms: spin.ms + step };
  return {
    atMs: nowMs,
    ms: spin.ms + step,
    ticksDeg: (spin.ticksDeg + (step * 360) / TICKS_TURN_MS) % 360,
    arcDeg: (spin.arcDeg - (step * 360) / ARC_TURN_MS[state]) % 360,
  };
}

/** How long the orb takes to go from one state's look to the next (`--duration-fade`). */
export const FADE_MS = 600;

/**
 * `from` faded into `to` by `k`, 0 to 1: lengths, strengths and scale are
 * mixed, eased; the angles are `to`'s, which a `Spin` keeps continuous.
 */
export function fade(from: OrbFrame, to: OrbFrame, k: number): OrbFrame {
  const t = ease(Math.min(1, Math.max(0, k)));
  const mix = (a: number, b: number) => a + (b - a) * t;
  return {
    ...to,
    pulse: to.pulse.map((p, i) => mix(from.pulse[i] ?? p, p)),
    reach: mix(from.reach, to.reach),
    scale: mix(from.scale, to.scale),
    spectrum: mix(from.spectrum, to.spectrum),
    core: mix(from.core, to.core),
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
