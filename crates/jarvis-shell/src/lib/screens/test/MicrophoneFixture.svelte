<script lang="ts">
  // The microphone step with values a test moves, as the frame passes them
  // from `voice.level` and `listen.woke` (JAR-267).
  import type { Send } from "../../bridge/send";
  import type { WakeSource } from "../../protocol/WakeSource";
  import type { Since } from "../../stores/hud";
  import MicrophoneStep from "../steps/MicrophoneStep.svelte";

  let {
    send,
    level = 0,
    woke = null,
    waitMs,
  }: { send: Send; level?: number; woke?: Since<WakeSource> | null; waitMs?: number } = $props();
  // svelte-ignore state_referenced_locally
  let shownLevel = $state(level);
  // svelte-ignore state_referenced_locally
  let shownWoke = $state(woke);

  /** Moves the microphone level, as `voice.level` would. */
  export function setLevel(next: number): void {
    shownLevel = next;
  }

  /** Sends the next `listen.woke`. */
  export function wake(next: Since<WakeSource>): void {
    shownWoke = next;
  }
</script>

<MicrophoneStep {send} level={shownLevel} woke={shownWoke} {waitMs} />
