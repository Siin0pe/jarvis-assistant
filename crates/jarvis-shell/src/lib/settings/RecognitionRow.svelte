<script lang="ts">
  // « Modèle de reconnaissance » (`CoreSettings::recognitionModel`,
  // ADR-0244): light, medium or heavy, in the settings and in the journey's
  // microphone step. The choice is sent whole with `settings.update` at the
  // revision read last, shown until the core reports a newer one, and the
  // settings are read again after it; a refusal leaves the list on what the
  // core holds. While the model chosen downloads, its name in the list says
  // so, and in the settings a line says how far it is; the journey shows that
  // in its download bar, with its label above the list (`stacked`).
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { RecognitionModel } from "../protocol/RecognitionModel";
  import { texts } from "../texts";
  import Select from "../ui/Select.svelte";
  import Row from "../ui/Row.svelte";
  import { SettingChoice } from "./choice.svelte";
  import { isRecognitionModel, recognitionDownload, recognitionOptions } from "./recognition";

  let {
    settings,
    models,
    send,
    changed,
    stacked = false,
    recommended = null,
  }: {
    /** The settings the core last published (`settings.changed`), if any. */
    settings: CoreSettings | null;
    /** The models' installation (`models.state`), if known. */
    models: ModelInstall | null;
    send: Send;
    /** Told after the core accepted a change, so a screen that holds the settings reads them again. */
    changed?: () => void;
    /** The label above the list, as the journey's fields are, and no line of progress. */
    stacked?: boolean;
    /** The model the journey recommends for the processor, said in the list (ADR-0243). */
    recommended?: RecognitionModel | null;
  } = $props();

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<"recognitionModel", RecognitionModel>(send,
    () => settings,
    (shown, model) => ({ ...shown, recognitionModel: model }),
    texts.recognition,
    () => changed?.(),
  );

  const chosen = $derived(choice.shown?.recognitionModel ?? null);
  let value = $derived(chosen ?? "light");
  const options = $derived(recognitionOptions(chosen, models, recommended));
  const download = $derived(stacked ? null : recognitionDownload(models));
  const problem = $derived(choice.problem?.text ?? null);

  async function choose(model: RecognitionModel): Promise<void> {
    if (choice.busy || chosen === null || model === chosen) return;
    await choice.choose("recognitionModel", model);
    value = chosen ?? "light";
  }

  void choice.load();
</script>

<Row class="recognition" title={texts.recognition.label} help={problem ?? download ?? texts.recognition.help} {stacked}>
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
        const picked = event.currentTarget.value;
        if (!choice.busy && isRecognitionModel(picked)) void choose(picked);
      }}
    />
  {/snippet}
</Row>

<style>
  /* As wide as the model held, not as the longest « à télécharger »: the
     help keeps its lines. */
  :global(.recognition select) {
    field-sizing: content;
  }
</style>
