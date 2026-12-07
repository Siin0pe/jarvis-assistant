<script lang="ts">
  // The first launch's frame (JAR-136): the model download and its end come
  // with JAR-158, which also decides when Jarvis opens it.
  import { focusOnMount } from "../nav/focus";
  import { texts } from "../texts";
</script>

<main class="onboarding">
  <p class="brand">{texts.brand.name}</p>
  <h1 class="text-display" tabindex="-1" use:focusOnMount>{texts.screens.onboarding}</h1>
  <p class="muted">{texts.screens.notYet}</p>
</main>

<style>
  .onboarding {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
    background: var(--color-bg);
  }

  .brand {
    margin: 0;
    font-family: var(--font-condensed);
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    letter-spacing: 0.32em;
    color: var(--color-accent);
  }

  h1 {
    margin: 0;
  }

  .muted {
    margin: 0;
    font-size: var(--text-lead);
    color: var(--color-text-muted);
  }
</style>
