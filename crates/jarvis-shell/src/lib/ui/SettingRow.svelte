<script lang="ts">
  // One setting: its label and an optional line of help on the left, its
  // control on the right, a line above. Rows stacked as siblings close the
  // list with a line under the last one. The control gets the label's `id`,
  // so clicking the label reaches it and a screen reader names it. Stacked,
  // the label sits above its control, which takes the row's width, with no
  // line: a form's field, as the journey's steps draw them.
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    help?: string;
    /** Receives the id the control must carry, and the help's id. */
    control: Snippet<[id: string, helpId: string | undefined]>;
    /** The label above the control rather than beside it. */
    stacked?: boolean;
  }

  let { label, help, control, stacked = false }: Props = $props();
  const id = $props.id();
  const helpId = $derived(help ? `${id}-help` : undefined);
</script>

{#if stacked}
  <div class="field">
    <label for={id}>{label}</label>
    <div class="control">{@render control(id, helpId)}</div>
    {#if help}<p id={helpId} class="help text-caption">{help}</p>{/if}
  </div>
{:else}
  <div class="row">
    <div class="text">
      <label for={id}>{label}</label>
      {#if help}<p id={helpId} class="help text-caption">{help}</p>{/if}
    </div>
    {@render control(id, helpId)}
  </div>
{/if}

<style>
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-24);
    padding: var(--space-14) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  label {
    cursor: pointer;
  }

  .help {
    margin: var(--space-2) 0 0;
  }

  .field {
    display: flex;
    flex-direction: column;
    width: 100%;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .control {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-8);
  }

  .field .help {
    margin-top: var(--space-6);
  }
</style>
