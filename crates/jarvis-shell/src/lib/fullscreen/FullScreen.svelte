<script lang="ts">
  // The full screen (`01-plein-ecran.png`): the backdrop, the central core,
  // and the Sources and Activity panels linked to it, each in its fixed
  // place. A panel with nothing to show is not drawn, nor is its link: the
  // core stays at the centre with one panel or none. The entry plays once
  // (`entry.ts`); afterwards a panel slides in with its first line and out
  // when the next turn leaves it empty, and its lines grow in
  // (`panels/motion.ts`), all on the store's clock. The minimal view keeps
  // the core alone, in its place.
  import { untrack } from "svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { stillMotion } from "../still";
  import CentralCore from "./core/CentralCore.svelte";
  import { FRAME_MS, runFrames } from "./core/frames";
  import { ENTERED, ENTRY_MS, entryAt, type EntryFrame } from "./entry";
  import { ENTER } from "../popups/motion";
  import ActivityPanel from "./panels/ActivityPanel.svelte";
  import { activityRows, type ActivityRows } from "./panels/activity";
  import { activityMoves, panelMotion } from "./panels/motion";
  import SourcesPanel from "./panels/SourcesPanel.svelte";
  import { sourcesOf, type Source } from "./panels/sources";
  import { LAYOUT, LINK_DROP, linkPoints, type Link } from "./links";
  import { NARROW_PANELS, type NarrowCore } from "./stage";

  let {
    store,
    openedAtMs,
    framed = false,
    panelTop = LAYOUT.panelTop,
    panelMaxHeight = null,
    hideActivity = false,
    hidePanels = false,
    narrowCore = null,
  }: {
    store: HudStore;
    /** When the screen opened, on the store's clock; now when not given. */
    openedAtMs?: number;
    /**
     * Inside the main window's frame: no backdrop of its own, the
     * frame has one, and no entry, so the core shows at once whatever the
     * clock (a stopped demo clock, the core's clock aligned on its snapshot).
     */
    framed?: boolean;
    /** The panels' top, in the layer's px (`stage.ts`). */
    panelTop?: number;
    /** The panels' maximum height, in the layer's px; `null` when unbounded. */
    panelMaxHeight?: number | null;
    /** Hides the Activity panel while recent exchanges are recalled in its place. */
    hideActivity?: boolean;
    /** Hides both panels and their links, in the minimal view. */
    hidePanels?: boolean;
    /** The core's own place when the layer is not scaled (`stage.ts`). */
    narrowCore?: NarrowCore | null;
  } = $props();

  const activity = $derived(activityRows(store.state.turn, store.state.settings?.language));
  const sources = $derived(sourcesOf(store.state.turn));
  const still = $derived(stillMotion(store.state.settings?.reducedMotion));

  let width = $state(1440);

  // Read once: the entry plays once, from the screen's opening.
  const opened = untrack(() => openedAtMs ?? store.clock.now());
  let entry: EntryFrame = $state(ENTERED);
  let now = $state(untrack(() => store.clock.now()));

  /**
   * What a panel last showed, and when it went empty: it stays drawn
   * while it leaves. It goes when the next turn starts, else at once.
   */
  interface Held<T> {
    shown: T;
    leftAtMs: number | null;
  }
  let heldActivity = $state.raw<Held<ActivityRows> | null>(null);
  let heldSources = $state.raw<Held<Source[]> | null>(null);

  $effect.pre(() => {
    const goneAt = store.state.turn?.startedAtMs ?? untrack(() => store.clock.now());
    heldActivity = hold(untrack(() => heldActivity), activity, activity.rows.length > 0, goneAt);
    heldSources = hold(untrack(() => heldSources), sources, sources.length > 0, goneAt);
  });

  function hold<T>(held: Held<T> | null, shown: T, full: boolean, goneAt: number): Held<T> | null {
    if (full) return { shown, leftAtMs: null };
    if (held === null || held.leftAtMs !== null) return held;
    return { shown: held.shown, leftAtMs: goneAt };
  }

  const activityShown = $derived(heldActivity?.shown ?? activity);
  const sourcesShown = $derived(heldSources?.shown ?? sources);
  const activityPanel = $derived(
    panelMotion(activityShown.shownAtMs, heldActivity?.leftAtMs ?? null, now, still),
  );
  const firstSource = $derived(sourcesShown.reduce<number | null>((first, s) => first ?? s.shownAtMs, null));
  const sourcesPanel = $derived(panelMotion(firstSource, heldSources?.leftAtMs ?? null, now, still));
  const showActivity = $derived(
    !hidePanels && !hideActivity && activityShown.rows.length > 0 && activityPanel.present,
  );
  const showSources = $derived(!hidePanels && sourcesShown.length > 0 && sourcesPanel.present);

  $effect(() => {
    // A framed screen does not play the entry; less motion (the system's or
    // the core's setting) shows the end at once (ENF-07).
    const noEntry = framed || still;
    if (noEntry) entry = ENTERED;
    // Each change of what the panels show draws again until it rests.
    void activity;
    void sources;
    void heldActivity;
    void heldSources;
    if (still) {
      now = untrack(() => store.clock.now());
      return;
    }
    let last = Number.NaN;
    // The first frame is drawn inside this effect: untracked, so the state it
    // writes and the motion it reads do not run the effect again.
    return runFrames(() => untrack(() => draw()), FRAME_MS);

    function draw(): boolean {
      const at = store.clock.now();
      now = at;
      const entering = !noEntry && at - opened < ENTRY_MS;
      if (entering) entry = entryAt(at - opened);
      else if (!noEntry) entry = ENTERED;
      const moving =
        entering ||
        activityPanel.moving ||
        sourcesPanel.moving ||
        activityMoves(activityShown, at) ||
        sourcesShown.some((s) => s.shownAtMs !== null && at - s.shownAtMs < ENTER.durationMs);
      // Go on while something moves, and while a demo's clock is not stopped.
      const going = moving && at !== last;
      last = at;
      return going;
    }
  });

  const left = $derived(linkPoints("left", width, panelTop));
  const right = $derived(linkPoints("right", width, panelTop));
  /** How far each panel has come in, its entry and its own motion together. */
  const leftIn = $derived(Math.min(entry.left, sourcesPanel.opacity));
  const rightIn = $derived(Math.min(entry.right, activityPanel.opacity));

  /** A panel 24 px off its place, on its side, at `progress` 0, in place at 1. */
  function slide(side: -1 | 1, progress: number): string | null {
    return progress === 1 ? null : `translateX(${side * 24 * (1 - progress)}px)`;
  }
</script>

{#snippet line(link: Link, shown: number)}
  <g opacity={shown === 1 ? null : shown}>
    <polyline points={link.points} pathLength="1" stroke-dasharray="1" stroke-dashoffset={1 - entry.links}></polyline>
    <circle cx={link.dot.x} cy={link.dot.y} r="3" opacity={entry.links > 0 ? 1 : 0}></circle>
  </g>
{/snippet}

<div
  class="screen"
  class:bare={framed}
  bind:clientWidth={width}
  style:--core-top="{LAYOUT.coreTop}px"
  style:--panel-top="{panelTop}px"
  style:--panel-max-height={panelMaxHeight === null ? null : `${panelMaxHeight}px`}
  style:--panel-margin="{narrowCore === null ? LAYOUT.panelMargin : NARROW_PANELS.margin}px"
  style:--panel-width="{narrowCore === null ? LAYOUT.panelWidth : NARROW_PANELS.width}px"
>
  <svg
    class="links"
    {width}
    height={Math.max(LAYOUT.coreTop + LAYOUT.coreSize, Math.ceil(panelTop + LINK_DROP))}
    aria-hidden="true"
  >
    {#if showSources && left !== null}{@render line(left, sourcesPanel.opacity)}{/if}
    {#if showActivity && right !== null}{@render line(right, activityPanel.opacity)}{/if}
  </svg>

  <div
    class="core"
    style:opacity={entry.core}
    style:top={narrowCore === null ? null : `${narrowCore.top}px`}
    style:transform={narrowCore !== null
      ? `translateX(-50%) scale(${narrowCore.scale})`
      : entry.core === 1
        ? null
        : `translateX(-50%) scale(${0.82 + 0.18 * entry.core}) rotate(${-20 * (1 - entry.core)}deg)`}
  >
    <CentralCore {store} />
  </div>

  {#if showSources}
    <div class="side left" style:opacity={leftIn} style:transform={slide(-1, leftIn)}>
      <SourcesPanel sources={sourcesShown} nowMs={now} {still} />
    </div>
  {/if}
  {#if showActivity}
    <div class="side right" style:opacity={rightIn} style:transform={slide(1, rightIn)}>
      <ActivityPanel rows={activityShown.rows} earlier={activityShown.earlier} nowMs={now} {still} />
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
  /* Inside `Fullscreen.svelte`, the stage scales down on short windows while
     the frame itself clips at the window's edges. */
  .bare {
    background: none;
    overflow: visible;
  }
  /* Centred across; its top and the panels' places come from `LAYOUT`. */
  .core {
    position: absolute;
    left: 50%;
    top: var(--core-top);
    transform: translateX(-50%);
    transform-origin: 50% 0;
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
    stroke-opacity: var(--opacity-link);
    stroke-width: var(--stroke-hairline);
  }
  circle {
    fill: var(--color-accent);
  }
  .side {
    position: absolute;
    top: var(--panel-top);
    width: var(--panel-width);
    display: flex;
    flex-direction: column;
    max-height: var(--panel-max-height, none);
  }
  /* A panel past its room keeps its frame and scrolls inside it. */
  .side > :global(*) {
    min-height: 0;
  }
  .left {
    left: var(--panel-margin);
  }
  .right {
    right: var(--panel-margin);
  }
</style>
