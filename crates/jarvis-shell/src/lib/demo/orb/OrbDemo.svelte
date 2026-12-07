<script lang="ts">
  // `?demo=orb&stream=<fixture>&t=<ms>&speed=<x>&size=<px>` (dev only): the
  // orb alone, as in the reduced window, fed by a replayed stream (JAR-146).
  import Orb from "../../orb/Orb.svelte";
  import type { HudStore } from "../../stores/hud.svelte";
  import { parseDemoParams } from "../params";
  import { startDemo } from "../start";

  const params = parseDemoParams(location.search);

  let store: HudStore | null = $state(null);
  let error: string | null = $state(null);

  $effect(() => {
    if (params === null) return;
    let stop = () => {};
    let closed = false;
    startDemo({ name: params.stream ?? "orb_cycle", atMs: params.atMs, speed: params.speed })
      .then((demo) => {
        if (demo.kind !== "replay") throw new Error(`${params.stream} is not a stream`);
        stop = demo.stop;
        if (closed) return stop();
        store = demo.store;
      })
      .catch((e: unknown) => (error = e instanceof Error ? e.message : String(e)));
    return () => {
      closed = true;
      stop();
    };
  });
</script>

<div class="stage">
  {#if error !== null}
    <p role="alert">{error}</p>
  {:else if store !== null}
    <Orb {store} size={params?.size ?? 80} />
  {/if}
</div>

<style>
  .stage {
    display: grid;
    place-items: center;
    height: 100%;
    background: var(--color-surface);
  }
</style>
