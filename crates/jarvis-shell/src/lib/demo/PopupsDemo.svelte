<script lang="ts">
  // `?demo=popup_<surface>[&t=<ms>]`: the popup frame of one surface, as
  // its mockup places it (JAR-160). Stopped at `&t=`, it opens at 0.3 s and
  // closes at 3 s (`POPUP_TIMELINE`), so the bench draws both in one GIF;
  // running, it opens once and the close button or Escape closes it, and
  // « Rouvrir » opens it again. The web search (JAR-161) shows its content
  // and follows a longer timeline (`WEB_TIMELINE`): stopped, it points at
  // each citation in turn before closing. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import PopupFrame from "../popups/PopupFrame.svelte";
  import { frameMotion, rowsSettledAfterMs, type PopupTimes } from "../popups/motion";
  import WebSearchPopup from "../popups/web/WebSearchPopup.svelte";
  import Button from "../ui/Button.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import { parseDemoParams } from "./params";
  import {
    POPUP_TIMELINE,
    WEB_TIMELINE,
    pointedAt,
    popupSamples,
    webSample,
    type PopupSample,
    type PopupSurface,
  } from "./popups";
  import { ReplayClock } from "./replay";

  /** At most 30 frames a second (§ 6.5); 1 ms early still counts as on time. */
  const FRAME_MS = 1000 / 30 - 1;

  const params = parseDemoParams(location.search);
  const surface = (params?.name.replace(/^popup_/, "") ?? "web") as PopupSurface;
  const sample: PopupSample | null = surface === "web" ? null : (popupSamples[surface] ?? null);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);

  const timeline = surface === "web" ? WEB_TIMELINE : POPUP_TIMELINE;
  let times: PopupTimes = $state({
    openedAtMs: timeline.openAtMs,
    closedAtMs: frozen ? timeline.closeAtMs : null,
  });
  let now = $state(clock.now());
  const motion = $derived(frameMotion(times, now, prefersReducedMotion.current));
  const elapsedMs = $derived(now - times.openedAtMs);
  /** Still drawing: the frame moves, or the web sources are still coming in. */
  const settledAfterMs = $derived(
    surface === "web" ? rowsSettledAfterMs(webSample.sources.length, prefersReducedMotion.current) : 0,
  );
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
  {#if motion.present && sample === null}
    <WebSearchPopup
      data={webSample}
      {motion}
      {elapsedMs}
      emphasis={frozen ? pointedAt(now) : null}
      onclose={close}
    />
  {:else if motion.present && sample}
    <PopupFrame
      placement={sample.placement}
      width={sample.width}
      title={sample.title}
      subtitle={sample.subtitle}
      privacy={sample.privacy}
      {motion}
      onclose={close}
    >
      <p class="later">Le contenu de cette surface arrive avec {sample.ticket}.</p>
    </PopupFrame>
  {:else if !frozen && times.closedAtMs !== null}
    <div class="reopen"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
  {#if sample?.placement === "orb"}
    <!-- The reduced window, its real size (`NavigationDemo`). -->
    <div class="orb-window">
      <OrbWindow onopen={() => {}} />
    </div>
  {/if}
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    /* The mockups' ground, behind every placement. */
    background: var(--color-bg);
  }

  .later {
    margin: 0;
    color: var(--color-text-muted);
  }

  .reopen {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }

  .orb-window {
    position: absolute;
    right: 32px;
    bottom: 32px;
    width: 96px;
    height: 96px;
  }
</style>
