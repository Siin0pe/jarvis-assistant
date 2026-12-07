<script lang="ts">
  // The text styles of base.css, then every font weight shipped.
  const styles: { name: string; sample: string }[] = [
    { name: "text-display", sample: "Bonjour, je suis Jarvis" },
    { name: "text-title", sample: "Écoute et mémoire" },
    { name: "text-heading", sample: "Thème clair" },
    { name: "text-section", sample: "Recherche web" },
    { name: "text-answer", sample: "Deux tests d'intégration échouent sur le délai de connexion." },
    { name: "text-body", sample: "Passe l'interface en tons clairs, pour les bureaux lumineux." },
    { name: "text-small", sample: "Lecture de logs/test.log" },
    { name: "text-label", sample: "Réduire" },
    { name: "text-caption", sample: "Modèle local, rien ne quitte cet ordinateur" },
    { name: "text-brand", sample: "JARVIS" },
  ];

  const weights: { family: string; label: string; weights: number[] }[] = [
    { family: "var(--font-sans)", label: "Saira", weights: [300, 400, 500, 600] },
    { family: "var(--font-condensed)", label: "Saira Condensed", weights: [500, 600] },
  ];
</script>

<section aria-labelledby="type-title">
  <h2 id="type-title" class="text-title">Textes</h2>
  <dl class="styles">
    {#each styles as style (style.name)}
      <dt class="text-caption">.{style.name}</dt>
      <dd class={style.name}>{style.sample}</dd>
    {/each}
    <dt class="text-caption">.text-figure .num</dt>
    <dd class="text-figure num">1,3 <span class="text-caption">s</span> · 09:42 · 11:11</dd>
  </dl>

  <h2 class="text-title">Polices</h2>
  {#each weights as font (font.label)}
    <div class="font" style:font-family={font.family}>
      {#each font.weights as weight (weight)}
        <p style:font-weight={weight}>
          <span class="text-caption">{font.label} {weight}</span>
          Jarvis écoute, réfléchit et répond. 0123456789
        </p>
      {/each}
    </div>
  {/each}
</section>

<style>
  h2 {
    margin: 0 0 var(--space-16);
  }

  .styles {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--space-12) var(--space-24);
    align-items: baseline;
    margin: 0 0 var(--space-40);
  }

  dd {
    margin: 0;
  }

  .font p {
    margin: 0 0 var(--space-8);
    font-size: var(--text-subtitle);
  }

  .font p .text-caption {
    display: inline-block;
    width: 200px;
    font-family: var(--font-sans);
    font-weight: var(--weight-regular);
  }

  .font + .font {
    margin-top: var(--space-16);
  }
</style>
