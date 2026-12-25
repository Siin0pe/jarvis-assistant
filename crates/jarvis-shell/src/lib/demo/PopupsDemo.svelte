<script lang="ts">
  // `?demo=popup_web[&t=<ms>]`: the web search's popup, as its mockup
  // places it. Stopped at `&t=`, it follows `WEB_TIMELINE`: it opens,
  // points at each citation in turn and closes, so the bench draws it all
  // in one GIF; running, it opens once and the close button or Escape closes
  // it, and « Rouvrir » opens it again. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { frameMotion, rowsSettledAfterMs, type PopupTimes } from "../popups/motion";
  import WebSearchPopup from "../popups/web/WebSearchPopup.svelte";
  import Button from "../ui/Button.svelte";
  import { parseDemoParams } from "./params";
  import { WEB_TIMELINE, pointedAt, webSample } from "./popups";
  import { ReplayClock } from "./replay";

  /** At most 30 frames a second (§ 6.5); 1 ms early still counts as on time. */
  const FRAME_MS = 1000 / 30 - 1;

  const params = parseDemoParams(location.search);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);

  let times: PopupTimes = $state({
    openedAtMs: WEB_TIMELINE.openAtMs,
    closedAtMs: frozen ? WEB_TIMELINE.closeAtMs : null,
  });
  let now = $state(clock.now());
  const motion = $derived(frameMotion(times, now, prefersReducedMotion.current));
  const elapsedMs = $derived(now - times.openedAtMs);
  /** Still drawing: the frame moves, or the web sources are still coming in. */
  const settledAfterMs = $derived(rowsSettledAfterMs(webSample.sources.length, prefersReducedMotion.current));
  const moving = $derived(motion.moving || elapsedMs < settledAfterMs);

  let frame: number | null = null;
  let wait: ReturnType<typeof setTimeout> | null = null;

  /** Draws frames while the frame moves, waiting for its opening first; nothing runs at rest. */
  function animate() {
    if (frozen || frame !== null) return;
    const until = clock.delayUntil(times.openedAtMs) ?? 0;
    if (until > 0) {
      wait = setTimeout(animate, until);
      return;
    }
    let last = -Infinity;
    const step = (time: number) => {
      frame = null;
      if (time - last >= FRAME_MS) {
        last = time;
        now = clock.now();
      }
      if (moving || last !== time) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  }

  function close() {
    if (times.closedAtMs !== null) return;
    times = { ...times, closedAtMs: clock.now() };
    animate();
  }

  function reopen() {
    times = { openedAtMs: clock.now(), closedAtMs: null };
    animate();
  }

  animate();
  onDestroy(() => {
    if (frame !== null) cancelAnimationFrame(frame);
    if (wait !== null) clearTimeout(wait);
  });
</script>

<div class="desktop">
  {#if motion.present}
    <WebSearchPopup
      data={webSample}
      {motion}
      {elapsedMs}
      emphasis={frozen ? pointedAt(now) : null}
      onclose={close}
    />
  {:else if !frozen && times.closedAtMs !== null}
    <div class="reopen"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    /* The mockups' ground, behind every placement. */
    background: var(--color-bg);
  }

  .reopen {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }
</style>
