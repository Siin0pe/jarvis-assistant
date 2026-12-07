// The central core's motion, as pure functions of time: each frame is
// computed from the clock the store reads (`HudStore.clock`), so a demo
// stopped at `&t=` draws the same frame at every run. Values from the
// mockups (`Main.dc.html`, `Orbe.dc.html`).
import { FRAME_MS } from "./frames";
import type { CoreMode } from "./mode";

/** Degrees per millisecond of a ring turning once in `seconds`. */
const turn = (seconds: number) => 360 / (seconds * 1_000);

/** The graduated ring (`r1`): one turn in 180 s. */
const R1_SPEED = turn(180);
/** The arcs' ring (`r2`): one turn in 60 s, the other way. */
const R2_SPEED = -turn(60);
/** The sweep line: one turn in 6 s. */
const SWEEP_SPEED = turn(6);
/** A speed change reaches 63 % of its target in this time, so a ring speeds up instead of jumping. */
const SPEED_EASE_MS = 400;
/**
 * The longest step a frame moves: after a pause or a hidden window the
 * rings go on from where they were, as after one frame late.
 */
const MAX_STEP_MS = 250;
/** The voice level follows the core's `voice.level` with this lag. */
const LEVEL_EASE_MS = 80;
/**
 * The heart beat while Jarvis speaks: 1.06 times its size at its peak, once
 * a second (`Orbe.dc.html` `.talk`: 0.5 s out, 0.5 s back, `alternate`).
 */
const BEAT_PERIOD_MS = 1_000;
const BEAT_SCALE = 0.06;

/** How the core moves in one state. */
interface ModeMotion {
  /** Speed of each ring, as a share of its own speed above. */
  r1: number;
  r2: number;
  sweep: number;
  /** Period of the spectrum's pulse, in ms; `null` keeps it still. */
  pulseMs: number | null;
  /** The spectrum's opacity, at the low and high of its pulse. */
  opacity: readonly [number, number];
  /** The level the spectrum follows: the microphone, Jarvis's voice or none. */
  level: "input" | "output" | null;
  /** The centre beats. */
  beat: boolean;
  /**
   * Time between two frames, in ms; `null` when nothing moves. At rest
   * everything moves slowly and 10 frames a second look the same as 30,
   * for a third of the work (ENF-02).
   */
  frameMs: number | null;
}

/** Motion of each state, from the orb's six states (`Orbe.dc.html`). */
export const MODE_MOTION: Record<CoreMode, ModeMotion> = {
  // `.slow`: the arcs at 30 s where the orb turns them in 12 s, the spectrum
  // at 4 s; the sweep once a minute, so 10 frames a second stay smooth.
  rest: { r1: 1, r2: 0.4, sweep: 0.1, pulseMs: 4_000, opacity: [0.1, 0.35], level: null, beat: false, frameMs: 100 },
  // `.paused`: nothing moves.
  paused: { r1: 0, r2: 0, sweep: 0, pulseMs: null, opacity: [0.15, 0.15], level: null, beat: false, frameMs: null },
  listening: { r1: 1, r2: 1, sweep: 1, pulseMs: 1_400, opacity: [0.25, 1], level: "input", beat: false, frameMs: FRAME_MS },
  // `.fast`: the arcs in 2.5 s where the orb turns them in 12 s.
  thinking: { r1: 1, r2: 4.8, sweep: 2, pulseMs: 1_400, opacity: [0.15, 0.5], level: null, beat: false, frameMs: FRAME_MS },
  speaking: { r1: 1, r2: 1, sweep: 1, pulseMs: 1_400, opacity: [0.25, 1], level: "output", beat: true, frameMs: FRAME_MS },
  waiting: { r1: 1, r2: 1, sweep: 1, pulseMs: 1_400, opacity: [0.25, 1], level: null, beat: false, frameMs: FRAME_MS },
};

/** The spectrum: 72 bars around the centre, their lengths repeating (`Main.dc.html`). */
export const BAR_COUNT = 72;
const BAR_LENGTHS = [6, 10, 16, 22, 14, 8, 18, 26, 20, 12, 7, 15, 24, 30, 18, 10];
/** A bar's base length, in px of the 560 px core. */
export function barLength(i: number): number {
  return BAR_LENGTHS[i % BAR_LENGTHS.length];
}
/**
 * The bars pulse in this many phases, bar `i` in phase `i % BAR_PHASES`,
 * each 0.11 s after the one before.
 */
export const BAR_PHASES = 12;
const PHASE_DELAY_MS = 110;

/** The moving part of a frame, carried from one frame to the next. */
export interface Motion {
  /** Clock time of this frame, in ms. */
  atMs: number;
  /** Ring angles, in degrees. */
  r1: number;
  r2: number;
  sweep: number;
  /** Current speeds, as shares of each ring's own speed. */
  speed: { r1: number; r2: number; sweep: number };
  /** The level followed, 0 to 1. */
  level: number;
}

/** A frame to draw. */
export interface Frame {
  r1: number;
  r2: number;
  sweep: number;
  /** The opacity of each phase's bars ({@link BAR_PHASES}). */
  opacity: number[];
  /** Each bar's length, in px. */
  length: number[];
  /** Scale of the centre. */
  scale: number;
}

/**
 * The motion at `atMs` for a core that has always been in `mode`, the voice
 * at `level` (0 to 100): where a page opened at that instant starts.
 */
export function startMotion(mode: CoreMode, atMs: number, level = 0): Motion {
  const m = MODE_MOTION[mode];
  return {
    atMs,
    r1: (atMs * R1_SPEED * m.r1) % 360,
    r2: (atMs * R2_SPEED * m.r2) % 360,
    sweep: (atMs * SWEEP_SPEED * m.sweep) % 360,
    speed: { r1: m.r1, r2: m.r2, sweep: m.sweep },
    level: m.level === null ? 0 : clamp(level / 100),
  };
}

/** Eases `from` toward `to`, `dtMs` after, with time constant `easeMs`. */
function ease(from: number, to: number, dtMs: number, easeMs: number): number {
  return to + (from - to) * Math.exp(-dtMs / easeMs);
}

/**
 * Moves `motion` to `atMs` in `mode`, the voice at `level` (0 to 100): the
 * speeds ease toward the state's own, so a ring speeds up rather than jumps.
 * A clock that went back moves nothing; a long gap moves as one late frame.
 */
export function advance(motion: Motion, mode: CoreMode, level: number, atMs: number): Motion {
  const dt = Math.min(MAX_STEP_MS, Math.max(0, atMs - motion.atMs));
  const m = MODE_MOTION[mode];
  const speed = {
    r1: ease(motion.speed.r1, m.r1, dt, SPEED_EASE_MS),
    r2: ease(motion.speed.r2, m.r2, dt, SPEED_EASE_MS),
    sweep: ease(motion.speed.sweep, m.sweep, dt, SPEED_EASE_MS),
  };
  // The mean of both speeds over the step, so a step's length does not
  // change where the rings end.
  const mean = (a: number, b: number) => (a + b) / 2;
  return {
    atMs: Math.max(atMs, motion.atMs),
    r1: (motion.r1 + dt * R1_SPEED * mean(motion.speed.r1, speed.r1)) % 360,
    r2: (motion.r2 + dt * R2_SPEED * mean(motion.speed.r2, speed.r2)) % 360,
    sweep: (motion.sweep + dt * SWEEP_SPEED * mean(motion.speed.sweep, speed.sweep)) % 360,
    speed,
    level: ease(motion.level, m.level === null ? 0 : clamp(level / 100), dt, LEVEL_EASE_MS),
  };
}

function clamp(x: number): number {
  return Math.min(1, Math.max(0, x));
}

/** The frame of `motion` in `mode`. */
export function frameOf(motion: Motion, mode: CoreMode): Frame {
  const m = MODE_MOTION[mode];
  const [low, high] = m.opacity;
  const opacity: number[] = [];
  for (let p = 0; p < BAR_PHASES; p++) {
    // `sp`: low at 0 % and 100 %, high at 50 %, eased in and out.
    const wave =
      m.pulseMs === null ? 0 : 0.5 - 0.5 * Math.cos((2 * Math.PI * (motion.atMs - p * PHASE_DELAY_MS)) / m.pulseMs);
    opacity.push(round(low + (high - low) * wave));
  }
  const length: number[] = [];
  for (let i = 0; i < BAR_COUNT; i++) {
    // A followed voice stretches the bars from half to 1.5 times their length.
    length.push(round(m.level === null ? barLength(i) : barLength(i) * (0.5 + motion.level)));
  }
  const beat = m.beat ? BEAT_SCALE * (0.5 - 0.5 * Math.cos((2 * Math.PI * motion.atMs) / BEAT_PERIOD_MS)) : 0;
  return { r1: round(motion.r1), r2: round(motion.r2), sweep: round(motion.sweep), opacity, length, scale: round(1 + beat) };
}

/** The frame drawn without motion (`prefers-reduced-motion`): the mockup's still image. */
export function stillFrame(mode: CoreMode): Frame {
  const [low, high] = MODE_MOTION[mode].opacity;
  const value = round(low + (high - low) * 0.6);
  return {
    r1: 0,
    r2: 0,
    sweep: 0,
    opacity: Array.from({ length: BAR_PHASES }, () => value),
    length: Array.from({ length: BAR_COUNT }, (_, i) => barLength(i)),
    scale: 1,
  };
}

/** Whether two frames draw the same image. */
export function sameFrame(a: Frame, b: Frame): boolean {
  return (
    a.r1 === b.r1 &&
    a.r2 === b.r2 &&
    a.sweep === b.sweep &&
    a.scale === b.scale &&
    a.opacity.every((o, i) => o === b.opacity[i]) &&
    a.length.every((l, i) => l === b.length[i])
  );
}

/** Rounds to 3 decimals: a value that did not visibly change writes nothing. */
function round(x: number): number {
  return Math.round(x * 1_000) / 1_000;
}
