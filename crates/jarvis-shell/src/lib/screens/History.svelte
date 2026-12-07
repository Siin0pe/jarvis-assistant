<script lang="ts">
  // The history's frame (JAR-136): the list, the search and a session's
  // detail come with JAR-156.
  import type { Navigator } from "../nav/navigator.svelte";
  import { focusOnMount } from "../nav/focus";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let { nav }: { nav: Navigator } = $props();
</script>

<Frame {nav} label={texts.nav.history}>
  {#snippet side()}
    <p class="side-title">{texts.nav.history}</p>
  {/snippet}
  <h1 class="text-title" tabindex="-1" use:focusOnMount>{texts.nav.history}</h1>
  <p class="muted">{texts.screens.notYet}</p>
</Frame>

<style>
  h1 {
    margin: 0;
  }

  .muted {
    margin: var(--space-8) 0 0;
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }
</style>
