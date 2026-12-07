<script lang="ts">
  // `?demo=popup_<surface>[&t=<ms>]`: the popup frame of one surface, as
  // its mockup places it (JAR-160). Stopped at `&t=`, it opens at 0.3 s and
  // closes at 3 s (`POPUP_TIMELINE`), so the bench draws both in one GIF;
  // running, it opens once and the close button or Escape closes it, and
  // « Rouvrir » opens it again. Dev only.
  import { onDestroy } from "svelte";
  import PopupFrame from "../popups/PopupFrame.svelte";
  import { frameMotion, type PopupPhase } from "../popups/motion";
  import Button from "../ui/Button.svelte";
  import OrbWindow from "../windows/OrbWindow.svelte";
  import { parseDemoParams } from "./params";
  import { POPUP_TIMELINE, popupSamples, type PopupSample, type PopupSurface } from "./popups";
  import { ReplayClock } from "./replay";

  /** At most 30 frames a second (§ 6.5). */
  const FRAME_MS = 1000 / 30;

  const params = parseDemoParams(location.search);
  const surface = (params?.name.replace(/^popup_/, "") ?? "web") as PopupSurface;
  const sample: PopupSample = popupSamples[surface];
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;

  let openAt: number = $state(POPUP_TIMELINE.openAtMs);
  let closeAt: number | null = $state(frozen ? POPUP_TIMELINE.closeAtMs : null);
  let now = $state(clock.now());

  const phase: PopupPhase | null = $derived(
    now < openAt
      ? null
      : closeAt !== null && now >= closeAt
        ? { state: "closing", sinceMs: closeAt }
        : { state: "opening", sinceMs: openAt },
  );
  const motion = $derived(phase === null ? null : frameMotion(phase, now, reducedMotion));

  let frame: number | null = null;
  let last = -Infinity;

  /** Draws frames until the frame stops moving; nothing runs at rest. */
  function animate() {
    if (frozen || frame !== null) return;
    const step = (time: number) => {
      frame = null;
      if (time - last >= FRAME_MS) {
        last = time;
        now = clock.now();
      }
      if (now < openAt || motion?.moving) frame = requestAnimationFrame(step);
    };
    frame = requestAnimationFrame(step);
  }

  function close() {
    if (closeAt !== null && closeAt <= now) return;
    closeAt = clock.now();
    animate();
  }

  function reopen() {
    openAt = clock.now();
    closeAt = null;
    animate();
  }

  animate();
  onDestroy(() => {
    if (frame !== null) cancelAnimationFrame(frame);
  });
</script>

<div class="desktop">
  {#if motion?.present}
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
  {:else if !frozen && closeAt !== null}
    <div class="reopen"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
  {#if sample.placement === "orb"}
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
