// The slow drift of the orb's and the central core's style: the shape of
// their spectrum and the way its pulse travels around the heart change over
// minutes, generated from noise, so Jarvis never repeats one fixed loop.
// What tells a state apart stays the state's own (ring speeds, pulse
// period, strengths, colours, beat, the voice followed): the drift only
// bends the spectrum's outline and spreads its pulse, within bounds a test
// holds (`drift.test.ts`).
//
// A pure function of the animation's carried time (`Spin.ms`, `Motion.ms`),
// never of the wall clock alone: a capture at `&t=` draws the same style at
// every run, and a jump of the clock moves the style by one frame only.

/** Lobe counts the spectrum's outline mixes: two, three and five bulges around the heart. */
const LOBES = [2, 3, 5] as const;

/** Time over which a weight or a depth wanders from one value to the next, in ms. */
const WANDER_MS = 75_000;

/** Time each lobe pattern takes to travel once around the heart, in ms; the signs turn them both ways. */
const TRAVEL_MS = [-140_000, 95_000, -210_000] as const;

/** The deepest an outline bends a line: 0.35 of its length, either way. */
export const MAX_DEPTH = 0.35;
/** The shallowest a moving outline bends it. */
const MIN_DEPTH = 0.12;

/** How far a pulse's delay from one line to the next is spread, as a share of the state's own delay. */
const MIN_STAGGER = 0.3;
const MAX_STAGGER = 1.7;

/** Offsets that keep each noise channel away from the others. */
const DEPTH_SEED = 11.3;
const STAGGER_SEED = 47.9;
const WEIGHT_SEEDS = [101.7, 211.1, 307.4] as const;
const PHASE_SEEDS = [401.2, 503.9, 601.5] as const;

/** The style at one instant. */
export interface Style {
  /** How deep the outline bends the lines, 0 to {@link MAX_DEPTH}. */
  depth: number;
  /** Weight of each lobe count of {@link LOBES}, summing to 1. */
  weights: readonly number[];
  /** Angle of each lobe pattern, in radians. */
  phases: readonly number[];
  /** The pulse's delay from one line to the next, as a share of the state's own. */
  stagger: number;
}

/** The style at `ms` of the animation's carried time. */
export function styleAt(ms: number): Style {
  const x = ms / WANDER_MS;
  const raw = WEIGHT_SEEDS.map((seed) => 0.15 + unit(noise(x + seed)));
  const sum = raw.reduce((a, b) => a + b, 0);
  return {
    depth: MIN_DEPTH + (MAX_DEPTH - MIN_DEPTH) * unit(noise(x + DEPTH_SEED)),
    weights: raw.map((w) => w / sum),
    phases: TRAVEL_MS.map((travel, k) => (2 * Math.PI * ms) / travel + Math.PI * noise(x + PHASE_SEEDS[k])),
    stagger: MIN_STAGGER + (MAX_STAGGER - MIN_STAGGER) * unit(noise(x + STAGGER_SEED)),
  };
}

/**
 * How much the outline stretches each of `count` lines spread evenly around
 * the heart, line 0 at the top, at `strength` of the style's depth (0 keeps
 * every line at 1): between `1 - MAX_DEPTH` and `1 + MAX_DEPTH`.
 */
export function outline(style: Style, count: number, strength: number): number[] {
  const depth = style.depth * Math.min(1, Math.max(0, strength));
  const out: number[] = [];
  for (let i = 0; i < count; i++) {
    const angle = (2 * Math.PI * i) / count;
    let bend = 0;
    for (let k = 0; k < LOBES.length; k++) bend += style.weights[k] * Math.cos(LOBES[k] * angle + style.phases[k]);
    out.push(1 + depth * bend);
  }
  return out;
}

/**
 * The pulse's delay from one line to the next, `delayMs` the state's own,
 * spread by the style at `strength` (0 keeps the state's own).
 */
export function staggerMs(style: Style, delayMs: number, strength: number): number {
  const k = Math.min(1, Math.max(0, strength));
  return delayMs * (1 + (style.stagger - 1) * k);
}

/** -1..1 to 0..1. */
function unit(n: number): number {
  return (n + 1) / 2;
}

/**
 * Smooth value noise in -1..1: a random value at each whole `x`, eased
 * between them (quintic), so it has neither a period nor a corner.
 */
export function noise(x: number): number {
  const i = Math.floor(x);
  const f = x - i;
  const s = f * f * f * (f * (f * 6 - 15) + 10);
  return lattice(i) + (lattice(i + 1) - lattice(i)) * s;
}

/** A value in -1..1 for each whole number, the same at every run (an integer hash). */
function lattice(i: number): number {
  let h = Math.imul(i | 0, 0x27d4eb2d) ^ 0x165667b1;
  h = Math.imul(h ^ (h >>> 15), 0x85ebca6b);
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35);
  h ^= h >>> 16;
  return ((h >>> 0) / 0xffffffff) * 2 - 1;
}
