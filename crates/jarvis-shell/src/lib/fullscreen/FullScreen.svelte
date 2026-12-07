<script lang="ts">
  // The full screen (`01-plein-ecran.png`): the backdrop, the central core,
  // and the Sources and Activity panels linked to it (JAR-144). A panel with
  // nothing to show is not drawn, nor is its link: the core stays at the
  // centre with one panel or none. The entry plays once (`entry.ts`); then
  // only the core's rings move. The header and the answer come with JAR-143
  // and JAR-145.
  import { untrack } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import type { HudStore } from "../stores/hud.svelte";
  import CentralCore from "./core/CentralCore.svelte";
  import { FRAME_MS, runFrames } from "./core/frames";
  import { ENTERED, ENTRY_MS, entryAt, type EntryFrame } from "./entry";
  import ActivityPanel from "./panels/ActivityPanel.svelte";
  import { activityRows } from "./panels/activity";
  import SourcesPanel from "./panels/SourcesPanel.svelte";
  import type { Source } from "./panels/sources";
  import { CORE, linkPoints } from "./links";

  let {
    store,
    openedAtMs,
    sources = [],
  }: {
    store: HudStore;
    /** When the screen opened, on the store's clock; now when not given. */
    openedAtMs?: number;
    /** The pages read for the answer: none until the core says (JAR-170). */
    sources?: Source[];
  } = $props();

  const activity = $derived(activityRows(store.state.turn));

  let width = $state(1440);

  // Read once: the entry plays once, from the screen's opening.
  const opened = untrack(() => openedAtMs ?? store.clock.now());
  let entry: EntryFrame = $state(ENTERED);

  $effect(() => {
    if (prefersReducedMotion.current) {
      entry = ENTERED;
      return;
    }
    let stop: (() => void) | null = null;
    let last = Number.NaN;
    const draw = () => {
      const now = store.clock.now();
      entry = entryAt(now - opened);
      // Ended, or a clock stopped by the demo: nothing more will move.
      // `runFrames` schedules the next frame after this call, so it stops
      // just after.
      if (now - opened >= ENTRY_MS || now === last) queueMicrotask(() => stop?.());
      last = now;
    };
    stop = runFrames(draw, FRAME_MS);
    return () => stop?.();
  });

  const left = $derived(linkPoints("left", width));
  const right = $derived(linkPoints("right", width));
  const showSources = $derived(sources.length > 0);
  const showActivity = $derived(activity.rows.length > 0);

  /** A panel 24 px off its place, on its side, at `progress` 0, in place at 1. */
  function slide(side: -1 | 1, progress: number): string | null {
    return progress === 1 ? null : `translateX(${side * 24 * (1 - progress)}px)`;
  }
</script>

<div class="screen" bind:clientWidth={width}>
  <svg class="links" width={width} height={CORE.top + 2 * CORE.radius} aria-hidden="true">
    {#each [showSources ? left : null, showActivity ? right : null] as link, i (i)}
      {#if link !== null}
        <polyline
          points={link.points}
          pathLength="1"
          stroke-dasharray="1"
          stroke-dashoffset={1 - entry.links}
        ></polyline>
        <circle cx={link.dot.x} cy={link.dot.y} r="3" opacity={entry.links > 0 ? 1 : 0}></circle>
      {/if}
    {/each}
  </svg>

  <div
    class="core"
    style:opacity={entry.core}
    style:transform={entry.core === 1
      ? null
      : `translateX(-50%) scale(${0.82 + 0.18 * entry.core}) rotate(${-20 * (1 - entry.core)}deg)`}
  >
    <CentralCore {store} />
  </div>

  {#if showSources}
    <div class="side left" style:opacity={entry.left} style:transform={slide(-1, entry.left)}>
      <SourcesPanel {sources} />
    </div>
  {/if}
  {#if showActivity}
    <div class="side right" style:opacity={entry.right} style:transform={slide(1, entry.right)}>
      <ActivityPanel rows={activity.rows} earlier={activity.earlier} />
    </div>
  {/if}
</div>

<style>
  .screen {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 100vh;
    overflow: hidden;
    background: radial-gradient(
      circle at 50% 42%,
      var(--color-bg-glow-center) 0%,
      var(--color-bg-glow-mid) 38%,
      var(--color-bg) 75%
    );
    color: var(--color-text);
  }
  /* Where the mockup puts it: centred, 100 px from the top of 900. */
  .core {
    position: absolute;
    left: 50%;
    top: 100px;
    transform: translateX(-50%);
  }
  .links {
    position: absolute;
    left: 0;
    top: 0;
    pointer-events: none;
  }
  polyline {
    fill: none;
    stroke: var(--color-accent);
    stroke-opacity: 0.55;
    stroke-width: 1;
  }
  circle {
    fill: var(--color-accent);
  }
  /* The mockup's panels: 320 px wide, 56 px from the sides, 196 px down. */
  .side {
    position: absolute;
    top: 196px;
    width: 320px;
  }
  .left {
    left: var(--space-56);
  }
  .right {
    right: var(--space-56);
  }
</style>
