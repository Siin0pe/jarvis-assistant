<script lang="ts">
  // The curve of one indicator's last minute (JAR-195), beside its figure,
  // which says the value: the curve is hidden from a screen reader. Drawn
  // again at each tick only, once a second: nothing animates (§6.5).
  import { SPARK } from "./telemetry";

  let { path }: { path: string } = $props();
</script>

<svg width={SPARK.width} height={SPARK.height} viewBox="0 0 {SPARK.width} {SPARK.height}" aria-hidden="true">
  <path d={path} />
</svg>

<style>
  svg {
    flex: none;
    border-bottom: 1px solid color-mix(in srgb, currentcolor 18%, transparent);
  }

  path {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 1;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
