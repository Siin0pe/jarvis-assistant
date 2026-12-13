<script lang="ts">
  // The welcome step (ADR-0072): what Jarvis does in one line.
  // The frame draws the title; these are the step's own words, plain text on the same
  // plane, with no card and no decoration. « Suivant » in the frame starts
  // the journey.
  import { texts } from "../../texts";
</script>

<p class="what">{texts.journey.welcome.what}</p>

<style>
  .what {
    max-width: 560px;
    margin: var(--space-28) 0 0;
    font-size: var(--text-lead);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }
</style>
