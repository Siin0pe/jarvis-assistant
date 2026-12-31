<script lang="ts">
  // `?demo=orbs&t=<ms>` (dev only): the mockup's frame « Le noyau réduit,
  // selon ce que fait Jarvis », each orb fed by the stream of its state.
  // `t` stops their clocks for a capture.
  import Orb from "../../orb/Orb.svelte";
  import { ORB_STATES } from "../../orb/state";
  import type { HudStore } from "../../stores/hud.svelte";
  import { texts } from "../../texts";
  import { parseDemoParams } from "../params";
  import { replayAt } from "./replayAt";
  import { ORB_STREAMS } from "./streams";

  let stores: HudStore[] | null = $state(null);
  let error: string | null = $state(null);

  $effect(() => {
    const clockAt = parseDemoParams(location.search)?.atMs ?? null;
    Promise.all(ORB_STATES.map((s) => replayAt(ORB_STREAMS[s].name, ORB_STREAMS[s].atMs, clockAt)))
      .then((all) => (stores = all))
      .catch((e: unknown) => (error = e instanceof Error ? e.message : String(e)));
  });
</script>

<div class="stage">
  {#if error !== null}
    <p role="alert">{error}</p>
  {:else}
    <section aria-labelledby="orb-states">
      <h2 id="orb-states" class="text-caption weight-medium">{texts.orb.statesTitle}</h2>
      <div class="grid text-caption">
        {#each ORB_STATES as state, i (state)}
          <div class="cell">
            {#if stores !== null}<Orb store={stores[i]} size={64} />{/if}
            <span>{texts.orb.captions[state]}</span>
          </div>
        {/each}
      </div>
    </section>
  {/if}
</div>

<style>
  .stage {
    display: grid;
    place-items: center;
    height: 100%;
    background: var(--color-surface);
  }
  section {
    box-sizing: border-box;
    width: 820px;
    padding: var(--space-16) var(--space-24);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid var(--color-line-faint);
  }
  h2 {
    margin: 0 0 var(--space-16);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-accent);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: var(--space-12);
    text-align: center;
    color: var(--color-text-soft);
  }
  .cell {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-8);
  }
</style>
