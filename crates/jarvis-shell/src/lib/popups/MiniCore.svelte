<script lang="ts">
  // The small core beside a popup's heading (`PopupWeb.dc.html`, 60 px):
  // the core's rings and center, drawn still. Their turning and beat belong
  // to the orb's states (JAR-146), which run them on the HUD's clock at
  // 30 frames a second at most (§ 6.5); a decoration, hidden from screen
  // readers.
  let { size = 60 }: { size?: number } = $props();
</script>

<svg class="mini-core" width={size} height={size} viewBox="0 0 80 80" aria-hidden="true">
  <circle cx="40" cy="40" r="39" class="ground" />
  <circle cx="40" cy="40" r="35" class="ticks" />
  <circle cx="40" cy="40" r="28" class="arcs" />
  <circle cx="40" cy="40" r="10" class="center" />
</svg>

<style>
  .mini-core {
    flex: none;
  }

  .ground {
    fill: var(--color-bg);
  }

  .ticks {
    fill: none;
    stroke: var(--color-accent);
    stroke-opacity: 0.5;
    stroke-width: 5;
    stroke-dasharray: 1 3.58;
  }

  .arcs {
    fill: none;
    stroke: var(--color-accent);
    stroke-width: 2;
    stroke-dasharray: 40 16 20 100;
  }

  .center {
    fill: var(--color-accent);
    fill-opacity: 0.7;
  }
</style>
