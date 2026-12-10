<script lang="ts">
  // The welcome step (JAR-264, ADR-0072): what Jarvis does in two sober
  // sentences, then what stays on this computer. The frame draws the title
  // and the lead; these are the step's own words, plain text on the same
  // plane, with no card and no decoration. « Suivant » in the frame starts
  // the journey.
  import { texts } from "../../texts";
</script>

<p class="what">{texts.journey.welcome.what}</p>
<p class="privacy">{texts.journey.welcome.privacy}</p>

<style>
  .what {
    max-width: 560px;
    margin: var(--space-28) 0 0;
    font-size: var(--text-lead);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .privacy {
    max-width: 560px;
    margin: var(--space-20) 0 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }
</style>
