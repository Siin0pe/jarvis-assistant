<script lang="ts">
  // The core's state as the HUD receives it (JAR-137), until the screens
  // exist (JAR-142 onwards): the feed's position, what it lost, and the
  // state each event changes. Real data only: what the core sent.
  import type { HudStore } from "../stores/hud.svelte";

  let { store, error }: { store: HudStore; error: string | null } = $props();

  const state = $derived(store.state);
  const turnText = $derived(state.turn === null ? "—" : state.turn.text || "…");
</script>

<main aria-labelledby="live-title">
  <h1 id="live-title">Diagnostic du pont — événements du cœur</h1>
  <div aria-live="polite">
    {#if error !== null}
      <p class="refused" role="alert">Le flux d'événements ne s'ouvre pas : {error}</p>
    {:else if state.seq === null}
      <p>Connexion au cœur…</p>
    {/if}
  </div>
  <dl>
    <dt>Dernier événement</dt>
    <dd>n° {state.seq ?? "—"}</dd>
    <dt>Événements perdus</dt>
    <dd>{state.lostEvents}</dd>
    <dt>Dernier rechargement</dt>
    <dd>
      {#if state.reloaded === null}
        aucun
      {:else}
        état relu après {state.reloaded.missed} événements perdus
      {/if}
    </dd>
    <dt>Écoute</dt>
    <dd>{state.listen?.value ?? "—"}</dd>
    <dt>Modèle</dt>
    <dd>{state.model?.state ?? "—"}</dd>
    <dt>Voix</dt>
    <dd>{state.voice?.state ?? "—"}</dd>
    <dt>Niveaux</dt>
    <dd>
      micro {state.levels.input} · voix {state.levels.output}
    </dd>
    <dt>Tour</dt>
    <dd>{state.turn?.status ?? "—"}</dd>
  </dl>
  <section aria-labelledby="turn-title">
    <h2 id="turn-title">Réponse</h2>
    <p class="answer">{turnText}</p>
  </section>
</main>

<style>
  main {
    box-sizing: border-box;
    height: 100%;
    overflow: auto;
    padding: 1.5rem;
    /* Light on dark, well past 4.5:1, whatever the theme under it. */
    background: #0b1418;
    color: #d8eef6;
    font-family: system-ui, sans-serif;
  }
  h1 {
    margin: 0 0 0.75rem;
    font-size: 1.25rem;
  }
  h2 {
    margin: 0 0 0.5rem;
    font-size: 1rem;
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 0.35rem 1.5rem;
    margin: 1rem 0;
  }
  dt {
    color: #9fc3d1;
  }
  dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  section {
    border: 1px solid #2c4a56;
    border-radius: 6px;
    padding: 0.75rem 1rem;
  }
  .answer {
    margin: 0;
    font-size: 1.1rem;
    white-space: pre-wrap;
  }
  .refused {
    color: #ffb4a8;
  }
</style>
