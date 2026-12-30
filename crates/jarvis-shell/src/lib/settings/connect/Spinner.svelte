<script lang="ts">
  // A wait whose end the window cannot measure, with what is awaited. Still
  // under the reduced motion rule (ENF-07).
  import { stillMotion } from "../../still";

  let { text, reducedMotion }: { text: string; reducedMotion: boolean | null | undefined } = $props();
</script>

<div class="wait" role="status">
  <span class="spin" class:still={stillMotion(reducedMotion)} aria-hidden="true"></span>
  <p>{text}</p>
</div>

<style>
  .wait {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  p {
    margin: 0;
  }

  .spin {
    flex: none;
    width: var(--space-24);
    height: var(--space-24);
    border: var(--stroke-mark) solid var(--color-line-faint);
    border-top-color: var(--color-accent);
    border-radius: 50%;
    animation: turn var(--duration-caret) linear infinite;
  }

  .still {
    animation: none;
  }

  @keyframes turn {
    to {
      transform: rotate(1turn);
    }
  }
</style>
