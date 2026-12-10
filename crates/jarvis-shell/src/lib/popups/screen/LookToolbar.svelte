<script lang="ts">
  // Under the area (`PopupEcran`): what to look at, « Zone », « Fenêtre »
  // or « Écran entier », and « Regarder ». Each mode is a toggle button
  // (`aria-pressed`) in a labelled group, reached with Tab like every other
  // control of the HUD. While Jarvis looks, the buttons say so and do nothing.
  import { texts } from "../../texts";
  import type { FrameMotion } from "../motion";
  import type { LookMode } from "../../protocol/LookMode";
  import { LOOK_MODES } from "./look";

  interface Props {
    mode: LookMode;
    /** Jarvis is looking: the choice waits for the answer. */
    looking: boolean;
    /** Its entry, from the HUD's clock (`frameMotion`). */
    motion: FrameMotion;
    /** Where it sits: under the area's left edge, in px of the overlay. */
    left: number;
    top: number;
    onmode: (mode: LookMode) => void;
    onlook: () => void;
  }

  let { mode, looking, motion, left, top, onmode, onlook }: Props = $props();
</script>

<div
  class="toolbar"
  role="group"
  aria-label={texts.popups.screen.toolbar}
  style:left="{left}px"
  style:--top="{top}px"
  style:opacity={motion.opacity}
  style:transform="translateY({motion.offsetPx}px)"
>
  {#each LOOK_MODES as choice (choice)}
    <button
      type="button"
      class="segment"
      aria-pressed={choice === mode}
      aria-disabled={looking}
      onclick={() => {
        if (!looking) onmode(choice);
      }}
    >
      {texts.popups.screen.modes[choice]}
    </button>
  {/each}
  <button
    type="button"
    class="segment look"
    aria-disabled={looking}
    onclick={() => {
      if (!looking) onlook();
    }}
  >
    {looking ? texts.popups.screen.looking : texts.popups.screen.look}
  </button>
</div>

<style>
  .toolbar {
    position: absolute;
    /* Under the area, or inside the screen's bottom when the area reaches it. */
    top: min(var(--top), calc(100% - 72px));
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: var(--space-4);
    border: var(--stroke-hairline) solid var(--color-line-strong);
    border-radius: var(--radius);
    background: var(--color-bg);
    box-shadow: var(--shadow-window);
  }

  .segment {
    min-height: var(--field-min);
    padding: 0 var(--space-16);
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--color-text);
    font: var(--weight-medium) var(--text-small) var(--font-sans);
    cursor: pointer;
  }

  .segment:hover:not([aria-disabled="true"]) {
    background: var(--color-accent-fill);
  }

  .segment[aria-pressed="true"] {
    background: rgb(var(--color-accent-rgb) / 0.18);
  }

  /* The mockup's bar is flat: « Regarder » is a filled segment, not the chamfered `Button`. */
  .look {
    margin-left: var(--space-6);
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .look:hover:not([aria-disabled="true"]) {
    background: var(--color-accent);
    filter: brightness(1.08);
  }

  /*
   * While Jarvis looks, the modes wait; « Jarvis regarde… » stays readable.
   * `aria-disabled`, not `disabled`: the button pressed keeps the focus.
   */
  .segment[aria-disabled="true"] {
    cursor: default;
  }

  .segment[aria-disabled="true"]:not(.look) {
    opacity: var(--opacity-disabled);
  }
</style>
