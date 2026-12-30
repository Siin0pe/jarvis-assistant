<script lang="ts">
  // The footer's telemetry (EF-13): the processor, the
  // graphics card and the speed with the curve of their last minute, from
  // `telemetry.tick`, in tabular figures. Only these three. A value the core
  // does not know reads « — ». The names of the processor and of the card
  // measured show over their loads while the pointer or the keyboard is there.
  import type { Lang } from "../../protocol/Lang";
  import type { Reading, Telemetry } from "../../stores/hud";
  import { texts } from "../../texts";
  import Sparkline from "./Sparkline.svelte";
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

<dl class="telemetry num" aria-label={texts.telemetry.label}>
  {#each ["cpu", "gpu", "speed"] as const as name (name)}
    {@const hardware = measured[name]}
    <!-- The keyboard reaches the name as the pointer does (ENF-07); without
         a name there is nothing to stop at. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div class={name} tabindex={hardware === null ? undefined : 0}>
      <dt>{texts.telemetry[name]}</dt>
      <dd class="figure">{shown[name]}</dd>
      <dd><Sparkline path={curves[name]} /></dd>
      {#if hardware !== null}<dd class="tooltip">{hardware}</dd>{/if}
    </div>
  {/each}
</dl>

<style>
  .telemetry {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-16);
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  div {
    display: flex;
    align-items: center;
    gap: 0.3em;
    white-space: nowrap;
  }

  dd {
    margin: 0;
    color: var(--color-text);
  }

  /* Room for the widest load, so the curves do not move at each tick. */
  .cpu .figure,
  .gpu .figure {
    min-width: 5ch;
  }

  .speed .figure {
    min-width: 7ch;
  }

  .cpu,
  .gpu {
    position: relative;
  }

  /* As the corner actions' tooltips, above the load: against it, so the
     pointer can move onto it (WCAG 1.4.13). Transparent rather than hidden:
     a screen reader still reads the name. */
  .tooltip {
    position: absolute;
    z-index: var(--layer-raised);
    bottom: 100%;
    left: 0;
    padding: var(--space-4) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    font-family: var(--font-condensed);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--duration-switch) var(--ease-fade);
  }

  div:hover .tooltip,
  div:focus-visible .tooltip {
    opacity: 1;
    pointer-events: auto;
  }

  @media (prefers-reduced-motion: reduce) {
    .tooltip {
      transition: none;
    }
  }
</style>
