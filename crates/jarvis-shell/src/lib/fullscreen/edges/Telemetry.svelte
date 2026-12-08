<script lang="ts">
  // The footer's telemetry (JAR-145, JAR-195, EF-13): the processor, the
  // graphics card and the speed with the curve of their last minute, then the
  // graphics memory, the first token and the context, from `telemetry.tick`,
  // in tabular figures. A value the core does not know reads « — ».
  import type { Lang } from "../../protocol/Lang";
  import type { Reading, Telemetry } from "../../stores/hud";
  import { texts } from "../../texts";
  import Sparkline from "./Sparkline.svelte";
  import { formatTelemetry, sparkPath } from "./telemetry";

  let { tick, history, lang }: { tick: Telemetry | null; history: readonly Reading[]; lang: Lang } = $props();

  const shown = $derived(formatTelemetry(tick, lang));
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
    <div class={name}>
      <dt>{texts.telemetry[name]}</dt>
      <dd class="figure">{shown[name]}</dd>
      <dd><Sparkline path={curves[name]} /></dd>
    </div>
  {/each}
  <div class="more"><dt>{texts.telemetry.memory}</dt><dd class="figure">{shown.memory}</dd></div>
  <div class="more"><dt>{texts.telemetry.firstToken}</dt><dd class="figure">{shown.firstToken}</dd></div>
  <div class="more"><dt>{texts.telemetry.context}</dt><dd class="figure">{shown.context}</dd></div>
</dl>

<style>
  .telemetry {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-4) var(--space-20);
    margin: 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  div {
    display: flex;
    align-items: center;
    gap: 0.3em;
    white-space: nowrap;
  }

  /* The curves on the first line, the other figures under them: a
     full-width empty line sorted between the two. */
  .telemetry::after {
    content: "";
    order: 1;
    flex-basis: 100%;
    margin-top: calc(-1 * var(--space-4));
  }

  .more {
    order: 2;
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
</style>
