<script lang="ts">
  // The hairlines from the panels to the core, each ending on a dot, drawn as
  // the screen's entry goes.
  import type { Link } from "../../fullscreen/links";

  interface Line {
    link: Link;
    /** How far its panel has come in: the line's opacity. */
    shown: number;
  }

  let {
    width,
    height,
    progress,
    left,
    right,
  }: {
    width: number;
    height: number;
    /** How much of each line is drawn, 0 to 1. */
    progress: number;
    /** `null` when its panel shows none. */
    left: Line | null;
    right: Line | null;
  } = $props();
</script>

{#snippet line({ link, shown }: Line)}
  <g opacity={shown === 1 ? null : shown}>
    <polyline points={link.points} pathLength="1" stroke-dasharray="1" stroke-dashoffset={1 - progress}></polyline>
    <circle cx={link.dot.x} cy={link.dot.y} r="3" opacity={progress > 0 ? 1 : 0}></circle>
  </g>
{/snippet}

<svg class="links" {width} {height} aria-hidden="true">
  {#if left !== null}{@render line(left)}{/if}
  {#if right !== null}{@render line(right)}{/if}
</svg>

<style>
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
</style>
