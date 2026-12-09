<script lang="ts">
  // The first three mockup steps (JAR-255): welcome, what the machine holds,
  // and the model choice, plus the two machine errors. Static: the model
  // cards move a local choice, nothing is sent. Dev only.
  import RadioCard from "../../ui/RadioCard.svelte";
  import { MACHINE, MODELS, type ModelChoice, type StepKey } from "./data";

  let { step }: { step: StepKey } = $props();

  /** The preselected model, because the example machine holds 8 Go. */
  let model = $state("8");

  const fitting = MODELS.filter((entry) => entry.fits);
  const larger = MODELS.filter((entry) => !entry.fits);

  function describe(entry: ModelChoice): string {
    return `${entry.size} · ${entry.speed} · ${entry.abilities}`;
  }
</script>

{#if step === "bienvenue"}
  <ul class="ob-grid ob-points">
    <li>
      <h2>Tout reste ici</h2>
      <p>Le modèle, la voix et l'écoute travaillent sur cet ordinateur. Ce que tu dis n'est pas envoyé pour être analysé.</p>
    </li>
    <li>
      <h2>Tu lui parles, il agit</h2>
      <p>Une question, un résumé, une lumière à éteindre : Jarvis annonce chaque étape et demande ton accord avant d'agir.</p>
    </li>
    <li>
      <h2>Tu gardes la main</h2>
      <p>Chaque fonction branchée est visible dans les réglages, avec ce qui peut sortir de l'ordinateur.</p>
    </li>
  </ul>
{:else if step === "machine"}
  <div class="ob-found">
    <div>
      <p class="ob-label">Carte graphique</p>
      <p class="ob-strong">{MACHINE.card}</p>
    </div>
    <div>
      <p class="ob-label">Mémoire vidéo</p>
      <p class="ob-strong">{MACHINE.memory}</p>
    </div>
  </div>
  <p class="ob-note">
    Ces valeurs ont été lues au démarrage et restent sur cet ordinateur. Jarvis propose un modèle qui tient dans cette mémoire.
  </p>
{:else if step === "erreur_gpu"}
  <div class="ob-alert">
    <p class="ob-alert-title">Aucune carte graphique</p>
    <p>
      Jarvis peut tout faire sur le processeur. Les réponses seront plus lentes, et la voix prendra plus de temps à répondre.
    </p>
  </div>
  <ul class="ob-list">
    <li>Le modèle de langage fonctionne, plus lentement.</li>
    <li>L'écoute et la voix restent sur cet ordinateur.</li>
    <li>Tu pourras brancher une carte plus tard, dans les réglages.</li>
  </ul>
{:else if step === "erreur_vram"}
  <div class="ob-alert">
    <p class="ob-alert-title">Mémoire vidéo insuffisante</p>
    <p>Jarvis a trouvé {MACHINE.foundForError}. Le plus petit modèle demande {MACHINE.minimum}.</p>
  </div>
  <p class="ob-note">
    Deux issues : prendre un modèle plus léger, ou laisser le processeur s'en charger. Dans les deux cas, rien ne quitte l'ordinateur.
  </p>
{:else if step === "modele"}
  <div class="ob-top-row">
    <p class="ob-note">Tailles et vitesses sont des exemples, pas des mesures. Un fichier GGUF reste sur cet ordinateur.</p>
    <label class="ob-file">
      Choisir un fichier GGUF…
      <input type="file" accept=".gguf" />
    </label>
  </div>

  <fieldset class="ob-fieldset">
    <legend class="ob-label">Adaptés à ta mémoire vidéo ({MACHINE.memory})</legend>
    <div class="ob-grid">
      {#each fitting as entry (entry.key)}
        <RadioCard name="modele" value={entry.key} bind:group={model} title={entry.title} description={describe(entry)}>
          {#snippet aside()}
            {#if entry.recommended}<span class="ob-recommended">Recommandé</span>{/if}
          {/snippet}
        </RadioCard>
      {/each}
    </div>
  </fieldset>

  <fieldset class="ob-fieldset">
    <legend class="ob-label">Pour une carte plus grande</legend>
    <div class="ob-grid ob-three">
      {#each larger as entry (entry.key)}
        <RadioCard name="modele" value={entry.key} bind:group={model} title={entry.title} description={describe(entry)} />
      {/each}
    </div>
  </fieldset>
{/if}
