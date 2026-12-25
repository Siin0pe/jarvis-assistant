<script lang="ts">
  // The reduced mode's core: its states drawn from the store, 30
  // frames a second at most, frozen while hidden, still with less motion.
  // Not a control itself: the reduced window wraps it in its button.
  import { untrack } from "svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import { texts } from "../texts";
  import { runFrames } from "../fullscreen/core/frames";
  import {
    advance,
    fade,
    FADE_MS,
    followsLevel,
    frameAt,
    LOOK,
    PULSE_GROUP,
    SPECTRUM_LINES,
    startSpin,
    type OrbFrame,
    type Spin,
  } from "./motion";
  import { orbState } from "./state";
  import { rippleLeftMs, wakeRipple, wokeAt } from "../wake";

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
  const label = $derived.by(() => {
    const mode = store.state.voiceMode;
    return shown === "rest" && (mode === "muted" || mode === "ptt") ? texts.orb.closed[mode] : texts.orb.states[shown];
  });
  // The system's preference or the core's setting, whichever asks (ENF-07).
  const still = $derived(stillMotion(store.state.settings?.reducedMotion));

  // The clock's time of the frame drawn; only the frame loop moves it.
  let now = $state(untrack(() => store.clock.now()));
  // The angles drawn last: the frame loop turns them on from there, so a
  // change of speed or a jump of the clock never makes the orb jump. None
  // before the first frame, drawn from the time alone, as a capture.
  let spin: Spin | undefined;
  // The frame the orb fades from, as drawn when the state changed (a fade
  // cut short included), and the orb's time then (`Spin.ms`).
  let fadeFrom: { frame: OrbFrame; ms: number } | null = $state(null);
  let previous = untrack(() => shown);
  let drawn: OrbFrame | undefined;

  // A wake is drawn at once, even on a still orb, and drawn
  // again when its ring ends; a moving orb's loop draws it meanwhile.
  $effect(() => {
    const woke = wokeAt(store.state);
    if (!visible || woke === null) return;
    now = untrack(() => store.clock.now());
    const left = rippleLeftMs(now, woke);
    if (left === null) return;
    const id = setTimeout(() => (now = store.clock.now()), left);
    return () => clearTimeout(id);
  });

  // Before the new state is drawn, so its first frame is already faded. A
  // hidden or still orb, or one never drawn moving, changes at once.
  $effect.pre(() => {
    const next = shown;
    if (next === previous) return;
    previous = next;
    fadeFrom = untrack(() =>
      still || !visible || drawn === undefined || spin === undefined ? null : { frame: drawn, ms: spin.ms },
    );
  });

  // Nothing to draw anew: hidden, or still and not fading. Otherwise 30
  // frames a second on the repaints (`runFrames`), at rest and paused too.
  const fading = $derived(fadeFrom !== null);
  $effect(() => {
    if (!visible || (still && !fading)) return;
    return runFrames(() => {
      const t = store.clock.now();
      spin = spin === undefined ? startSpin(t, shown) : advance(spin, t, shown);
      if (fadeFrom !== null && spin.ms - fadeFrom.ms >= FADE_MS) fadeFrom = null;
      now = t;
    });
  });

  // Reads only the level the state follows, so another level's change
  // draws nothing.
  const level = $derived.by(() => {
    const follows = followsLevel(shown);
    return follows === null ? 0 : store.state.levels[follows];
  });

  const frame = $derived.by(() => {
    const to = frameAt(now, { state: shown, level, still }, spin);
    return fadeFrom === null || spin === undefined ? to : fade(fadeFrom.frame, to, (spin.ms - fadeFrom.ms) / FADE_MS);
  });

  // Each wake sends a ring out of the heart.
  const ripple = $derived(wakeRipple(now, wokeAt(store.state), still));
  // Changes twice per wake, so the frame loop restarts only then.
  const ringing = $derived(ripple !== null);

  $effect(() => {
    drawn = frame;
  });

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

<span class="orb" style:width="{size}px" style:height="{size}px">
  <svg
    width={size}
    height={size}
    viewBox="0 0 80 80"
    aria-hidden="true"
    data-state={shown}
    style:color={LOOK[shown].color}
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
        stroke="currentColor"
        stroke-opacity={frame.spectrum * frame.pulse[i % PULSE_GROUP]}
        stroke-width="1.5"
        stroke-linecap="round"
      />
    {/each}
    <circle cx="40" cy="40" r="10" fill="currentColor" fill-opacity={frame.core} />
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
  <span class="label" role="status" aria-live="polite">{ringing ? texts.orb.woke : label}</span>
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
    /* A new state's color fades in with its strengths (`FADE_MS`). */
    transition: color var(--duration-fade) var(--ease-fade);
  }
  @media (prefers-reduced-motion: reduce) {
    svg {
      transition: none;
    }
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
