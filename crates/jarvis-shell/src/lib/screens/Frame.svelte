<script lang="ts">
  // The panel the settings and the history share (mockups `Reglages`,
  // `Historique`): a side navigation ending with « Revenir à Jarvis », and
  // the screen's content.
  import type { Snippet } from "svelte";
  import type { Navigator } from "../nav/navigator.svelte";
  import { FULLSCREEN } from "../nav/screen";
  import { texts } from "../texts";

  let {
    nav,
    label,
    side,
    children,
  }: {
    nav: Navigator;
    /** The side navigation's accessible name. */
    label: string;
    /** The side navigation's entries. */
    side: Snippet;
    /** The screen's content. */
    children: Snippet;
  } = $props();
</script>

<div class="backdrop">
  <div class="panel">
    <nav aria-label={label}>
      {@render side()}
      <button type="button" class="back" onclick={() => nav.open(FULLSCREEN)}>{texts.nav.back}</button>
    </nav>
    <main>
      {@render children()}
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

  nav :global(.side-title) {
    margin: 0;
    padding: 0 var(--space-12) var(--space-18);
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
  }
</style>
