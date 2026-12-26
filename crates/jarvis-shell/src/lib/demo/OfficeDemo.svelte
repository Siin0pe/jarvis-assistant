<script lang="ts">
  // `?demo=popup_office[&t=<ms>]`: the Office cards at the top
  // right, beside where Word stands. The changes' card opens at 0.3 s and
  // lists its rows one after another; the render's card opens under it at
  // 2.8 s (`OFFICE_TIMELINE`). The document itself is not drawn: it is in
  // Word. The close button or Escape closes both. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import PopupFrame from "../popups/PopupFrame.svelte";
  import { ENTER, frameMotion, type PopupTimes } from "../popups/motion";
  import ChangeList from "../popups/office/ChangeList.svelte";
  import { changeRowAtMs } from "../popups/office/changes";
  import SlideCheck from "../popups/office/SlideCheck.svelte";
  import { STACK_GAP_PX, secondCard } from "../popups/office/place";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { OFFICE_TIMELINE, officeChanges, slideRendered } from "./office";
  import { parseDemoParams } from "./params";
  import { ReplayClock } from "./replay";
  import { DemoTicker } from "./ticker.svelte";

  const params = parseDemoParams(location.search);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);
  const t = texts.popups.office;

  /** The last row has entered, and the render's card too. */
  const settledAfterMs =
    Math.max(changeRowAtMs(officeChanges.changes.length - 1), OFFICE_TIMELINE.slideAfterMs) + ENTER.durationMs;

  const OPEN_AT_MS = OFFICE_TIMELINE.openAtMs;
  let times: PopupTimes = $state({ openedAtMs: OPEN_AT_MS, closedAtMs: null });
  // The render's card has times of its own: it opens later, and closes with the first.
  let slideTimes: PopupTimes = $state({ openedAtMs: OPEN_AT_MS + OFFICE_TIMELINE.slideAfterMs, closedAtMs: null });
  const moving = (now: number) =>
    frameMotion(times, now, prefersReducedMotion.current).moving ||
    frameMotion(slideTimes, now, prefersReducedMotion.current).moving ||
    (times.closedAtMs === null && !prefersReducedMotion.current && now < times.openedAtMs + settledAfterMs);
  const ticker = new DemoTicker(clock, frozen, moving);
  const motion = $derived(frameMotion(times, ticker.now, prefersReducedMotion.current));
  const slideMotion = $derived(frameMotion(slideTimes, ticker.now, prefersReducedMotion.current));
  let said: string | null = $state(null);

  // The render's card follows the changes' card, whatever height its title and
  // rows give it (the mockup's 470 px assumed one-line titles).
  let changesCard: HTMLElement | undefined = $state();
  let slideTop = $state(470);
  let windowHeight = $state(900);
  const slidePlace = $derived(secondCard(slideTop, windowHeight));
  $effect(() => {
    const dialog = changesCard?.querySelector("dialog");
    if (!dialog) return;
    const observer = new ResizeObserver(() => (slideTop = dialog.offsetTop + dialog.offsetHeight + STACK_GAP_PX));
    observer.observe(dialog);
    return () => observer.disconnect();
  });

  function close() {
    if (times.closedAtMs !== null) return;
    const at = clock.now();
    times = { ...times, closedAtMs: at };
    slideTimes = { ...slideTimes, closedAtMs: at };
    ticker.run(at);
  }

  function reopen() {
    const at = clock.now();
    times = { openedAtMs: at, closedAtMs: null };
    slideTimes = { openedAtMs: at + OFFICE_TIMELINE.slideAfterMs, closedAtMs: null };
    ticker.run(at);
  }

  const demoAction = (button: string) => () => (said = `Démo : « ${button} » passera par jarvis.office.`);

  ticker.run(OPEN_AT_MS);
  onDestroy(() => ticker.stop());
</script>

<svelte:window bind:innerHeight={windowHeight} />

<div class="desktop">
  {#if motion.present}
    <div class="card" bind:this={changesCard}>
    <PopupFrame
      placement="side"
      width={448}
      title={t.changes(officeChanges.changes.length, officeChanges.document)}
      subtitle={t.tracked}
      {motion}
      onclose={close}
    >
      <ChangeList
        changes={officeChanges}
        openedAtMs={times.openedAtMs}
        nowMs={ticker.now}
        reducedMotion={prefersReducedMotion.current}
        onaccept={demoAction(t.acceptAll)}
        onshow={demoAction(t.showIn("Word"))}
        oncancel={demoAction(t.cancel)}
      />
    </PopupFrame>
    </div>
  {:else if !frozen && times.closedAtMs !== null}
    <div class="corner"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
  {#if slideMotion.present}
    <PopupFrame
      placement="side"
      width={448}
      top={slidePlace.top}
      right={slidePlace.right}
      title={t.slideAdded(slideRendered.slide, slideRendered.document)}
      motion={slideMotion}
      onclose={close}
    >
      <SlideCheck slide={slideRendered} />
    </PopupFrame>
  {/if}
  {#if said}
    <p class="corner said" role="status">{said}</p>
  {/if}
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    /* The mockup's desktop behind Word, which the HUD does not draw. */
    background: linear-gradient(160deg, #2c353d 0%, #1a2026 100%);
  }

  /* Holds the changes' card only to measure it: the card itself is fixed. */
  .card {
    display: contents;
  }

  .corner {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }

  .said {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }
</style>
