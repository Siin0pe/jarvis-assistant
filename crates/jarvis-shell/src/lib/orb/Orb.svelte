<script lang="ts">
  // The reduced mode's core: its states drawn from the store, 30
  // frames a second at most, frozen while hidden, still with less motion.
  // Not a control itself: the reduced window wraps it in its button.
  import { untrack } from "svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import { deafTexts, texts } from "../texts";
  import { runFrames } from "../fullscreen/core/frames";
  import {
    advance,
    fade,
    FADE_MS,
    followsLevel,
    frameAt,
    LOOK,
    startSpin,
    type OrbFrame,
    type Spin,
  } from "./motion";
  import OrbDrawing from "../ui/drawing/OrbDrawing.svelte";
  import { deafness, orbState } from "./state";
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
    // Paused for want of a voice, not by the user: the core's own words.
    const deaf = deafness(store.state);
    if (deaf !== null && (shown === "rest" || shown === "paused")) return deafTexts[deaf].title;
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
</script>

<span class="orb" style:width="{size}px" style:height="{size}px">
  <OrbDrawing {size} {shown} color={LOOK[shown].color} bar={LOOK[shown].bar} {frame} {ripple} />
  <span class="label" role="status" aria-live="polite">{ringing ? texts.orb.woke : label}</span>
</span>

<style>
  .orb {
    position: relative;
    display: inline-block;
    line-height: 0;
  }
  /* Read by screen readers only: the window is the orb alone. */
  .label {
    position: absolute;
    width: var(--stroke-hairline);
    height: var(--stroke-hairline);
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
