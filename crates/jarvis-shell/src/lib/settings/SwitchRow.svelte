<script lang="ts">
  // One row of « Fonctions » (mockup `Plugins`): a title naming the switch on
  // the right, its description, then an optional note (where the plugin's
  // work goes, amber when it leaves the computer) and a live line for its
  // state or a refusal.
  import Switch from "../ui/Switch.svelte";

  let {
    title,
    description = null,
    note = null,
    outside = false,
    status = null,
    problem = false,
    checked,
    disabled = false,
    pending = false,
    showSwitch = true,
    onchange,
  }: {
    title: string;
    /** Under the title, if any. */
    description?: string | null;
    /** The line under the description. */
    note?: string | null;
    /** The note says the work leaves the computer. */
    outside?: boolean;
    /** A state or a refusal, read out when it changes. */
    status?: string | null;
    /** The status is a problem. */
    problem?: boolean;
    /** The switch's position, as the core says it. */
    checked: boolean;
    disabled?: boolean;
    /** A command is on its way: the switch reads as disabled but keeps the focus. */
    pending?: boolean;
    /**
     * Whether the switch is drawn: a row whose state cannot be read shows
     * none, so no screen reader announces a position nobody knows.
     */
    showSwitch?: boolean;
    /** The user moved the switch to `on`. */
    onchange: (on: boolean) => void;
  } = $props();

  const id = $props.id();
  /**
   * The drawn position: the core's. A move is put back at once and only
   * asked for; the switch moves when `checked` does.
   */
  let shown = $derived(checked);
</script>

<div class="row">
  <div class="text">
    {#if showSwitch}
      <label for={id}>{title}</label>
    {:else}
      <span class="label">{title}</span>
    {/if}
    {#if description !== null}
      <p id="{id}-description" class="description">{description}</p>
    {/if}
    {#if note !== null}
      <p class="note" class:outside>{note}</p>
    {/if}
    <p class="status" class:problem role="status">{status ?? ""}</p>
  </div>
  {#if showSwitch}
    <Switch
      {id}
      bind:checked={shown}
      {disabled}
      {pending}
      aria-describedby={description === null ? undefined : `${id}-description`}
      onchange={() => {
        const on = shown;
        shown = checked;
        onchange(on);
      }}
    />
  {/if}
</div>

<style>
  /* The mockup's row: text, then a 60 px column for the switch. */
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 60px;
    gap: var(--space-24);
    align-items: start;
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  label {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    cursor: pointer;
  }

  .label {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
  }

  p {
    margin: 0;
  }

  .description {
    margin: var(--space-4) 0 var(--space-8);
    font-size: var(--text-body);
    line-height: 1.5;
    color: var(--color-text-soft);
  }

  .note {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .outside {
    color: var(--color-warning);
  }

  .status {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .status:not(:empty) {
    margin-top: var(--space-4);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
