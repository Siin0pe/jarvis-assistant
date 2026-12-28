<script lang="ts">
  // « Langue »: the language of the HUD and of the answers
  // (`CoreSettings::language`). The choice is sent whole with
  // `settings.update` at the revision read last, shown until the core reports
  // a newer one, and the settings are read again after it; a refusal leaves
  // the list on what the core holds. The list comes from `LANGUAGES`, the
  // protocol's single declaration (ADR-0175).
  import { tick } from "svelte";
  import type { Send } from "../bridge/send";
  import { LANGUAGES } from "../i18n";
  import type { Lang } from "../protocol/Lang";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Select, { type SelectOption } from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import { SettingChoice } from "./choice.svelte";
  import { settingsForLanguage } from "./language";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const options: SelectOption<Lang>[] = $derived(
    LANGUAGES.map((language) => ({ value: language, label: texts.languages.name(language) })),
  );

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally
  const choice = new SettingChoice<"language", Lang>(
    send,
    () => hud.settings,
    settingsForLanguage,
    texts.voice.refused,
  );

  const current = $derived(choice.shown?.language ?? null);
  const problem = $derived(choice.problem?.text ?? null);
  const unknown = $derived(choice.failed && choice.shown === null ? texts.language.unknown : undefined);
  let value = $derived(current ?? LANGUAGES[0]);

  async function choose(language: Lang): Promise<void> {
    if (choice.busy || current === null || language === current) return;
    await choice.choose("language", language);
    // A refusal may answer before the pick is flushed, and the list would
    // then keep it: flush first, so restoring the value is a change.
    await tick();
    value = current ?? LANGUAGES[0];
  }

  void choice.load();
</script>

<SettingRow label={texts.language.title} help={problem ?? unknown}>
  {#snippet control(id, helpId)}
    <Select
      {id}
      aria-describedby={helpId}
      {options}
      bind:value
      invalid={problem !== null}
      disabled={choice.shown === null}
      aria-disabled={choice.busy || undefined}
      onchange={(event) => {
        if (!choice.busy) void choose(event.currentTarget.value as Lang);
      }}
    />
  {/snippet}
</SettingRow>
