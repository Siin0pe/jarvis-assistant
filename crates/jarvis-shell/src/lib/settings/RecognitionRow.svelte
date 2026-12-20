<script lang="ts">
  // « Modèle de reconnaissance » (`CoreSettings::recognitionModel`,
  // ADR-0100): light, medium or heavy, in the settings and in the journey's
  // microphone step. The choice is sent whole with `settings.update` at the
  // revision read last, shown until the core reports a newer one, and the
  // settings are read again after it; a refusal leaves the list on what the
  // core holds. While the model chosen downloads, its name in the list says
  // so, and in the settings a line says how far it is; the journey shows that
  // in its download bar, with its label above the list (`stacked`).
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { RecognitionModel } from "../protocol/RecognitionModel";
  import { texts } from "../texts";
  import Select from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import { isRecognitionModel, recognitionDownload, recognitionOptions, recognitionRefusal } from "./recognition";
  import { newest } from "./revision";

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
    /** The model the journey recommends for the processor, said in the list (ADR-0114). */
    recommended?: RecognitionModel | null;
  } = $props();

  let read: CoreSettings | null = $state(null);
  /** The model sent and accepted, shown until the core reports a newer revision. */
  let asked: { model: RecognitionModel; revision: number } | null = $state(null);
  let busy = $state(false);
  let problem: string | null = $state(null);

  const core = $derived(newest(read, settings));
  const chosen = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.model : core.recognitionModel;
  });
  let value = $derived(chosen ?? "light");
  const options = $derived(recognitionOptions(chosen, models, recommended));
  const download = $derived(stacked ? null : recognitionDownload(models));

  async function load(): Promise<void> {
    try {
      const outcome = await send({ type: "settings.get" });
      if (outcome.status === "settings") read = outcome.settings;
    } catch {
      // The row stays disabled until a reading comes.
    }
  }

  async function choose(model: RecognitionModel): Promise<void> {
    const base = core;
    if (base === null || chosen === null || model === chosen) return;
    busy = true;
    problem = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, recognitionModel: model } });
    } catch {
      outcome = { status: "rejected", error: { code: "unavailable", command: "settings.update" } };
      problem = texts.recognition.unreachable;
    }
    busy = false;
    if (outcome.status === "accepted") {
      asked = { model, revision: base.revision };
      void load();
      changed?.();
      return;
    }
    if (outcome.status === "rejected") {
      problem ??= recognitionRefusal(outcome.error);
      if (outcome.error.code === "conflict") void load();
    }
    value = chosen ?? "light";
  }

  void load();
</script>

<SettingRow label={texts.recognition.label} help={problem ?? download ?? texts.recognition.help} {stacked}>
  {#snippet control(id, helpId)}
    <Select
      {id}
      aria-describedby={helpId}
      {options}
      bind:value
      invalid={problem !== null}
      disabled={core === null}
      aria-disabled={busy || undefined}
      onchange={(event) => {
        const picked = event.currentTarget.value;
        if (!busy && isRecognitionModel(picked)) void choose(picked);
      }}
    />
  {/snippet}
</SettingRow>
