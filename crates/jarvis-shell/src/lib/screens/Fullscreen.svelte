<script lang="ts">
  // The full screen's frame (JAR-136): the brand, « Réduire », the ways to
  // the settings and the history, and the keyboard hint. The core, the
  // answer and the panels fill it with JAR-145 and the screens after it;
  // until then it shows what it is given between its parts.
  import type { Snippet } from "svelte";
  import type { Navigator } from "../nav/navigator.svelte";
  import { focusOnMount } from "../nav/focus";
  import { DEFAULT_SECTION } from "../nav/screen";
  import { texts } from "../texts";

  let { nav, children }: { nav: Navigator; children?: Snippet } = $props();
</script>

<div class="fullscreen">
  <header>
    <div>
      <h1 class="brand" tabindex="-1" use:focusOnMount>{texts.brand.name}</h1>
      <p class="tagline">{texts.brand.tagline}</p>
    </div>
    <button type="button" class="reduce" onclick={() => nav.reduce()}>{texts.nav.reduce}</button>
  </header>

  {#if children !== undefined}
    <div class="content">{@render children()}</div>
  {/if}

  <nav class="shortcuts" aria-label="Jarvis">
    <button type="button" onclick={() => nav.open({ name: "settings", section: DEFAULT_SECTION })}>
      {texts.nav.settings}
    </button>
    <button type="button" onclick={() => nav.open({ name: "history" })}>{texts.nav.history}</button>
  </nav>

  <footer>
    <span></span>
    <span>{texts.nav.keys}</span>
  </footer>
</div>

<style>
  .fullscreen {
    position: relative;
    height: 100%;
    overflow: hidden;
    background: radial-gradient(
      circle at 50% 45%,
      var(--color-bg-glow-center),
      var(--color-bg-glow-mid) 45%,
      var(--color-bg) 80%
    );
  }

  header {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: var(--space-36);
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }

  .brand {
    margin: 0;
    font-family: var(--font-condensed);
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.32em;
    color: var(--color-accent);
  }

  .tagline {
    margin: var(--space-4) 0 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  button {
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-text);
    background: none;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    cursor: pointer;
  }

  button:hover {
    border-color: var(--color-accent);
  }

  .reduce {
    min-height: var(--target-min);
    padding: var(--space-10) var(--space-16);
    clip-path: polygon(
      var(--chamfer-md) 0,
      100% 0,
      100% calc(100% - var(--chamfer-md)),
      calc(100% - var(--chamfer-md)) 100%,
      0 100%,
      0 var(--chamfer-md)
    );
  }

  .content {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    top: 140px;
    bottom: 200px;
    overflow: auto;
  }

  .shortcuts {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 140px;
    display: flex;
    justify-content: center;
    gap: var(--space-10);
  }

  .shortcuts button {
    min-height: var(--target-min);
    padding: var(--space-8) var(--space-14);
  }

  footer {
    position: absolute;
    left: var(--space-56);
    right: var(--space-56);
    bottom: var(--space-32);
    display: flex;
    justify-content: space-between;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }
</style>
