<script lang="ts">
  // The status bubble by the orb (JAR-148, mockup 02): « Je t'écoute »,
  // « Je m'en occupe », « En pause », a model starting or down. It leaves
  // by itself when the core's state is back at rest. The live region stays
  // in the page so a screen reader hears each new text; it never takes the
  // focus.
  import { texts } from "../texts";
  import { isAlert, type BubbleKey } from "./bubble";

  let { bubble }: { bubble: BubbleKey | null } = $props();
</script>

<div class="status" role="status">
  {#if bubble !== null}
    {#key bubble}
      <p class="bubble" class:alert={isAlert(bubble)}>{texts.bubble[bubble]}</p>
    {/key}
  {/if}
</div>

<style>
  .status {
    display: flex;
  }

  /* Mockup 02: 10 × 16 px, a dark glass, a faint cyan line, 15 px text,
     fading in over 0.6 s. */
  .bubble {
    margin: 0;
    padding: var(--space-10) var(--space-16);
    white-space: nowrap;
    font-size: var(--text-body);
    color: var(--color-text);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid rgb(var(--color-accent-rgb) / 0.2);
    animation: fade var(--duration-fade) var(--ease-fade) both;
  }

  .alert {
    border-color: var(--color-danger-line);
  }

  @keyframes fade {
    from {
      opacity: 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .bubble {
      animation: none;
    }
  }
</style>
