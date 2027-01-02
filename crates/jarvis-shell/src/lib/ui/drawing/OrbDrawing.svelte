<script lang="ts">
  // The orb's drawing on an 80 px grid: one frame of `orb/motion.ts`, which
  // `Orb.svelte` turns on.
  import { PULSE_GROUP, SPECTRUM_LINES, type OrbFrame } from "../../orb/motion";
  import type { OrbState } from "../../orb/state";

  let {
    size,
    shown,
    color,
    bar = color,
    frame,
    ripple,
  }: {
    size: number;
    shown: OrbState;
    color: string;
    /** The spectrum's and heart's colour, when not the state's own. */
    bar?: string;
    frame: OrbFrame;
    /** A wake's ring on its way out; `null` when none is. */
    ripple: { spread: number; opacity: number } | null;
  } = $props();

  /** A point `r` from the centre, at `turn` of a full turn from the top. */
  const at = (turn: number, r: number) => ({
    x: 40 + r * Math.sin(turn * 2 * Math.PI),
    y: 40 - r * Math.cos(turn * 2 * Math.PI),
  });

  // The outer dial: 48 ticks, every sixth one longer and brighter.
  const ticks = Array.from({ length: 48 }, (_, i) => {
    const major = i % 6 === 0;
    return { a: at(i / 48, 37), b: at(i / 48, major ? 32 : 35), opacity: major ? 0.8 : 0.3 };
  });

  // The spectrum: 24 lines out of the heart, of six lengths. Their place
  // never changes; each frame only stretches them (the voice's reach, the
  // drifting outline) and sets their opacity.
  const LENGTHS = [3, 6, 9, 5, 8, 4];
  const rays = Array.from({ length: SPECTRUM_LINES }, (_, i) => {
    const a = at(i / SPECTRUM_LINES, 14);
    const tip = at(i / SPECTRUM_LINES, 14 + LENGTHS[i % 6]);
    return { a, dx: tip.x - a.x, dy: tip.y - a.y };
  });
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 80 80"
  aria-hidden="true"
  data-state={shown}
  style:color={color}
  style:transform="scale({frame.scale})"
>
  <circle cx="40" cy="40" r="39" class="ground" />
  <g transform="rotate({frame.ticksDeg} 40 40)">
    {#each ticks as t, i (i)}
      <line x1={t.a.x} y1={t.a.y} x2={t.b.x} y2={t.b.y} class="tick" stroke-opacity={t.opacity} />
    {/each}
  </g>
  <circle
    cx="40"
    cy="40"
    r="28"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-dasharray="40 16 20 100"
    transform="rotate({frame.arcDeg} 40 40)"
  />
  {#each rays as r, i (i)}
    <line
      x1={r.a.x}
      y1={r.a.y}
      x2={r.a.x + r.dx * frame.reach * frame.rays[i]}
      y2={r.a.y + r.dy * frame.reach * frame.rays[i]}
      stroke={bar}
      stroke-opacity={frame.spectrum * frame.pulse[i % PULSE_GROUP]}
      stroke-width="1.5"
      stroke-linecap="round"
    />
  {/each}
  <circle cx="40" cy="40" r="10" fill={bar} fill-opacity={frame.core} />
  {#if ripple !== null}
    <circle
      cx="40"
      cy="40"
      r={10 + 29 * ripple.spread}
      fill="none"
      stroke="currentColor"
      stroke-width="2"
      stroke-opacity={ripple.opacity}
      data-ripple=""
    />
  {/if}
</svg>

<style>
  svg {
    display: block;
    overflow: visible;
    /* A new state's colour fades in with its strengths (`FADE_MS`). */
    transition: color var(--duration-fade) var(--ease-fade);
  }
  .ground {
    fill: var(--color-bg);
  }
  .tick {
    stroke: var(--color-accent);
  }
</style>
