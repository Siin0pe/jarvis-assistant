<script lang="ts">
  // The reduced window (JAR-136): borderless and transparent, it holds the
  // orb; a click on it brings the full screen back. The orb's six states
  // come with JAR-146 and the approval card with JAR-147. By the orb, the
  // status bubble and the core's notices (JAR-148); the window grows to hold
  // them, then shrinks back to the orb (`fit.ts`).
  import Approval from "../approval/Approval.svelte";
  import type { Send } from "../bridge/send";
  import NoticeStack from "../notices/NoticeStack.svelte";
  import Orb from "../orb/Orb.svelte";
  import { bubbleOf } from "../reduced/bubble";
  import StatusBubble from "../reduced/StatusBubble.svelte";
  import type { HudStore } from "../stores/hud.svelte";
  import { texts } from "../texts";
  import { windowSizeFor, type WindowFit } from "./fit";

  let {
    onopen,
    store = null,
    send,
    fit,
    visible = true,
  }: {
    /** Brings the main window back. */
    onopen: () => void;
    /** The core's state; `null` until the bridge feeds one (JAR-137). */
    store?: HudStore | null;
    /** Sends the commands of what is shown by the orb (`notice.dismiss`). */
    send?: Send;
    /** Sizes the window to what it holds; none in a demo, which draws it. */
    fit?: WindowFit;
    /** `false` while the window is hidden: the orb stops drawing (§6.5). */
    visible?: boolean;
  } = $props();

  // The orb inside the button's hairline border.
  const ORB_SIZE = 78;

  const bubble = $derived(store === null ? null : bubbleOf(store.state));
  let content: HTMLElement | undefined = $state();

  $effect(() => {
    const element = content;
    const window = fit;
    if (element === undefined || window === undefined) return;
    const observer = new ResizeObserver(([entry]) => {
      const [box] = entry.borderBoxSize;
      window.fit(windowSizeFor(box.inlineSize, box.blockSize)).catch((e: unknown) => {
        console.error("the reduced window could not be resized", e);
      });
    });
    observer.observe(element);
    return () => observer.disconnect();
  });
</script>

<div class="orb-window">
  <div class="content" bind:this={content}>
    {#if store !== null && send !== undefined}
      <Approval {store} {send} />
    {/if}
    {#if store !== null}
      <NoticeStack notices={store.state.notices} {send} />
    {/if}
    <div class="row">
      <StatusBubble {bubble} />
      <button type="button" class="orb" aria-label={texts.nav.openFullscreen} onclick={onopen}>
        {#if store !== null}
          <!-- The six states, drawn from the core's events (JAR-146, JAR-182). -->
          <Orb {store} size={ORB_SIZE} {visible} />
        {:else}
          <span class="core" aria-hidden="true"></span>
        {/if}
      </button>
    </div>
  </div>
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
    position: relative;
    overflow: hidden;
  }

  /* Anchored at the bottom right, 8 px in (`ORB_WINDOW_MARGIN`), at its own
     size whatever the window's: the window is sized from it. */
  .content {
    position: absolute;
    right: var(--space-8);
    bottom: var(--space-8);
    width: max-content;
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: var(--space-12);
  }

  /* Mockup 02: the bubble 12 px left of the orb, centred on it. */
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-12);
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
