<script lang="ts">
  // The full screen (`01-plein-ecran.png`): the backdrop and the central
  // core. The header, the panels and the answer come with JAR-143 to JAR-145.
  import type { HudStore } from "../stores/hud.svelte";
  import CentralCore from "./core/CentralCore.svelte";

  let { store }: { store: HudStore } = $props();
</script>

<div class="screen">
  <div class="core">
    <CentralCore {store} />
  </div>
</div>

<style>
  .screen {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 100vh;
    overflow: hidden;
    background: radial-gradient(
      circle at 50% 42%,
      var(--color-bg-glow-center) 0%,
      var(--color-bg-glow-mid) 38%,
      var(--color-bg) 75%
    );
    color: var(--color-text);
  }
  /* Where the mockup puts it: centred, 100 px from the top of 900. */
  .core {
    position: absolute;
    left: 50%;
    top: 100px;
    transform: translateX(-50%);
  }
</style>
