<script lang="ts">
  // The welcome step (ADR-0072): what Jarvis does in one line.
  // The frame draws the title; these are the step's own words, plain text on the same
  // plane, with no card and no decoration. « Suivant » in the frame starts
  // the journey.
  import { texts } from "../../texts";
</script>

<p class="what text-body">{texts.journey.welcome.what}</p>

<style>
  .what {
    max-width: var(--width-prose);
    margin: var(--space-24) 0 0;
    color: var(--color-text-soft);
  }
</style>
