<script lang="ts">
  // The language of Jarvis, offered as a grouped choice on the journey's first
  // screens and on « Langue et voix ». The list comes from `LANGUAGES`, the
  // protocol's single declaration (ADR-0248).
  import { LANGUAGES } from "../i18n";
  import type { Lang } from "../protocol/Lang";
  import { texts } from "../texts";
  import Row from "../ui/Row.svelte";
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
</script>

<Row title={texts.journey.voiceStep.language}>
  {#snippet actions(titleId)}
    <Segmented
      options={LANGUAGES.map((language) => ({ value: language, label: texts.languages.name(language) }))}
      value={current}
      {disabled}
      {onchoose}
      labelledby={titleId}
      optionClass="language"
    />
  {/snippet}
</Row>
