<script lang="ts">
  // The core's state as the HUD receives it (JAR-137), until the screens
  // exist (JAR-142 onwards): the first journey (JAR-141), then the feed's
  // position, what it lost, and the state each event changes. Real data
  // only: what the core sent.
  import type { HudStore } from "../stores/hud.svelte";
  import Journey from "./Journey.svelte";
  import type { Send } from "./send";

  let { store, send, error }: { store: HudStore; send: Send; error: string | null } = $props();

  const state = $derived(store.state);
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
  <Journey {store} {send} />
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
  .refused {
    color: #ffb4a8;
  }
</style>
