<script lang="ts">
  // A function's mark in « Fonctions »: its icon in a bracketed square, cyan
  // and lit while the function is on, muted while it is off, red when it
  // failed. A function with no icon shows its initial.
  let {
    name,
    on,
    problem = false,
    size = "small",
  }: {
    name: string;
    on: boolean;
    problem?: boolean;
    /** 32 px in the list, 48 px at the head of the function's page. */
    size?: "small" | "large";
  } = $props();
</script>

<span class="tile {size}" class:on class:problem aria-hidden="true">
  <span class="initial">{name.charAt(0)}</span>
</span>

<style>
  .tile {
    position: relative;
    display: grid;
    place-items: center;
    box-sizing: border-box;
    color: var(--color-text-muted);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    clip-path: var(--clip-chamfer-sm);
    transition:
      color var(--duration-switch) var(--ease-out),
      border-color var(--duration-switch) var(--ease-out);
  }

  .small {
    width: 32px;
    height: 32px;
    font-size: var(--text-small);
  }

  .large {
    width: 48px;
    height: 48px;
    font-size: var(--text-heading);
  }

  .on {
    color: var(--color-accent);
    background: var(--color-accent-fill);
    border-color: var(--color-line-strong);
  }

  .problem {
    color: var(--color-danger);
    background: var(--color-danger-fill);
    border-color: var(--color-danger-line);
  }

  .initial {
    font-family: var(--font-condensed);
    font-weight: var(--weight-semibold);
    line-height: 1;
  }

  @media (prefers-reduced-motion: reduce) {
    .tile {
      transition: none;
    }
  }
</style>
