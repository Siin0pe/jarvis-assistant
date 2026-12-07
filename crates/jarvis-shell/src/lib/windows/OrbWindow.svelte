<script lang="ts">
  // The reduced window (JAR-136): borderless and transparent, it holds the
  // orb only; a click on it brings the full screen back. The orb's six
  // states come with JAR-146 and the status bubble with JAR-148. The
  // approval card (JAR-147) sits above the orb; the window grows to hold it
  // when the orb's ticket sizes the window by its content.
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";

  let {
    onopen,
    store = null,
    send,
  }: {
    /** Brings the main window back. */
    onopen: () => void;
    /** The core's state; `null` until the bridge feeds one (JAR-137). */
    store?: HudStore | null;
    /** Sends the card's answer. */
    send?: Send;
  } = $props();
</script>

<div class="orb-window">
  {#if store !== null && send !== undefined}
    <Approval {store} {send} />
  {/if}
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

  /* The orb at the bottom right, 8 px in from the 96 px window's edges
     (centered in it); the card above it, as on mockup 02. */
  .orb-window {
    box-sizing: border-box;
    height: 100%;
    padding: var(--space-8);
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    justify-content: flex-end;
    gap: var(--space-20);
  }

  .orb {
    flex: none;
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
