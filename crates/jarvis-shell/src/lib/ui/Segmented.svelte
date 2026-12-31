<script lang="ts" generics="Value extends string">
  // One choice among a few, side by side, the held one filled. Tab reaches
  // the held one, the arrows move the focus, and Enter, Space or a click
  // chooses: an arrow sends no change. While `disabled`, the choices keep the
  // focus and choose nothing.
  import { rovingTarget } from "./roving";

  let {
    options,
    value,
    onchoose,
    label,
    labelledby,
    disabled = false,
    optionClass,
  }: {
    options: readonly { value: Value; label: string }[];
    /** The held choice; `null` when none is. */
    value: string | null;
    /** The user chose another one. */
    onchoose: (value: Value) => void;
    /** The group's accessible name, or `labelledby`. */
    label?: string;
    labelledby?: string;
    disabled?: boolean;
    /** A class of each choice, for the caller. */
    optionClass?: string;
  } = $props();

  let group: HTMLElement | undefined = $state();
  /** The choice the arrows are on, while the focus is in the group. */
  let focused: number | null = $state(null);
  const held = $derived(options.findIndex((option) => option.value === value));
  const stop = $derived(focused ?? Math.max(held, 0));

  function onkeydown(event: KeyboardEvent, index: number): void {
    const target = rovingTarget(event.key, index, options.length);
    if (target === null) return;
    event.preventDefault();
    group?.querySelectorAll("button")[target]?.focus();
  }

  function onfocusout(event: FocusEvent): void {
    if (!group?.contains(event.relatedTarget as Node | null)) focused = null;
  }
</script>

<div class="segmented" role="group" aria-label={label} aria-labelledby={labelledby} bind:this={group} {onfocusout}>
  {#each options as option, index (option.value)}
    <button
      type="button"
      class={optionClass}
      aria-pressed={option.value === value}
      aria-disabled={disabled}
      tabindex={index === stop ? 0 : -1}
      onfocus={() => (focused = index)}
      onkeydown={(event) => onkeydown(event, index)}
      onclick={() => {
        if (!disabled && option.value !== value) onchoose(option.value);
      }}
    >
      {option.label}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    border: var(--stroke-hairline) solid var(--color-line);
  }

  button {
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    border: 0;
    background: transparent;
    color: var(--color-text);
    font-family: var(--button-font, var(--font-condensed));
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
    letter-spacing: var(--button-tracking, var(--tracking-button));
    white-space: nowrap;
    cursor: pointer;
  }

  button:hover {
    background: var(--color-accent-fill);
  }

  button[aria-pressed="true"] {
    color: var(--color-on-accent);
    background: var(--color-accent);
  }

  button[aria-disabled="true"] {
    cursor: not-allowed;
    opacity: var(--opacity-disabled);
  }

  /* Inside the group's line, where the neighbours do not cover the ring. */
  button:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset) - var(--stroke-hairline));
  }

  button[aria-pressed="true"]:focus-visible {
    outline-color: var(--color-on-accent);
  }
</style>
