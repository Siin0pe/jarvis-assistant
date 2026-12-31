<script lang="ts" generics="Field extends ChoiceField">
  // One closed choice of the core's settings that starts the model again
  // (« Lecture de l'écran », « Carte graphique »), as radio cards. The
  // choice is sent whole with `settings.update` at the revision read last,
  // shown until the core reports a newer one, and the settings are read
  // again after it; a refusal puts the choice back where the core says it
  // is. The core starts the model again, and the section's line says so.
  // Arrow keys only move the choice, as the model cards do: Enter or the
  // button applies it, a click applies it at once.
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import Button from "../ui/Button.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import { SettingChoice, type ChoiceField, type ChoiceWords } from "./choice.svelte";
  import Message from "../ui/Message.svelte";

  type Value = CoreSettings[Field];

  let {
    field,
    name,
    values,
    words,
    settings,
    send,
  }: {
    /** The setting this row changes. */
    field: Field;
    /** The radio group's name. */
    name: string;
    /** Every choice, in the order shown. */
    values: readonly Value[];
    words: ChoiceWords<Value>;
    settings: CoreSettings | null;
    send: Send;
  } = $props();

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<Field, Value>(send,
    () => settings,
    (shown, value) => {
      const changed: CoreSettings = { ...shown };
      Object.assign(changed, { [field]: value });
      return changed;
    },
    words,
  );

  const current = $derived.by(() => {
    const shown = choice.shown;
    return shown === null ? null : (shown[field] as Value);
  });
  let chosen = $derived(current ?? undefined);
  /** The last change of the cards came from an arrow key: it only moves the choice. */
  let arrowed = false;
  const problem = $derived(choice.problem?.field === field ? choice.problem.text : null);

  async function choose(value: Value): Promise<void> {
    if (choice.busy || current === null || value === current) return;
    await choice.choose(field, value);
    chosen = current ?? undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    // While a change is sent the card refuses the arrow, so no `change` follows.
    if (event.key.startsWith("Arrow")) arrowed = !choice.busy;
    else if (event.key === "Enter" && chosen !== undefined && chosen !== current) {
      event.preventDefault();
      void choose(chosen as Value);
    }
  }

  function onchange(value: Value): void {
    if (arrowed) {
      arrowed = false;
      return;
    }
    void choose(value);
  }

  void choice.load();
</script>

{#if choice.shown !== null}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions (the group reads the keys of its controls) -->
  <fieldset {onkeydown}>
    <legend class="text-caption weight-medium">{words.title}</legend>
    {#each values as value (value)}
      <RadioCard
        {name}
        {value}
        bind:group={chosen}
        title={words.choices[value].title}
        description={words.choices[value].help}
        pending={choice.busy}
        onchange={() => onchange(value)}
      />
    {/each}
    {#if chosen !== undefined && chosen !== current}
      <div><Button variant="primary" onclick={() => void choose(chosen as Value)}>{words.apply}</Button></div>
    {/if}
    {#if problem !== null}
      <Message tone="error" role="alert">{problem}</Message>
    {/if}
  </fieldset>
{/if}

<style>
  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin: var(--space-24) 0 0;
    padding: 0;
    border: 0;
  }

  legend {
    margin-bottom: var(--space-8);
    padding: 0;
  }
</style>
