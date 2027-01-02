<script lang="ts">
  // One choice of a group shown as a card: a radio button, a title, a line of
  // help, more lines below and an optional aside (a status badge). The model
  // choice of the settings and of the first launch. Arrow keys move between
  // the cards of one `name`, natively.
  import type { Snippet } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";

  interface Props {
    name: string;
    value: string;
    /** The group's chosen value, shared by its cards. */
    group?: string;
    title: string;
    description?: string;
    disabled?: boolean;
    /** A command is on its way: the card reads as disabled but keeps the focus. */
    pending?: boolean;
    aside?: Snippet;
    /** More lines under the help, as a model's download. */
    children?: Snippet;
    onchange?: HTMLInputAttributes["onchange"];
  }

  let {
    name,
    value,
    group = $bindable(),
    title,
    description,
    disabled = false,
    pending = false,
    aside,
    children,
    onchange,
  }: Props = $props();
  const descriptionId = $props.id();
</script>

<label class="card" class:disabled={disabled || pending}>
  <input
    type="radio"
    {name}
    {value}
    {disabled}
    aria-disabled={pending || undefined}
    bind:group
    aria-describedby={description ? descriptionId : undefined}
    onclick={(event) => {
      // A click or an arrow key would still check it: the choice stays on what was sent.
      if (pending) event.preventDefault();
    }}
    {onchange}
  />
  <span>
    <span class="title text-body weight-medium">{title}</span>
    {#if description}<span id={descriptionId} class="description text-body">{description}</span>{/if}
    {@render children?.()}
  </span>
  <span class="aside">{@render aside?.()}</span>
</label>

<style>
  .card {
    display: grid;
    grid-template-columns: var(--size-radio) minmax(0, 1fr) auto;
    gap: var(--space-12);
    align-items: start;
    padding: var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    cursor: pointer;
  }

  .card:not(.disabled):hover {
    border-color: var(--color-line-strong);
  }

  /*
   * The chosen card: a 2 px border in the text colour, the second pixel inside.
   * Read from the radio itself, so a screen that passes `group` without
   * binding it never shows two chosen cards while the core answers.
   */
  .card:has(input:checked) {
    border-color: var(--color-text);
    box-shadow: inset 0 0 0 var(--stroke-hairline) var(--color-text);
  }

  /* The card shows the focus of its radio, which is small and inside it. */
  .card:has(input:focus-visible) {
    outline: var(--focus-ring);
    outline-offset: var(--focus-offset);
  }

  /* The mockup's ring, filled at its centre once chosen. */
  input {
    appearance: none;
    box-sizing: border-box;
    width: var(--size-radio);
    height: var(--size-radio);
    margin: var(--space-4) 0 0;
    border: var(--stroke-hairline) solid var(--color-text-muted);
    border-radius: 50%;
    cursor: inherit;
  }

  input:checked {
    border-color: var(--color-text);
    background: radial-gradient(circle, var(--color-text) 40%, transparent 48%);
  }

  @media (forced-colors: active) {
    input {
      appearance: auto;
    }
  }

  input:focus-visible {
    outline: none;
  }

  input:disabled,
  input[aria-disabled="true"] {
    opacity: var(--opacity-disabled);
  }

  .title {
    display: block;
  }

  .description {
    display: block;
    color: var(--color-text-muted);
  }

  .disabled {
    cursor: not-allowed;
  }

  .disabled .title {
    color: var(--color-text-muted);
  }
</style>
