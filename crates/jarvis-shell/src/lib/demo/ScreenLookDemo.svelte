<script lang="ts">
  // `?demo=popup_screen[&t=<ms>]`: « Regarder l'écran » over a chart window,
  // with `PopupEcran`'s data (JAR-162). Stopped at `&t=`, it follows
  // `SCREEN_TIMELINE`: the area and its toolbar, « Regarder » at 0.8 s, the
  // scan line, the answer at 3.2 s, so the bench draws it in one GIF.
  // Running, the user chooses the mode and presses « Regarder »; the answer
  // comes after the same wait, « Regarder ailleurs » chooses again, and the
  // close button ends the look. The screen plugin (JAR-25) will report the
  // look and the answer; nothing here leaves the page. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import type { PopupTimes } from "../popups/motion";
  import ScreenLookPopup from "../popups/screen/ScreenLookPopup.svelte";
  import type { LookMode } from "../protocol/LookMode";
  import Button from "../ui/Button.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import { parseDemoParams } from "./params";
  import { SCREEN_LOOK_MS, SCREEN_TIMELINE, screenSample } from "./popups";
  import { ReplayClock } from "./replay";
  import { DemoTicker } from "./ticker";

  const params = parseDemoParams(location.search);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);

  let now = $state(clock.now());
  let mode: LookMode = $state("zone");
  let shown = $state(true);
  let shownAtMs = $state(0);
  // Running: the state the plugin would report. Stopped: read from the timeline.
  let lookingSinceMs: number | null = $state(null);
  let cardTimes: PopupTimes | null = $state(null);
  let note = $state("");

  const view = $derived.by(() => {
    if (!frozen) return { lookingSinceMs, cardTimes };
    const { lookAtMs, answerAtMs } = SCREEN_TIMELINE;
    return {
      lookingSinceMs: now >= lookAtMs && now < answerAtMs ? lookAtMs : null,
      cardTimes: now < answerAtMs ? null : { openedAtMs: answerAtMs, closedAtMs: null },
    };
  });

  /**
   * The ants always move while the area is shown; with reduced motion
   * nothing does (no ants, no scan line, the toolbar and the card at rest at
   * once), so no frame is drawn: each change of state draws one (`changed`).
   */
  const moving = $derived(shown && !prefersReducedMotion.current);

  let answer: ReturnType<typeof setTimeout> | null = null;
  const ticker = new DemoTicker(
    clock,
    () => moving,
    (nowMs) => (now = nowMs),
  );

  /** Brings the drawing up to the clock after a change of state, and draws on while something moves. */
  function changed() {
    now = clock.now();
    ticker.run();
  }

  function look() {
    lookingSinceMs = clock.now();
    note = "";
    answer = setTimeout(() => {
      answer = null;
      lookingSinceMs = null;
      cardTimes = { openedAtMs: clock.now(), closedAtMs: null };
      changed();
    }, SCREEN_LOOK_MS);
    changed();
  }

  /** The card leaves; the area stays for another choice. */
  function lookElsewhere() {
    if (cardTimes !== null && cardTimes.closedAtMs === null) cardTimes = { ...cardTimes, closedAtMs: clock.now() };
    changed();
  }

  function end() {
    if (answer !== null) clearTimeout(answer);
    answer = null;
    shown = false;
    lookingSinceMs = null;
    cardTimes = null;
  }

  function again() {
    shown = true;
    shownAtMs = clock.now();
    changed();
  }

  ticker.run();
  onDestroy(() => {
    ticker.stop();
    if (answer !== null) clearTimeout(answer);
  });
</script>

<div class="desktop">
  <!-- The chart window the user asks about, drawn as `PopupEcran` draws it. -->
  <div class="app" aria-hidden="true">
    <div class="app-bar"></div>
    <div class="app-body">
      <span class="app-title"></span>
      <div class="chart">
        {#each [42, 58, 51, 73, 66, 30] as height, index (index)}
          <span class="bar" class:last={index === 5} style:height="{height}%"></span>
        {/each}
      </div>
    </div>
  </div>

  {#if shown}
    <ScreenLookPopup
      {mode}
      rect={screenSample.areas[mode]}
      nowMs={now}
      {shownAtMs}
      lookingSinceMs={view.lookingSinceMs}
      card={view.cardTimes === null ? null : { answer: screenSample.answer, times: view.cardTimes }}
      reducedMotion={prefersReducedMotion.current}
      onmode={(next) => {
        mode = next;
        changed();
      }}
      onlook={look}
      onsave={() => (note = "L'enregistrement de l'image arrive avec jarvis.screen.")}
      onlookelsewhere={lookElsewhere}
      onclose={end}
    />
  {:else}
    <div class="again"><Button onclick={again}>Regarder à nouveau</Button></div>
  {/if}
  <p class="note" role="status">{note}</p>

  <!-- The reduced window, its real size (`NavigationDemo`). -->
  <div class="orb-window">
    <OrbWindow onopen={() => {}} />
  </div>
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    overflow: hidden;
    background: var(--color-bg);
  }

  .app {
    position: absolute;
    top: 72px;
    left: 80px;
    width: 800px;
    height: 540px;
    overflow: hidden;
    border-radius: var(--radius);
    background: var(--color-surface-raised);
  }

  .app-bar {
    height: 38px;
    border-bottom: var(--stroke-hairline) solid #0c1c26;
  }

  .app-body {
    padding: 28px 36px;
  }

  .app-title {
    display: block;
    width: 200px;
    height: 12px;
    border-radius: var(--radius);
    background: var(--color-bg);
  }

  .chart {
    display: flex;
    align-items: flex-end;
    gap: 20px;
    height: 300px;
    margin-top: 28px;
    padding: 0 8px;
    border-bottom: var(--stroke-hairline) solid var(--color-bg);
  }

  .bar {
    flex: 1;
    border-radius: var(--radius) 0 0;
    background: #12303f;
  }

  .bar.last {
    background: #3f6e80;
  }

  .again {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }

  .note {
    position: absolute;
    bottom: var(--space-24);
    left: var(--space-24);
    margin: 0;
    color: var(--color-text-muted);
  }

  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 96px;
    height: 96px;
  }
</style>
