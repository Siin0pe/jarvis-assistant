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
  import { STEPS_SHOWN, STEPS_SHOWN_LOW, activityRows, type ActivityRows } from "./panels/activity";
  import { activityMoves, panelMotion } from "./panels/motion";
  import SourcesPanel from "./panels/SourcesPanel.svelte";
  import { sourcesOf, type Source } from "./panels/sources";
  import Links from "../ui/drawing/Links.svelte";
  import { LOW_HEIGHT, places, type Places } from "./geometry";

  let {
    store,
    openedAtMs,
    framed = false,
    at: given,
    hidePanels = false,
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
    /** The places of the zones; this screen's own size alone when not given. */
    at?: Places;
    /** Hides both panels and their links, in the minimal view. */
    hidePanels?: boolean;
  } = $props();

  let width = $state(1440);
  let height = $state(900);

  const activity = $derived(
    activityRows(store.state.turn, store.state.settings?.language, height > 0 && height < LOW_HEIGHT ? STEPS_SHOWN_LOW : STEPS_SHOWN),
  );
  const sources = $derived(sourcesOf(store.state.turn));
  const still = $derived(stillMotion(store.state.settings?.reducedMotion));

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
  const at = $derived(
    given ??
      places({
        width,
        height,
        minimal: hidePanels,
        bar: "left",
        card: false,
        notices: false,
        window: "none",
        activity: activity.rows.length > 0,
        startHeight: 0,
        cornerHeight: 0,
        noticesHeight: 0,
        cardHeight: 0,
        raised: 0,
      }),
  );
  const showActivity = $derived(
    !hidePanels &&
      activityShown.rows.length > 0 &&
      activityPanel.present &&
      // A panel leaving goes at its place; one the screen has no room for does not show.
      (at.activity.shown || activity.rows.length === 0),
  );
  const showSources = $derived(!hidePanels && sourcesShown.length > 0 && sourcesPanel.present && at.sources.shown);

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

  /** How far each panel has come in, its entry and its own motion together. */
  const leftIn = $derived(Math.min(entry.left, sourcesPanel.opacity));
  const rightIn = $derived(Math.min(entry.right, activityPanel.opacity));

  /** A panel 24 px off its place, on its side, at `progress` 0, in place at 1. */
  function slide(side: -1 | 1, progress: number): string | null {
    return progress === 1 ? null : `translateX(${side * 24 * (1 - progress)}px)`;
  }
</script>

<div
  class="screen"
  class:bare={framed}
  class:still
  bind:clientWidth={width}
  bind:clientHeight={height}
>
  <Links
    {width}
    {height}
    progress={entry.links}
    left={showSources && at.links.left !== null ? { link: at.links.left, shown: sourcesPanel.opacity } : null}
    right={showActivity && at.links.right !== null ? { link: at.links.right, shown: activityPanel.opacity } : null}
  />

  <div
    class="core"
    style:opacity={entry.core}
    style:--core-scale={at.core.scale}
    style:left="{at.core.x}px"
    style:top="{at.core.top}px"
    style:transform={entry.core === 1
      ? `translateX(-50%) scale(${at.core.scale})`
      : `translateX(-50%) scale(${at.core.scale * (0.82 + 0.18 * entry.core)}) rotate(${-20 * (1 - entry.core)}deg)`}
  >
    <CentralCore {store} activityShown={showActivity && activity.rows.length > 0} />
  </div>

  {#if showSources}
    <div
      class="side left"
      style:left="{at.side}px"
      style:top="{at.sources.top}px"
      style:width="{at.sources.width}px"
      style:max-height="{at.sources.maxHeight}px"
      style:opacity={leftIn}
      style:transform={slide(-1, leftIn)}
    >
      <SourcesPanel sources={sourcesShown} nowMs={now} {still} />
    </div>
  {/if}
  {#if showActivity}
    <div
      class="side right"
      style:right="{at.side}px"
      style:top="{at.activity.top}px"
      style:width="{at.activity.width}px"
      style:max-height="{at.activity.maxHeight}px"
      style:opacity={rightIn}
      style:transform={slide(1, rightIn)}
    >
      <ActivityPanel rows={activityShown.rows} earlier={activityShown.earlier} later={activityShown.later} nowMs={now} {still} />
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
  .core {
    position: absolute;
    transform-origin: 50% 0;
    transition: left var(--duration-enter) var(--ease-out);
  }
  .still .core {
    transition: none;
  }
  .side {
    position: absolute;
    display: flex;
    flex-direction: column;
  }
  /* A panel past its room keeps its frame and scrolls inside it. */
  .side > :global(*) {
    min-height: 0;
  }
</style>
