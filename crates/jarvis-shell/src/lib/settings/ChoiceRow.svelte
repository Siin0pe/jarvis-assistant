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
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import Button from "../ui/Button.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import type { ChoiceField, ChoiceWords } from "./choice";
  import { newest } from "./revision";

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

  let read: CoreSettings | null = $state(null);
  /** The value sent and accepted, shown until the core reports a newer revision. */
  let asked: { value: Value; revision: number } | null = $state(null);
  let busy = $state(false);
  let problem: string | null = $state(null);

  const core = $derived(newest(read, settings));
  const current = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.value : core[field];
  });
  let chosen = $derived(current ?? undefined);
  /** The last change of the cards came from an arrow key: it only moves the choice. */
  let arrowed = false;

  async function load(): Promise<void> {
    try {
      const outcome = await send({ type: "settings.get" });
      if (outcome.status === "settings") read = outcome.settings;
    } catch {
      // The choice stays hidden until a reading comes.
    }
  }

  async function choose(value: Value): Promise<void> {
    const base = core;
    if (base === null || busy || value === current) return;
    busy = true;
    problem = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, [field]: value } });
    } catch {
      outcome = { status: "rejected", error: { code: "unavailable", command: "settings.update" } };
      problem = words.unreachable;
    }
    busy = false;
    if (outcome.status === "accepted") {
      asked = { value, revision: base.revision };
      void load();
      return;
    }
    if (outcome.status === "rejected" && outcome.error.code === "conflict") {
      problem = words.conflict;
      void load();
    } else {
      problem ??= words.other;
    }
    chosen = current ?? undefined;
  }

  function onkeydown(event: KeyboardEvent): void {
    // While a change is sent the card refuses the arrow, so no `change` follows.
    if (event.key.startsWith("Arrow")) arrowed = !busy;
    else if (event.key === "Enter" && chosen !== undefined && chosen !== current) {
      event.preventDefault();
      void choose(chosen);
    }
  }

  function onchange(value: Value): void {
    if (arrowed) {
      arrowed = false;
      return;
    }
    void choose(value);
  }

  void load();
</script>

{#if core !== null}
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <fieldset {onkeydown}>
    <legend class="text-label">{words.title}</legend>
    {#each values as value (value)}
      <RadioCard
        {name}
        {value}
        bind:group={chosen}
        title={words.choices[value].title}
        description={words.choices[value].help}
        pending={busy}
        onchange={() => onchange(value)}
      />
    {/each}
    {#if chosen !== undefined && chosen !== current}
      <div><Button variant="primary" onclick={() => void choose(chosen as Value)}>{words.apply}</Button></div>
    {/if}
    {#if problem !== null}
      <p class="note problem" role="alert">{problem}</p>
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

  .note {
    margin: 0;
    font-size: var(--text-small);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
