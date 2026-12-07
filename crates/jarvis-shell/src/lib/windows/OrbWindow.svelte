<script lang="ts">
  // The reduced window (JAR-136): borderless and transparent, it holds the
  // orb only; a click on it brings the full screen back. The orb's six
  // states come with JAR-146, the status bubble with JAR-148 and the
  // approval card with JAR-19, which also grow this window.
  import { texts } from "../texts";

  let {
    onopen,
  }: {
    /** Brings the main window back. */
    onopen: () => void;
  } = $props();
</script>

<div class="orb-window">
  <button type="button" class="orb" aria-label={texts.nav.openFullscreen} onclick={onopen}>
    <span class="core" aria-hidden="true"></span>
  </button>
</div>

<style>
  /* The window is transparent (`tauri.conf.json`): so is the page. */
  :global(:root:has(.orb-window)),
  :global(body:has(.orb-window)) {
    background: transparent;
  }

  .orb-window {
    height: 100%;
    display: grid;
    place-items: center;
  }

  .orb {
    width: 80px;
    height: 80px;
    padding: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    border: var(--stroke-hairline) solid var(--color-line);
    background: radial-gradient(circle, var(--color-surface-raised), var(--color-bg) 70%);
    cursor: pointer;
  }

  .orb:hover {
    border-color: var(--color-accent);
  }

  .orb:focus-visible {
    outline-offset: 0;
  }

  .core {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--color-accent);
    opacity: 0.6;
  }
</style>
