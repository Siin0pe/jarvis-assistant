<script lang="ts">
  // The panel the settings and the history share (mockups `Reglages`,
  // `Historique`): a titled side navigation ending with « Revenir à Jarvis »,
  // and the screen's heading and content.
  import type { Snippet } from "svelte";
  import { focusOnMount } from "../nav/focus";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import { texts } from "../texts";

  let {
    nav,
    label,
    title,
    side,
    children,
  }: {
    nav: Navigator;
    /** The side navigation's title and accessible name. */
    label: string;
    /** The screen's heading. */
    title: string;
    /** The side navigation's entries. */
    side?: Snippet;
    /** The screen's content; until its ticket, a line saying it is not there yet. */
    children?: Snippet;
  } = $props();
</script>

<div class="backdrop">
  <div class="panel">
    <nav aria-label={label}>
      <p class="side-title">{label}</p>
      {@render side?.()}
      <button type="button" class="back" onclick={() => nav.open(FULLSCREEN)}>{texts.nav.back}</button>
    </nav>
    <main>
      <h1 class="text-title" tabindex="-1" use:focusOnMount>{title}</h1>
      {#if children}
        {@render children()}
      {:else}
        <p class="not-yet">{texts.screens.notYet}</p>
      {/if}
    </main>
  </div>
</div>

<style>
  .backdrop {
    height: 100%;
    display: grid;
    place-items: center;
    background: var(--color-bg);
  }

  .panel {
    width: min(1200px, calc(100% - 2 * var(--space-40)));
    height: min(780px, calc(100% - 2 * var(--space-40)));
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    overflow: hidden;
    background: var(--color-surface);
    border-radius: var(--radius);
    box-shadow: var(--shadow-popup);
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-28) var(--space-16);
    background: var(--color-bg-glow-mid);
    border-right: var(--stroke-hairline) solid var(--color-line-faint);
  }

  main {
    padding: var(--space-40) var(--space-56);
    overflow: auto;
  }

  .back {
    margin-top: auto;
    color: var(--color-text-muted);
  }

  /* The side entries of both screens: the mockups' `.nav`. */
  nav :global(button) {
    display: block;
    width: 100%;
    min-height: var(--field-min);
    padding: var(--space-8) var(--space-12);
    text-align: left;
    font: inherit;
    font-size: var(--text-body);
    color: var(--color-text);
    background: none;
    border: 0;
    border-radius: var(--radius);
    cursor: pointer;
  }

  nav :global(button:hover) {
    background: var(--color-surface-raised);
  }

  nav :global(button[aria-current="page"]) {
    background: var(--color-surface-raised);
    font-weight: var(--weight-medium);
  }

  h1 {
    margin: 0;
  }

  .not-yet {
    margin: var(--space-8) 0 0;
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }

  .side-title {
    margin: 0;
    padding: 0 var(--space-12) var(--space-18);
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }
</style>
