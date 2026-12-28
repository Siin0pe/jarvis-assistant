<script lang="ts">
  // The language of Jarvis, offered as pressed buttons on the journey's first
  // screens and on « Langue et voix ». The list comes from `LANGUAGES`, the
  // protocol's single declaration (ADR-0175). The buttons are native and
  // pressed with Enter, Space or a click: an arrow key sends no change.
  import { LANGUAGES } from "../i18n";
  import type { Lang } from "../protocol/Lang";
  import { texts } from "../texts";

  let {
    current,
    disabled = false,
    onchoose,
  }: {
    /** The language in use. */
    current: Lang;
    /** A change is on its way. */
    disabled?: boolean;
    onchoose: (language: Lang) => void;
  } = $props();
</script>

<fieldset class="group">
  <legend>{texts.journey.voiceStep.language}</legend>
  <div class="languages">
    {#each LANGUAGES as language (language)}
      <button
        type="button"
        class="language"
        aria-pressed={current === language}
        aria-disabled={disabled}
        onclick={() => onchoose(language)}
      >
        {texts.languages.name(language)}
      </button>
    {/each}
  </div>
</fieldset>

<style>
  .group {
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-8);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-text);
  }

  .languages {
    display: flex;
    gap: var(--space-8);
  }

  .language {
    min-height: var(--target-min);
    padding: 0 var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: transparent;
    color: var(--color-text-soft);
    font: inherit;
    font-size: var(--text-body);
    cursor: pointer;
  }

  .language:hover:not(:disabled) {
    border-color: var(--color-line-strong);
    color: var(--color-text);
  }

  .language[aria-pressed="true"] {
    border-color: var(--color-accent);
    color: var(--color-text);
  }

  .language[aria-disabled="true"] {
    cursor: not-allowed;
  }
</style>
