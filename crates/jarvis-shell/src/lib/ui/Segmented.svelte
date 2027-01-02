<script lang="ts" generics="Value extends string">
  // One choice among a few, side by side, the held one filled. Tab and the
  // arrows move the focus, and Enter, Space or a click chooses: an arrow sends
  // no change. While `disabled`, the choices keep the focus and choose
  // nothing.
  import { rovingTarget } from "./roving";

  let {
    options,
    value,
    onchoose,
    label,
    labelledby,
    describedby,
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
    /** What describes the held choice. */
    describedby?: string;
    disabled?: boolean;
    /** A class of each choice, for the caller. */
    optionClass?: string;
  } = $props();

  let group: HTMLElement | undefined = $state();

  function onkeydown(event: KeyboardEvent, index: number): void {
    const target = rovingTarget(event.key, index, options.length);
    if (target === null) return;
    event.preventDefault();
    group?.querySelectorAll("button")[target]?.focus();
  }
</script>

<div class="segmented" role="group" aria-label={label} aria-labelledby={labelledby} bind:this={group}>
  {#each options as option, index (option.value)}
    <button
      type="button"
      class={["text-body weight-medium leading-title", optionClass]}
      aria-pressed={option.value === value}
      aria-disabled={disabled}
      aria-describedby={option.value === value ? describedby : undefined}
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
    font-family: var(--font-condensed);
    letter-spacing: var(--tracking-button);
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

  /* A forced-colors mode paints every ground alike: the held choice takes the
     system's selection colours. */
  @media (forced-colors: active) {
    button[aria-pressed="true"] {
      forced-color-adjust: none;
      color: HighlightText;
      background: Highlight;
    }

    button[aria-pressed="true"]:focus-visible {
      outline-color: HighlightText;
    }
  }
</style>
