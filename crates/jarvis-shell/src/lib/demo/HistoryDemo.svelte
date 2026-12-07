<script lang="ts">
  // `?demo=history[&t=<ms>]` (and `history_empty`, `history_unavailable`):
  // the history screen, answered by the exchanges `jarvis-protocol` recorded
  // (`exchanges.ts`), on the demo's day. On `history`, the demo clock plays
  // the GIF's script: the list scrolls down, loading the older pages, then
  // « build » is typed in the search. Each instant is rebuilt from the
  // start, so a capture at `t` always shows the same thing. Dev only.
  import { onMount } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { Navigator } from "../nav/navigator.svelte";
  import History from "../screens/History.svelte";
  import { exchangeSend, loadExchanges } from "./exchanges";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";

  let ready: { send: Send; clock: Clock } | null = $state(null);
  // Busy until the script's instant is reached: the capture bench waits.
  let scripting = $state(true);
  let root: HTMLElement | undefined = $state();

  const params = parseDemoParams(location.search);
  const name = params?.name ?? "history";
  const nav = new Navigator({ reduce: async () => {}, restore: async () => {} }, { name: "history" });

  /** Where the list is scrolled to, and what is typed, at `t`. */
  function script(t: number): { scroll: number; query: string } {
    const word = "build";
    if (t >= 3000) return { scroll: 0, query: word.slice(0, Math.min(word.length, Math.floor((t - 3000) / 200) + 1)) };
    const progress = Math.min(1, Math.max(0, (t - 400) / 2000));
    // Ease in and out, as a hand scrolling a list.
    const eased = progress < 0.5 ? 2 * progress * progress : 1 - (-2 * progress + 2) ** 2 / 2;
    return { scroll: Math.round(eased * 1500), query: "" };
  }

  /** Waits until nothing under the demo loads, two frames in a row. */
  async function settle(): Promise<void> {
    let quiet = 0;
    while (quiet < 2) {
      await new Promise((done) => requestAnimationFrame(() => done(undefined)));
      quiet = root?.querySelector('[aria-busy="true"]') ? 0 : quiet + 1;
    }
  }

  onMount(() => {
    void (async () => {
      const set = await loadExchanges(name);
      if (set === null) throw new Error(`no exchanges named ${name}`);
      ready = { send: exchangeSend(set, demoSend), clock: { now: () => set.nowMs } };
      await settle();
      if (name === "history" && params?.atMs != null) {
        const { scroll, query } = script(params.atMs);
        const input = root?.querySelector<HTMLInputElement>('input[type="search"]');
        const list = root?.querySelector<HTMLElement>("[data-history-list]");
        if (query !== "" && input) {
          input.value = query;
          input.dispatchEvent(new Event("input", { bubbles: true }));
          await settle();
        } else if (list) {
          // Each page loaded lengthens the list: scroll again until there.
          for (let i = 0; i < 5 && list.scrollTop < scroll - 1; i++) {
            list.scrollTop = scroll;
            await settle();
          }
        }
      }
      scripting = false;
    })();
  });
</script>

<div class="demo" bind:this={root} aria-busy={scripting}>
  {#if ready !== null}
    <History {nav} send={ready.send} clock={ready.clock} />
  {/if}
</div>

<style>
  .demo {
    height: 100%;
  }
</style>
