<script lang="ts">
  // The area Jarvis looked at (`PopupEcran`): the rest of the screen dimmed
  // and the area bordered by marching ants, drawn from the HUD's clock, never
  // by a CSS animation (`look.ts`). Decoration only: the card says what
  // happened, in words.
  import type { LookRect } from "../../protocol/LookRect";
  import { ANTS, antsOffsetPx } from "./look";

  interface Props {
    rect: LookRect;
    /** The HUD's clock, in ms. */
    nowMs: number;
    reducedMotion: boolean;
  }

  let { rect, nowMs, reducedMotion }: Props = $props();

  const ants = $derived(antsOffsetPx(nowMs, reducedMotion));
</script>

<div
  class="selection"
  aria-hidden="true"
  style:left="{rect.x}px"
  style:top="{rect.y}px"
  style:width="{rect.width}px"
  style:height="{rect.height}px"
  style:--dash="{ANTS.dashPx}px"
  style:--ants="{ants}px"
></div>

<style>
  .selection {
    position: absolute;
    box-sizing: border-box;
    overflow: hidden;
    /* Everything outside the area, dimmed: a shadow wider than any screen. */
    box-shadow: 0 0 0 100vmax var(--color-dim);
  }

  /* The dashes on their own layer: moved on the element that carries the
     shadow, each step repainted the whole screen. */
  .selection::after {
    content: "";
    position: absolute;
    inset: 0;
    will-change: transform;
    /* Four dashed edges, each a gradient repeated along its side. */
    background:
      linear-gradient(90deg, var(--color-accent) 50%, transparent 0) repeat-x var(--ants) top / var(--dash) 1px,
      linear-gradient(90deg, var(--color-accent) 50%, transparent 0) repeat-x calc(-1 * var(--ants)) bottom / var(--dash) 1px,
      linear-gradient(0deg, var(--color-accent) 50%, transparent 0) repeat-y left calc(-1 * var(--ants)) / 1px var(--dash),
      linear-gradient(0deg, var(--color-accent) 50%, transparent 0) repeat-y right var(--ants) / 1px var(--dash);
  }
</style>
