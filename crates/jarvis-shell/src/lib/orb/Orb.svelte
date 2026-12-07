<script lang="ts">
  // The reduced mode's core (JAR-146): six states drawn from the store, 30
  // frames a second at most, frozen while hidden, still with less motion.
  // Not a control itself: the reduced window wraps it in its button (JAR-136).
  import { untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";
  import { FRAME_MS, frameAt, LOOK, SPECTRUM_LINES } from "./motion";
  import { orbState } from "./state";

  let {
    store,
    size = 80,
    visible = true,
  }: {
    /** The store the orb reads. */
    store: HudStore;
    /** Width and height, in CSS pixels. */
    size?: number;
    /** `false` while the window is hidden: the orb stops drawing (§6.5). */
    visible?: boolean;
  } = $props();

  const shown = $derived(orbState(store.state));
  const still = $derived(prefersReducedMotion.current);
  const look = $derived(LOOK[shown]);

  // The clock's time of the frame drawn; only the frame loop moves it.
  let now = $state(untrack(() => store.clock.now()));

  $effect(() => {
    if (!visible || still) return;
    let last = -Infinity;
    let id = requestAnimationFrame(function tick(at) {
      // A display at 60 Hz or more draws every other frame or fewer.
      if (at - last >= FRAME_MS - 2) {
        last = at;
        now = store.clock.now();
      }
      id = requestAnimationFrame(tick);
    });
    return () => cancelAnimationFrame(id);
  });

  const frame = $derived(
    frameAt(now, {
      state: shown,
      input: store.state.levels.input,
      output: store.state.levels.output,
      still,
    }),
  );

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

  // The spectrum: 24 lines out of the heart, of six lengths.
  const LENGTHS = [3, 6, 9, 5, 8, 4];
  const spectrum = $derived(
    Array.from({ length: SPECTRUM_LINES }, (_, i) => ({
      a: at(i / SPECTRUM_LINES, 14),
      b: at(i / SPECTRUM_LINES, 14 + LENGTHS[i % 6] * frame.reach),
      opacity: look.spectrum * frame.pulse[i],
    })),
  );
</script>

<span class="orb" style:width="{size}px" style:height="{size}px">
  <svg
    width={size}
    height={size}
    viewBox="0 0 80 80"
    aria-hidden="true"
    data-state={shown}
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
      stroke={look.color}
      stroke-width="2"
      stroke-dasharray="40 16 20 100"
      transform="rotate({frame.arcDeg} 40 40)"
    />
    {#each spectrum as s, i (i)}
      <line
        x1={s.a.x}
        y1={s.a.y}
        x2={s.b.x}
        y2={s.b.y}
        stroke={look.color}
        stroke-opacity={s.opacity}
        stroke-width="1.5"
        stroke-linecap="round"
      />
    {/each}
    <circle cx="40" cy="40" r="10" fill={look.color} fill-opacity={look.core} />
  </svg>
  <span class="label" role="status" aria-live="polite">{texts.orb.states[shown]}</span>
</span>

<style>
  .orb {
    position: relative;
    display: inline-block;
    line-height: 0;
  }
  svg {
    display: block;
    overflow: visible;
  }
  .ground {
    fill: var(--color-bg);
  }
  .tick {
    stroke: var(--color-accent);
  }
  /* Read by screen readers only: the window is the orb alone. */
  .label {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
