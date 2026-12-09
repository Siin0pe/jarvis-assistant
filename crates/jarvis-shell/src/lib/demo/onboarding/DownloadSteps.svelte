<script lang="ts">
  // The download step, the download error, and the last step (JAR-255).
  // Static: the bar shows an example instant, « Mettre en pause » moves this
  // page alone, and the shortcuts are the core's defaults. Dev only.
  import Button from "../../ui/Button.svelte";
  import Kbd from "../../ui/Kbd.svelte";
  import ProgressBar from "../../ui/ProgressBar.svelte";
  import StatusBadge from "../../ui/StatusBadge.svelte";
  import { DOWNLOAD_ITEMS, FAILED_DOWNLOAD, SHORTCUTS, type StepKey } from "./data";

  let { step }: { step: StepKey } = $props();

  /** `&paused` opens the paused state, which the capture bench asks for. */
  let paused = $state(new URLSearchParams(location.search).has("paused"));
  const download = $derived(step === "erreur_telechargement" ? FAILED_DOWNLOAD : DOWNLOAD_ITEMS);
</script>

{#if step === "telechargement" || step === "erreur_telechargement"}
  {#if step === "erreur_telechargement"}
    <div class="ob-alert" role="alert">
      <p class="ob-alert-title">Le téléchargement s'est arrêté</p>
      <p>
        La connexion a été interrompue (exemple). Ce qui est déjà reçu est gardé : « Réessayer » reprend au même endroit.
      </p>
    </div>
  {/if}

  <div class="ob-figures">
    <span class="num">{paused ? "En pause (exemple)" : "8,1 Go sur 13,4 Go (exemple)"}</span>
    <span class="text-caption num">
      {paused ? "Reprise là où le téléchargement s'est arrêté" : "≈ 4 min restantes (exemple)"}
    </span>
  </div>
  <div class="ob-bar">
    <ProgressBar
      label="Téléchargement des modèles"
      value={0.6}
      valueText="8,1 Go sur 13,4 Go (exemple)"
    />
  </div>

  <ul class="ob-rows">
    {#each download as item (item.key)}
      <li>
        <span>{item.label}</span>
        <span class="ob-row-state">
          <span class="text-caption">{item.note}</span>
          <StatusBadge state={item.state} />
        </span>
      </li>
    {/each}
  </ul>

  <p class="ob-note">
    Tu peux fermer Jarvis pendant le téléchargement : il continue en arrière-plan et reprend là où il s'est arrêté.
  </p>

  {#if step === "telechargement"}
    <div class="ob-download-action">
      <Button size="compact" onclick={() => (paused = !paused)}>
        {paused ? "Reprendre" : "Mettre en pause"}
      </Button>
    </div>
    <p class="ob-note" role="status">{paused ? "Téléchargement en pause (exemple)." : ""}</p>
  {/if}
{:else if step === "pret"}
  <ul class="ob-shortcuts">
    {#each SHORTCUTS as shortcut (shortcut.label)}
      <li>
        <span>{shortcut.label}</span>
        <span class="ob-keys">
          {#each shortcut.keys as key (key)}
            <Kbd>{key}</Kbd>
          {/each}
        </span>
      </li>
    {/each}
  </ul>

  <div class="ob-try">
    <p class="ob-label">Premier essai</p>
    <p class="ob-try-question">« Jarvis, quelle heure est-il ? »</p>
    <p class="ob-note">Le raccourci ouvre l'écoute ; la réponse arrive à l'écran et à voix haute.</p>
  </div>
  <p class="ob-note">Tu pourras relancer ce parcours depuis les réglages, sans rien réinstaller.</p>
{/if}

<style>
  .ob-bar {
    margin-top: var(--space-10);
  }
</style>
