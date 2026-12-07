<script lang="ts">
  // The footer's telemetry (JAR-145, EF-13): graphics memory, speed and
  // context from the last `telemetry.tick`, in tabular figures. A value the
  // core does not know reads « — ».
  import type { Lang } from "../../protocol/Lang";
  import type { Telemetry } from "../../stores/hud";
  import { texts } from "../../texts";
  import { formatTelemetry } from "./telemetry";

  let { tick, lang }: { tick: Telemetry | null; lang: Lang } = $props();

  const shown = $derived(formatTelemetry(tick, lang, texts.telemetry.units));
</script>

<dl class="telemetry num" aria-label={texts.telemetry.label}>
  <div><dt>{texts.telemetry.memory}</dt><dd>{shown.memory}</dd></div>
  <div><dt>{texts.telemetry.speed}</dt><dd>{shown.speed}</dd></div>
  <div><dt>{texts.telemetry.context}</dt><dd>{shown.context}</dd></div>
</dl>

<style>
  .telemetry {
    display: flex;
    gap: var(--space-28);
    margin: 0;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  div {
    display: flex;
    gap: 0.3em;
    white-space: nowrap;
  }

  dd {
    margin: 0;
    color: var(--color-text);
  }
</style>
