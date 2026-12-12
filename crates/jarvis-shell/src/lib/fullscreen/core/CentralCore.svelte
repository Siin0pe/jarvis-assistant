<script lang="ts">
  // The full screen's central core (JAR-142): graduated rings, the arcs with
  // their amber mark, the spectrum, and at the centre the state in words
  // and the step under way (JAR-184). It only shows the
  // store's state (ADR-0005). `frames.ts` paces the frames, `motion.ts`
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

  let { store }: { store: HudStore } = $props();

  const mode = $derived(coreMode(store.state));
  const center = $derived(coreCenter(store.state, mode));
  // The system's preference or the core's setting, whichever asks (ENF-07).
  const still = $derived(stillMotion(store.state.settings?.reducedMotion));

  const scale = typeof devicePixelRatio === "number" ? devicePixelRatio : 1;

  let canvas: HTMLCanvasElement | undefined = $state();
  /** The centre's size: it beats while Jarvis speaks. */
  let beat = $state(1);
  /** A wake's ring is drawn (JAR-183): a screen reader says it. */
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
    const { level: follows, moves } = MODE_MOTION[current];
    if (!moves) {
      // Still: one frame, then nothing until the state changes.
      draw();
      return;
    }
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
      <span class="title" aria-live="polite">{center.title}</span>
      {#if center.caption !== null}<span class="caption">{center.caption}</span>{/if}
    </p>
    {#if still}
      <!-- Frozen on purpose (ENF-07): say why, or the user thinks it hangs (JAR-180). -->
      <p class="still">{coreTexts.stillMotion}</p>
    {/if}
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
    width: 560px;
    height: 560px;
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
  .center {
    position: absolute;
    left: 150px;
    top: 150px;
    width: 260px;
    height: 260px;
    border-radius: 50%;
    background: radial-gradient(circle, var(--color-surface-raised) 0%, var(--color-surface) 70%);
    box-shadow:
      var(--shadow-glow),
      inset 0 0 0 1px rgb(var(--color-accent-rgb) / 0.25);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-12);
  }
  .still {
    margin: 0;
    max-width: 190px;
    text-align: center;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
  .mode-speaking .center {
    will-change: transform;
  }
  .mode-waiting .center {
    box-shadow:
      0 0 80px color-mix(in srgb, var(--color-warning) 16%, transparent),
      inset 0 0 0 1px color-mix(in srgb, var(--color-warning) 45%, transparent);
  }
  .text {
    margin: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-6);
    max-width: 210px;
    text-align: center;
  }
  .title {
    font-size: var(--text-subtitle);
    font-weight: var(--weight-light);
    line-height: var(--leading-title);
    color: var(--color-text);
  }
  .mode-waiting .title {
    color: var(--color-warning);
  }
  /* A step's label is the core's, of any length: two lines at most. */
  .caption {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    overflow: hidden;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
</style>
