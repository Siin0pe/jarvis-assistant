// How the orb moves, as pure functions of the HUD's clock: a frame depends
// only on the time, the state and the sound levels, so a demo capture at
// `&t=` draws the same frame at every run, and a GIF is built one
// frame at a time. Values from the mockup `Orbe.dc.html`. Over that loop the
// spectrum's outline and the spread of its pulse drift slowly (`drift.ts`),
// each state at its own strength.

import { outline, staggerMs, styleAt } from "../drift";
import { FRAME_MS } from "../fullscreen/core/frames";
import type { OrbState } from "./state";

export { FRAME_MS };

/** One full turn of the outer ticks (`.m1`). */
const TICKS_TURN_MS = 40_000;

/**
 * The pause's own calm: the arc stops where it was, the ticks turn three
 * times slower, and the heart and its spectrum breathe together, once in
 * 6 s, so a paused Jarvis reads as waiting, not as frozen.
 */
const PAUSED_TICKS_TURN_MS = 120_000;
const BREATH_HALF_MS = 3_000;
/** The heart's strength while paused, from 0.7 to 1.2 times the state's own over a breath. */
const BREATH_CORE = [0.7, 1.2] as const;
/** The spectrum's lines while paused, from 0.4 to 1 of the state's strength over a breath. */
const BREATH_LOW = 0.4;

/** One full turn of the arc, backwards (`.m2`): slow at rest, fast while thinking. */
const ARC_TURN_MS: Record<Exclude<OrbState, "paused" | "down">, number> = {
  rest: 30_000,
  listening: 12_000,
  thinking: 2_500,
  speaking: 12_000,
  waiting: 12_000,
  waking: 6_000,
};

/** One pulse of the spectrum's lines (`.sp`): 1.2 s, slower at rest (`.slow .sp`). */
const pulseMs = (state: OrbState): number => (state === "rest" ? 4_000 : 1_200);

/** The heart beat while speaking (`.talk`): 1 to 1.06 and back, 0.5 s each way. */
const BEAT_HALF_MS = 500;
const BEAT_SCALE = 0.06;

/**
 * Waking up: a light runs round the spectrum once in 1.6 s, its lines long
 * at its head and shorter along a third of a turn behind it, while the heart
 * fills and empties once in 1.8 s.
 */
const WAKE_SWEEP_MS = 1_600;
const WAKE_TAIL = 1 / 3;
const WAKE_BREATH_HALF_MS = 900;
/** A line out of the light's tail keeps this share of its length. */
const WAKE_LOW = 0.25;

/** A spectrum line's delay after the previous one, in a group of 8 (`.sp`). */
const PULSE_STAGGER_MS = 120;

/** Colours and strengths of each state: `c`, `so` and `co` of the mockup. */
export const LOOK: Record<OrbState, { color: string; bar?: string; spectrum: number; core: number }> = {
  rest: { color: "var(--color-accent)", spectrum: 0.35, core: 0.35 },
  paused: { color: "var(--color-text-muted)", spectrum: 0.15, core: 0.3 },
  listening: { color: "var(--color-accent)", spectrum: 1, core: 0.7 },
  thinking: { color: "var(--color-accent)", spectrum: 0.5, core: 0.5 },
  speaking: { color: "var(--color-accent)", bar: "var(--color-text)", spectrum: 1, core: 0.95 },
  waiting: { color: "var(--color-warning)", spectrum: 1, core: 0.9 },
  waking: { color: "var(--color-accent)", spectrum: 0.8, core: 0.6 },
  down: { color: "var(--color-danger)", spectrum: 0.15, core: 0.3 },
};

/**
 * How strongly the spectrum's style drifts in each state, 0 to 1: most at
 * rest, where Jarvis stays longest, least where a voice or a card already
 * moves it.
 */
const DRIFT: Record<OrbState, number> = {
  rest: 1,
  paused: 0.3,
  listening: 0.5,
  thinking: 0.8,
  speaking: 0.4,
  waiting: 0.3,
  waking: 0.3,
  down: 0.3,
};

/** Paused, and a failed model, which moves as calmly. */
const isCalm = (state: OrbState): state is "paused" | "down" => state === "paused" || state === "down";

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
  /** How much the drifting outline stretches each line, on top of `reach`. */
  rays: readonly number[];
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

/** A frame that does not move: every state with less motion. */
function stillFrame(state: OrbState): OrbFrame {
  const { spectrum, core } = LOOK[state];
  return {
    ticksDeg: 0,
    arcDeg: stillArcDeg(state),
    pulse: STILL_PULSE,
    reach: 1,
    rays: STILL_RAYS,
    scale: 1,
    spectrum,
    core,
  };
}

const STILL_PULSE: readonly number[] = new Array<number>(PULSE_GROUP).fill(1);
const STILL_RAYS: readonly number[] = new Array<number>(SPECTRUM_LINES).fill(1);

/**
 * The frame at `nowMs`, on the HUD's clock. Its angles and the time its
 * pulses and beat read are those of `spin` when given (see `advance`), else
 * the time's own, as a capture at `&t=`.
 */
export function frameAt(nowMs: number, { state, level, still }: OrbInput, spin?: Spin): OrbFrame {
  if (still) return stillFrame(state);
  const { ticksDeg, arcDeg, ms } = spin ?? startSpin(nowMs, state);
  if (isCalm(state)) return pausedFrame(state, ticksDeg, arcDeg, ms);
  if (state === "waking") return wakingFrame(ticksDeg, arcDeg, ms);
  const period = pulseMs(state);
  const { spectrum, core } = LOOK[state];
  const style = styleAt(ms);
  const stagger = staggerMs(style, PULSE_STAGGER_MS, DRIFT[state]);
  return {
    ticksDeg,
    arcDeg,
    pulse: Array.from({ length: PULSE_GROUP }, (_, i) => pulse(ms - i * stagger, period)),
    reach: followsLevel(state) === null ? 1 : levelReach(level),
    rays: outline(style, SPECTRUM_LINES, DRIFT[state]),
    scale: state === "speaking" ? 1 + BEAT_SCALE * ease(bounce(ms, BEAT_HALF_MS)) : 1,
    spectrum,
    core,
  };
}

/** The pause's calm frame: the angles given, the heart and every line breathing together. */
function pausedFrame(state: "paused" | "down", ticksDeg: number, arcDeg: number, ms: number): OrbFrame {
  const { spectrum, core } = LOOK[state];
  const breath = ease(bounce(ms, BREATH_HALF_MS));
  return {
    ticksDeg,
    arcDeg,
    pulse: new Array<number>(PULSE_GROUP).fill(BREATH_LOW + (1 - BREATH_LOW) * breath),
    reach: 1,
    rays: outline(styleAt(ms), SPECTRUM_LINES, DRIFT.paused),
    scale: 1,
    spectrum,
    core: core * (BREATH_CORE[0] + (BREATH_CORE[1] - BREATH_CORE[0]) * breath),
  };
}

/** The waking frame: the light running round the spectrum, the heart filling. */
function wakingFrame(ticksDeg: number, arcDeg: number, ms: number): OrbFrame {
  const { spectrum, core } = LOOK.waking;
  const head = fraction(ms, WAKE_SWEEP_MS);
  const rays = Array.from({ length: SPECTRUM_LINES }, (_, i) => {
    // How far behind the light the line is, 0 to 1 of a turn.
    const behind = (((head - i / SPECTRUM_LINES) % 1) + 1) % 1;
    const lit = Math.max(0, 1 - behind / WAKE_TAIL);
    return WAKE_LOW + (1 - WAKE_LOW) * ease(lit);
  });
  return {
    ticksDeg,
    arcDeg,
    pulse: new Array<number>(PULSE_GROUP).fill(1),
    reach: 1,
    rays,
    scale: 1,
    spectrum,
    core: core * (0.5 + 0.5 * ease(bounce(ms, WAKE_BREATH_HALF_MS))),
  };
}

/**
 * The orb's angles and time, carried from one frame to the next: each state
 * turns at its own speed, so angles computed from the time alone would jump
 * at each change of state, and the pulses at the first message of the core,
 * which sets the clock from the machine's time to the core's (`CoreClock`).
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
    ticksDeg: turn(nowMs, isCalm(state) ? PAUSED_TICKS_TURN_MS : TICKS_TURN_MS),
    arcDeg: isCalm(state) ? 0 : -turn(nowMs, ARC_TURN_MS[state]),
  };
}

/**
 * `spin` turned on to `nowMs` at the speed of `state`: from where it was,
 * so a new speed never makes it jump (see `stepMs`).
 */
export function advance(spin: Spin, nowMs: number, state: OrbState): Spin {
  const step = stepMs(spin.atMs, nowMs);
  if (isCalm(state)) {
    // The arc stays where it was; the ticks turn on, slower.
    return {
      ...spin,
      atMs: nowMs,
      ms: spin.ms + step,
      ticksDeg: (spin.ticksDeg + (step * 360) / PAUSED_TICKS_TURN_MS) % 360,
    };
  }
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
    rays: to.rays.map((r, i) => mix(from.rays[i] ?? r, r)),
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
