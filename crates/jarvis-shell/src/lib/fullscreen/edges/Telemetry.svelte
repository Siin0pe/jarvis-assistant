<script lang="ts">
  // The footer's telemetry (EF-13): the processor, the
  // graphics card and the speed with the curve of their last minute, from
  // `telemetry.tick`, in tabular figures. Only these three. A value the core
  // does not know reads « — ». The names of the processor and of the card
  // measured show over their loads while the pointer or the keyboard is there.
  import type { Lang } from "../../protocol/Lang";
  import type { Reading, Telemetry } from "../../stores/hud";
  import { texts } from "../../texts";
  import Tooltip from "../../ui/Tooltip.svelte";
  import Sparkline from "../../ui/drawing/Sparkline.svelte";
  import { formatTelemetry, sparkPath } from "./telemetry";

  interface Props {
    tick: Telemetry | null;
    history: readonly Reading[];
    /** The processor's name, `null` when the system did not give it. */
    processor: string | null;
    lang: Lang;
  }

  let { tick, history, processor, lang }: Props = $props();

  const shown = $derived(formatTelemetry(tick, lang));
  const measured = $derived({ cpu: processor, gpu: tick?.gpuName ?? null, speed: null });
  // A load is drawn against 100 %, the speed against its fastest reading.
  const fastest = $derived(Math.max(0, ...history.map((reading) => reading.tokensPerSecond ?? 0)));
  const curves = $derived({
    cpu: sparkPath(history, (reading) => reading.cpuPercent, 100),
    gpu: sparkPath(history, (reading) => reading.gpuPercent, 100),
    speed: sparkPath(history, (reading) => reading.tokensPerSecond, fastest),
  });
</script>

<dl class="telemetry num text-caption leading-one" aria-label={texts.telemetry.label}>
  {#each ["cpu", "gpu", "speed"] as const as name (name)}
    {@const hardware = measured[name]}
    <!-- The keyboard reaches the name as the pointer does (ENF-07); without
         a name there is nothing to stop at. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (the focus shows the figure's detail) -->
    <div class={name} tabindex={hardware === null ? undefined : 0}>
      <dt>{texts.telemetry[name]}</dt>
      <dd class="figure">{shown[name]}</dd>
      <dd><Sparkline path={curves[name]} /></dd>
      {#if hardware !== null}<Tooltip side="above-start" as="dd" read>{hardware}</Tooltip>{/if}
    </div>
  {/each}
</dl>

<style>
  .telemetry {
    display: flex;
    gap: var(--space-12);
    margin: 0;
    color: var(--color-text-muted);
  }

  div {
    display: flex;
    align-items: center;
    gap: var(--space-4);
    white-space: nowrap;
  }

  dt,
  .figure {
    flex: none;
  }

  dd {
    margin: 0;
    color: var(--color-text);
  }

  /* The curve gives way first where the line is short. */
  dd:last-of-type:not(.figure) {
    flex: 0 1 var(--size-meter);
  }

  /* Room for the widest load, so the curves do not move at each tick. */
  .cpu .figure,
  .gpu .figure {
    min-width: var(--size-load-figure);
  }

  .speed .figure {
    min-width: var(--size-speed-figure);
  }

  .cpu,
  .gpu {
    position: relative;
  }
</style>
