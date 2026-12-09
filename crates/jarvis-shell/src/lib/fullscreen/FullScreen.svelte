<script lang="ts">
  // The full screen (`01-plein-ecran.png`): the backdrop, the central core,
  // and the Sources and Activity panels linked to it (JAR-144). A panel with
  // nothing to show is not drawn, nor is its link: the core stays at the
  // centre with one panel or none. The entry plays once (`entry.ts`); then
  // only the core's rings move. The header and the answer come with JAR-143
  // and JAR-145.
  import { untrack } from "svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import CentralCore from "./core/CentralCore.svelte";
  import { FRAME_MS, runFrames } from "./core/frames";
  import { ENTERED, ENTRY_MS, entryAt, type EntryFrame } from "./entry";
  import ActivityPanel from "./panels/ActivityPanel.svelte";
  import { activityRows } from "./panels/activity";
  import SourcesPanel from "./panels/SourcesPanel.svelte";
  import { sourcesOf } from "./panels/sources";
  import { LAYOUT, linkPoints, type Link } from "./links";

  let {
    store,
    openedAtMs,
    framed = false,
  }: {
    store: HudStore;
    /** When the screen opened, on the store's clock; now when not given. */
    openedAtMs?: number;
    /**
     * Inside the main window's frame (JAR-180): no backdrop of its own, the
     * frame has one, and no entry, so the core shows at once whatever the
     * clock (a stopped demo clock, the core's clock aligned on its snapshot).
     */
    framed?: boolean;
  } = $props();

  const activity = $derived(activityRows(store.state.turn, store.state.settings?.language));

  let width = $state(1440);

  // Read once: the entry plays once, from the screen's opening.
  const opened = untrack(() => openedAtMs ?? store.clock.now());
  let entry: EntryFrame = $state(ENTERED);

  $effect(() => {
    // A framed screen does not play it; less motion (the system's or the
    // core's setting) shows the end at once (ENF-07).
    if (framed || stillMotion(store.state.settings?.reducedMotion)) {
      entry = ENTERED;
      return;
    }
    let last = Number.NaN;
    return runFrames(() => {
      const now = store.clock.now();
      entry = entryAt(now - opened);
      // Go on until the entry ends, or while a demo's clock is not stopped.
      const going = now - opened < ENTRY_MS && now !== last;
      last = now;
      return going;
    }, FRAME_MS);
  });

  const left = $derived(linkPoints("left", width));
  const right = $derived(linkPoints("right", width));
  const sources = $derived(sourcesOf(store.state.turn));
  const showSources = $derived(sources.length > 0);
  const showActivity = $derived(activity.rows.length > 0);

  /** A panel 24 px off its place, on its side, at `progress` 0, in place at 1. */
  function slide(side: -1 | 1, progress: number): string | null {
    return progress === 1 ? null : `translateX(${side * 24 * (1 - progress)}px)`;
  }
</script>

{#snippet line(link: Link)}
  <polyline points={link.points} pathLength="1" stroke-dasharray="1" stroke-dashoffset={1 - entry.links}></polyline>
  <circle cx={link.dot.x} cy={link.dot.y} r="3" opacity={entry.links > 0 ? 1 : 0}></circle>
{/snippet}

<div
  class="screen"
  class:bare={framed}
  bind:clientWidth={width}
  style:--core-top="{LAYOUT.coreTop}px"
  style:--panel-top="{LAYOUT.panelTop}px"
  style:--panel-margin="{LAYOUT.panelMargin}px"
  style:--panel-width="{LAYOUT.panelWidth}px"
>
  <svg class="links" {width} height={LAYOUT.coreTop + LAYOUT.coreSize} aria-hidden="true">
    {#if showSources}{@render line(left)}{/if}
    {#if showActivity}{@render line(right)}{/if}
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
  .bare {
    background: none;
  }
  /* Centred across; its top and the panels' places come from `LAYOUT`. */
  .core {
    position: absolute;
    left: 50%;
    top: var(--core-top);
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
  .side {
    position: absolute;
    top: var(--panel-top);
    width: var(--panel-width);
  }
  .left {
    left: var(--panel-margin);
  }
  .right {
    right: var(--panel-margin);
  }
</style>
