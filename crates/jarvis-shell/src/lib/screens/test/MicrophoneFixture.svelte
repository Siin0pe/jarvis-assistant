<script lang="ts">
  // The microphone step with values a test moves, as the frame passes them
  // from `voice.level`, `listen.woke` and `models.state`.
  import type { Send } from "../../bridge/send";
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import type { WakeSource } from "../../protocol/WakeSource";
  import type { Since } from "../../stores/hud";
  import MicrophoneStep from "../steps/MicrophoneStep.svelte";

  let {
    send,
    level = 0,
    woke = null,
    install = null,
    waitMs,
  }: {
    send: Send;
    level?: number;
    woke?: Since<WakeSource> | null;
    install?: ModelInstall | null;
    waitMs?: number;
  } = $props();
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownLevel = $state(level);
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownWoke = $state(woke);
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownInstall = $state(install);

  /** Moves the microphone level, as `voice.level` would. */
  export function setLevel(next: number): void {
    shownLevel = next;
  }

  /** Sends the next `models.state`. */
  export function setInstall(next: ModelInstall): void {
    shownInstall = next;
  }

  /** Sends the next `listen.woke`. */
  export function wake(next: Since<WakeSource>): void {
    shownWoke = next;
  }
</script>

<MicrophoneStep {send} level={shownLevel} woke={shownWoke} install={shownInstall} {waitMs} />
