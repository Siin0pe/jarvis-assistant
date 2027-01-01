<script lang="ts">
  // The curve of one indicator's last minute, beside its figure,
  // which says the value: the curve is hidden from a screen reader. Drawn
  // again at each tick only, once a second: nothing animates (§6.5).
  import { SPARK } from "./spark";

  let { path }: { path: string } = $props();
</script>

<svg width={SPARK.width} height={SPARK.height} viewBox="0 0 {SPARK.width} {SPARK.height}" aria-hidden="true">
  <path d={path} />
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: var(--size-meter-height);
    border-bottom: var(--stroke-hairline) solid var(--color-sparkline);
  }

  path {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: var(--stroke-hairline);
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
