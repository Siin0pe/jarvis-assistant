<script lang="ts" generics="Field extends ChoiceField">
  // One closed choice of the core's settings that starts the model again
  // (« Contexte », « Carte graphique », « Lecture de l'écran »), as a line
  // with a list or side-by-side choices. The choice is sent whole with
  // `settings.update` at the revision read last, shown until the core reports
  // a newer one, and the settings are read again after it; a refusal puts the
  // choice back where the core says it is. The core starts the model again,
  // and the section's line says so. In a list, the keys that move a closed
  // one (arrows, Home, End, Page, a letter) only move the choice: Enter or the
  // button applies it.
  import type { Send } from "../bridge/send";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import Button from "../ui/Button.svelte";
  import Message from "../ui/Message.svelte";
  import Row from "../ui/Row.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import Select from "../ui/Select.svelte";
  import { SettingChoice, type ChoiceField, type ChoiceWords } from "./choice.svelte";

  type Value = CoreSettings[Field];

  let {
    field,
    values,
    words,
    settings,
    send,
    segmented = false,
    help,
    lines,
    class: extra,
  }: {
    /** The setting this row changes. */
    field: Field;
    /** Every choice, in the order shown. */
    values: readonly Value[];
    words: ChoiceWords<Value>;
    settings: CoreSettings | null;
    send: Send;
    /** The choices side by side, for a few short ones. */
    segmented?: boolean;
    /** The line under the title; without it, the help of the choice held. */
    help?: string;
    /** More lines under the help, said of the choice held. */
    lines?: (current: Value) => readonly string[];
    class?: string;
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
  /** The last key moved the closed list: its change only moves the choice. */
  let moved = false;
  const uid = $props.id();
  const linesId = `${uid}-lines`;
  const problem = $derived(choice.problem?.field === field ? choice.problem.text : null);
  const options = $derived(values.map((value) => ({ value, label: words.choices[value].title })));

  async function choose(value: Value): Promise<void> {
    if (choice.busy || current === null || value === current) return;
    await choice.choose(field, value);
    chosen = current ?? undefined;
  }

  /** A closed list changes its value on these keys, and on a letter typed. */
  function movesList(key: string): boolean {
    return /^(Arrow|Home$|End$|Page)/.test(key) || (key.length === 1 && key !== " ");
  }

  function onkeydown(event: KeyboardEvent): void {
    // With Alt, the arrow opens the list: what is picked there is meant.
    moved = !event.altKey && movesList(event.key);
    if (event.key === "Enter" && chosen !== undefined && chosen !== current) {
      event.preventDefault();
      void choose(chosen as Value);
    }
  }

  function onchange(value: Value): void {
    // Held from the element too: not every DOM lets `bind:value` read it.
    chosen = choice.busy ? (current ?? undefined) : value;
    if (!choice.busy && !moved) void choose(value);
  }

  void choice.load();
</script>

{#snippet list(id: string, helpId: string | undefined)}
  <Select
    {id}
    aria-describedby={[helpId, lines ? linesId : undefined].filter(Boolean).join(" ") || undefined}
    {options}
    bind:value={chosen}
    invalid={problem !== null}
    aria-disabled={choice.busy || undefined}
    {onkeydown}
    onpointerdown={() => (moved = false)}
    onchange={(event) => onchange(event.currentTarget.value as Value)}
  />
  {#if !choice.busy && chosen !== undefined && chosen !== current}
    <Button size="compact" variant="primary" onclick={() => void choose(chosen as Value)}>{words.apply}</Button>
  {/if}
{/snippet}

{#snippet side(titleId: string, helpId: string | undefined)}
  <Segmented {options} value={current} labelledby={titleId} describedby={helpId} disabled={choice.busy} onchoose={(value) => void choose(value)} />
{/snippet}

{#if current !== null}
  <Row
    class={extra}
    title={words.title}
    help={help ?? words.choices[current].help}
    control={segmented ? undefined : list}
    actions={segmented ? side : undefined}
  >
    {#if lines}
      <div id={linesId}>
        {#each lines(current) as line (line)}
          <Message>{line}</Message>
        {/each}
      </div>
    {/if}
    {#if problem !== null}
      <Message tone="error" role="alert">{problem}</Message>
    {/if}
  </Row>
{/if}
