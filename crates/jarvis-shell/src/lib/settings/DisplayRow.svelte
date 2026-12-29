<script lang="ts" generics="T extends string">
  // One list of « Affichage »: it stays on `selected`, what the core holds,
  // unless the choice made was taken.
  import Select, { type SelectOption } from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import type { DisplayChoice, DisplayField } from "./display.svelte";

  let {
    choice,
    field,
    label,
    help,
    options,
    selected,
    onchoose,
  }: {
    choice: DisplayChoice;
    field: DisplayField;
    label: string;
    help?: string;
    options: readonly SelectOption<T>[];
    selected: T;
    onchoose: (value: T) => Promise<void>;
  } = $props();

  let value = $derived(selected);
  const problem = $derived(choice.problem?.field === field ? choice.problem.text : null);

  async function choose(chosen: T): Promise<void> {
    // Drawn before the answer, or a refusal within the same update would
    // change nothing and leave the list on the choice.
    value = chosen;
    if (choice.busy || chosen === selected) {
      value = selected;
      return;
    }
    await onchoose(chosen);
    // Refused, or another change on its way: back to what the core holds.
    value = selected;
  }
</script>

<SettingRow {label} help={problem ?? help}>
  {#snippet control(id, helpId)}
    <Select
      {id}
      aria-describedby={helpId}
      {options}
      bind:value
      invalid={problem !== null}
      disabled={choice.shown === null}
      aria-disabled={choice.busy || undefined}
      onchange={(event) => void choose(event.currentTarget.value as T)}
    />
  {/snippet}
</SettingRow>
