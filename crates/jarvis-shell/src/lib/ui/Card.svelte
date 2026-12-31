<script lang="ts">
  // The line frame of what Jarvis says outside its windows: a message, the
  // orb's reply and the line of a waiting turn. A tone draws the level's bar
  // on the left; a danger takes the whole edge with `failed`.
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import type { NoticeLevel } from "../protocol/NoticeLevel";

  interface Props extends HTMLAttributes<HTMLElement> {
    element?: "article" | "div";
    /** The level the left bar says; without it, no bar. */
    tone?: NoticeLevel;
    /** Something that failed: the whole edge says so. */
    failed?: boolean;
    /** Whether the card rises as it arrives. */
    enter?: boolean;
    children: Snippet;
  }

  let {
    element = "div",
    tone,
    failed = false,
    enter = true,
    class: classes,
    children,
    ...rest
  }: Props = $props();

  const bar = $derived(failed ? "error" : tone);
</script>

<svelte:element
  this={element}
  {...rest}
  class={["line-card frame-line", bar && ["toned", bar], { failed, enter }, classes]}
>
  {@render children()}
</svelte:element>

<style>
  .line-card {
    --level: var(--color-accent);
    position: relative;
    box-sizing: border-box;
    padding: var(--space-12) var(--space-16);
  }

  .success {
    --level: var(--color-success);
  }

  .warning {
    --level: var(--color-warning);
  }

  .error {
    --level: var(--color-danger);
  }

  .failed {
    border-color: var(--color-danger-line);
  }

  .toned {
    border-left: var(--stroke-mark) solid var(--level);
  }

  .enter {
    animation: up var(--duration-enter) var(--ease-out) both;
  }

  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .enter {
      animation: none;
    }
  }
</style>
