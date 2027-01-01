<script lang="ts">
  // The full screen's central core: graduated rings, the arcs with
  // their amber mark, the spectrum, and at the centre the state in words
  // and the step under way. It only shows the
  // store's state (ADR-0247). `frames.ts` paces the frames, `motion.ts`
  // computes them, `paint.ts` draws them on one canvas.
  import { untrack } from "svelte";
  import type { HudStore } from "../../stores/hud.svelte";
  import { stillMotion } from "../../still";
  import { coreTexts, texts } from "../../texts";
  import { runFrames } from "./frames";
  import { coreCenter, coreMode } from "./mode";
  import { MODE_MOTION, advance, frameOf, sameFrame, startMotion, stillFrame, type Frame, type Motion } from "./motion";
  import { SIZE, paint, type Palette } from "./paint";
  import { rippleLeftMs, sameRipple, wakeRipple, wokeAt, type Ripple } from "../../wake";

  let {
    store,
    activityShown = false,
  }: {
    store: HudStore;
    /** The Activity panel shows beside the core. */
    activityShown?: boolean;
  } = $props();

  const mode = $derived(coreMode(store.state));
  const center = $derived(coreCenter(store.state, mode, activityShown));
  // The system's preference or the core's setting, whichever asks (ENF-07).
  const still = $derived(stillMotion(store.state.settings?.reducedMotion));

  const scale = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;

  let canvas: HTMLCanvasElement | undefined = $state();
  /** The centre's size: it beats while Jarvis speaks. */
  let beat = $state(1);
  /** A wake's ring is drawn: a screen reader says it. */
  let heard = $state(false);

  /** The state's colours, as the stylesheet sets them for its class. */
  function palette(el: HTMLElement): Palette {
    const css = getComputedStyle(el);
    const read = (name: string) => css.getPropertyValue(name).trim();
    return { accent: read("--color-accent"), core: read("--core-color"), bar: read("--bar-color"), mark: read("--core-mark") };
  }

  let shown: { frame: Frame; colors: Palette; ripple: Ripple | null } | null = null;
  function show(frame: Frame, colors: Palette, ripple: Ripple | null): void {
    const g = canvas?.getContext("2d");
    if (!g) return;
    // A frame like the last one (a stopped clock, a still state) costs nothing.
    if (
      shown !== null &&
      shown.colors === colors &&
      sameFrame(shown.frame, frame) &&
      sameRipple(shown.ripple, ripple)
    ) {
      return;
    }
    shown = { frame, colors, ripple };
    paint(g, frame, colors, scale, ripple);
    if (frame.scale !== beat) beat = frame.scale;
    heard = ripple !== null;
  }

  // Kept across the loop's restarts, so a change of state eases the rings.
  let motion: Motion | null = null;

  // Restarted at each change of state, at that state's pace, and when the
  // theme or the reduced-motion preference changes.
  $effect(() => {
    const current = mode;
    const reduced = still;
    void store.state.theme;
    if (!canvas) return;
    // Read once per run: the class on the section and the theme set them.
    const colors = palette(canvas);
    if (reduced) {
      // No loop: a wake's ring stands still, then one frame removes it.
      const woke = wokeAt(store.state);
      const now = untrack(() => store.clock.now());
      untrack(() => show(stillFrame(current), colors, wakeRipple(now, woke, true)));
      const left = rippleLeftMs(now, woke);
      if (left === null) return;
      const id = setTimeout(() => show(stillFrame(current), colors, null), left);
      return () => clearTimeout(id);
    }
    // `draw` reads the store: untracked, or every level would restart the loop.
    const draw = () =>
      untrack(() => {
        const now = store.clock.now();
        const level = follows === null ? 0 : store.state.levels[follows];
        motion = motion === null ? startMotion(current, now, level) : advance(motion, current, level, now);
        show(frameOf(motion, current), colors, wakeRipple(now, wokeAt(store.state), false));
      });
    // Every state moves, the pause calmly: 30 frames a second (§6.5).
    const follows = MODE_MOTION[current].level;
    return runFrames(draw);
  });
</script>

<section class="core mode-{mode}" aria-label={coreTexts.label}>
  <canvas bind:this={canvas} width={SIZE * scale} height={SIZE * scale} aria-hidden="true"></canvas>
  <span class="visually-hidden" role="status">{heard ? texts.orb.woke : ""}</span>
  <div class="center" style:transform={beat === 1 ? null : `scale(${beat})`}>
    <p class="text">
      <!-- The state is read out; the step under way is not, the Activity
           panel lists it already. -->
      <span class="title text-core-word" aria-live="polite">{center.title}</span>
      {#if center.caption !== null}<span class="caption text-core-hint" lang={center.captionLang}>{center.caption}</span>{/if}
    </p>
  </div>
</section>

<style>
  .core {
    /* The state's colour: cyan, grey when paused, amber when waiting; the
       spectrum turns white while Jarvis speaks, as the orb's. */
    --core-color: var(--color-accent);
    --bar-color: var(--core-color);
    --core-mark: var(--color-warning);
    position: relative;
    width: var(--size-core);
    height: var(--size-core);
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .mode-paused {
    --core-color: var(--color-text-muted);
  }
  .mode-speaking {
    --bar-color: var(--color-text);
  }
  .mode-waiting {
    --core-color: var(--color-warning);
  }
  .mode-down {
    --core-color: var(--color-danger);
  }
  .center {
    position: absolute;
    left: var(--size-core-inset);
    top: var(--size-core-inset);
    width: var(--size-core-center);
    height: var(--size-core-center);
    border-radius: 50%;
    background: radial-gradient(circle, var(--color-surface-raised) 0%, var(--color-surface) 70%);
    box-shadow:
      var(--shadow-glow),
      inset 0 0 0 var(--stroke-hairline) var(--color-line-mid);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
  }
  .mode-speaking .center {
    will-change: transform;
  }
  .mode-waiting .center {
    box-shadow:
      var(--shadow-glow-wait),
      inset 0 0 0 var(--stroke-hairline) var(--color-warning-line);
  }
  .text {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: calc(var(--space-4) / var(--core-scale));
    width: 100%;
    text-align: center;
  }
  .title {
    max-width: var(--size-core-word-width);
    color: var(--color-text);
  }
  .mode-waiting .title,
  .mode-down .title {
    color: var(--core-color);
  }
  /* A step's label is the core's, of any length: two lines at most. */
  .caption {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    max-width: var(--size-core-hint-width);
    color: var(--color-text-muted);
  }
</style>
