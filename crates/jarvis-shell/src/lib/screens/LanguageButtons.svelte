<script lang="ts">
  // The language of Jarvis, offered as a grouped choice on the journey's first
  // screens and on « Langue et voix ». The list comes from `LANGUAGES`, the
  // protocol's single declaration (ADR-0175).
  import { LANGUAGES } from "../i18n";
  import type { Lang } from "../protocol/Lang";
  import { texts } from "../texts";
  import Segmented from "../ui/Segmented.svelte";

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

  const id = $props.id();
</script>

<p class="title" {id}>{texts.journey.voiceStep.language}</p>
<Segmented
  options={LANGUAGES.map((language) => ({ value: language, label: texts.languages.name(language) }))}
  value={current}
  {disabled}
  {onchoose}
  labelledby={id}
  optionClass="language"
/>

<style>
  .title {
    margin: 0 0 var(--space-8);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-text);
  }
</style>
