<script lang="ts">
  // A wait whose end the window cannot measure, with what is awaited. Still
  // under the reduced motion rule (ENF-07).
  import { stillMotion } from "../../still";
  import ProgressBar from "../../ui/ProgressBar.svelte";

  let { text, reducedMotion }: { text: string; reducedMotion: boolean | null | undefined } = $props();
</script>

<div class="wait text-body" role="status">
  <p>{text}</p>
  <ProgressBar label={text} still={stillMotion(reducedMotion)} />
</div>

<style>
  .wait {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  p {
    margin: 0;
  }
</style>
