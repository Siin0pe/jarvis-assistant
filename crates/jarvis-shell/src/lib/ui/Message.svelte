<script lang="ts">
  // What Jarvis says about a state: a failure, something to check, a success or
  // a plain note. The tone gives the colour. The caller gives the role, which
  // says how it is read out, and places it: every rule here weighs nothing, so
  // a caller's class wins.
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";

  interface Props extends HTMLAttributes<HTMLElement> {
    as?: "p" | "span" | "div";
    tone?: "error" | "wait" | "ok" | "neutral";
    /** Framed, the text as a title above `advice`. */
    boxed?: boolean;
    advice?: string | null;
    /** A button that acts on what the message says. */
    action?: Snippet;
    children: Snippet;
  }

  let {
    as = "p",
    tone = "neutral",
    boxed = false,
    advice = null,
    action,
    children,
    class: classes,
    ...rest
  }: Props = $props();
</script>

<svelte:element this={boxed ? "div" : as} {...rest} class={["message", { boxed }, classes]} data-tone={tone}>
  {#if boxed}
    <p class="title">{@render children()}</p>
    {#if advice !== null}
      <p>{advice}</p>
    {/if}
  {:else}{@render children()}{@render action?.()}{/if}
</svelte:element>

<style>
  :where(.message) {
    --tone: var(--color-text-muted);
    margin: 0;
    font-size: var(--text-small);
    color: var(--tone);
  }

  :where(.message[data-tone="error"]) {
    --tone: var(--color-danger);
    --fill: var(--color-danger-fill);
  }

  :where(.message[data-tone="wait"]) {
    --tone: var(--color-warning);
    --fill: var(--color-warning-fill);
  }

  :where(.message[data-tone="ok"]) {
    --tone: var(--color-success);
  }

  :where(.message.boxed) {
    padding: var(--space-12);
    border: var(--stroke-hairline) solid var(--tone);
    background: var(--fill);
    font-size: inherit;
    color: inherit;
  }

  .boxed p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .boxed .title {
    font-weight: var(--weight-semibold);
    color: var(--tone);
  }
</style>
