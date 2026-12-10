<script lang="ts">
  // The area chosen on the screen (`PopupEcran`): the rest of the screen
  // dimmed, the area bordered by marching ants, and the scan line sweeping
  // it while Jarvis looks. Drawn from the HUD's clock, never by a CSS
  // animation (`look.ts`). Decoration only: the toolbar and the card say
  // what happens, in words.
  import type { LookRect } from "../../protocol/LookRect";
  import { ANTS, antsOffsetPx, scanLine } from "./look";

  interface Props {
    rect: LookRect;
    /** The HUD's clock, in ms. */
    nowMs: number;
    /** Since when Jarvis looks, on the same clock; `null` when he does not. */
    lookingSinceMs: number | null;
    reducedMotion: boolean;
  }

  let { rect, nowMs, lookingSinceMs, reducedMotion }: Props = $props();

  const ants = $derived(antsOffsetPx(nowMs, reducedMotion));
  const scan = $derived(lookingSinceMs === null ? null : scanLine(nowMs - lookingSinceMs, rect.height, reducedMotion));
</script>

<div
  class="selection"
  aria-hidden="true"
  style:left="{rect.x}px"
  style:top="{rect.y}px"
  style:width="{rect.width}px"
  style:height="{rect.height}px"
  style:--dash="{ANTS.dashPx}px"
  style:background-position="{ants}px 0, {-ants}px 100%, 0 {-ants}px, 100% {ants}px"
>
  {#if scan}
    <span class="scan" style:transform="translateY({scan.offsetPx}px)" style:opacity={scan.opacity}></span>
  {/if}
</div>

<style>
  .selection {
    position: absolute;
    box-sizing: border-box;
    overflow: hidden;
    /* Everything outside the area, dimmed: a shadow wider than any screen. */
    box-shadow: 0 0 0 100vmax var(--color-dim);
    /* Four dashed edges, each a gradient repeated along its side. */
    background:
      linear-gradient(90deg, var(--color-accent) 50%, transparent 0) repeat-x top / var(--dash) 1px,
      linear-gradient(90deg, var(--color-accent) 50%, transparent 0) repeat-x bottom / var(--dash) 1px,
      linear-gradient(0deg, var(--color-accent) 50%, transparent 0) repeat-y left / 1px var(--dash),
      linear-gradient(0deg, var(--color-accent) 50%, transparent 0) repeat-y right / 1px var(--dash);
  }

  .scan {
    position: absolute;
    top: 0;
    right: 0;
    left: 0;
    height: 2px;
    background: var(--color-accent);
    box-shadow: 0 0 18px 4px rgb(var(--color-accent-rgb) / 0.45);
  }
</style>
