<script lang="ts">
  // The language offered on the journey's first screens, before the user goes
  // further: a `settings.update` of `language`, sent at the core's revision
  // and applied as soon as the core publishes it, so the HUD switches its
  // own texts without a restart (ADR-0175).
  import type { Send } from "../../bridge/send";
  import type { CoreSettings } from "../../protocol/CoreSettings";
  import type { Lang } from "../../protocol/Lang";
  import { SettingChoice } from "../../settings/choice.svelte";
  import { settingsForLanguage } from "../../settings/language";
  import { texts } from "../../texts";
  import LanguageButtons from "../LanguageButtons.svelte";
  import Message from "../../ui/Message.svelte";

  let {
    settings,
    send,
  }: {
    /** The settings as the core last published them. */
    settings: CoreSettings | null;
    /** Sends the choice to the core. */
    send: Send;
  } = $props();

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<"language", Lang>(
    send,
    () => settings,
    settingsForLanguage,
    texts.voice.refused,
  );

  const current = $derived(choice.shown?.language ?? null);
  const problem = $derived(choice.problem?.text ?? null);

  async function choose(language: Lang): Promise<void> {
    if (choice.busy || current === null || language === current) return;
    await choice.choose("language", language);
  }
</script>

{#if current !== null}
  <div class="choice">
    <LanguageButtons
      {current}
      disabled={choice.busy}
      onchoose={(language) => void choose(language)}
    />
    {#if problem !== null}
      <Message tone="error" class="language-problem" role="alert">{problem}</Message>
    {/if}
  </div>
{/if}

<style>
  .choice {
    margin-top: var(--space-32);
  }

  :global(.language-problem) {
    margin: var(--space-12) 0 0;
  }
</style>
