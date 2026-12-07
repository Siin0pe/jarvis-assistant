<script lang="ts">
  // Demo page `?demo=tokens` (dev only): the design tokens, the text styles and
  // the fonts, so a capture can be compared with the mockups (JAR-132).
  import Palette from "../design/specimen/Palette.svelte";
  import ShapeSpecimen from "../design/specimen/ShapeSpecimen.svelte";
  import TypeSpecimen from "../design/specimen/TypeSpecimen.svelte";
</script>

<div class="page">
  <header>
    <p class="text-brand">JARVIS</p>
    <h1 class="text-display">Jetons de design</h1>
    <p class="text-caption">Valeurs relevées dans les maquettes ; thème clair proposé, contraste d'au moins 4,5:1.</p>
  </header>

  <h2 class="text-title">Couleurs</h2>
  <div class="themes">
    <Palette theme="dark" title="Thème sombre (maquettes)" />
    <Palette theme="light" title="Thème clair (proposé)" />
  </div>

  <TypeSpecimen />
  <ShapeSpecimen />
</div>

<style>
  .page {
    box-sizing: border-box;
    min-height: 100%;
    padding: var(--space-40) var(--space-56) var(--space-64);
    background: radial-gradient(
      circle at 50% 0%,
      var(--color-bg-glow-center) 0%,
      var(--color-bg-glow-mid) 38%,
      var(--color-bg) 75%
    );
  }

  header p,
  h1 {
    margin: 0 0 var(--space-6);
  }

  h2 {
    margin: var(--space-40) 0 var(--space-16);
  }

  .themes {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-24);
    margin-bottom: var(--space-40);
  }
</style>
