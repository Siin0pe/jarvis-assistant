<script lang="ts">
  // The journey with a state the test moves, as the core's `onboarding.state`
  // and `voice.level` / `listen.woke` would: `show`, `level`, `wake` give the
  // next value, and the frame follows it.
  import type { Send } from "../../bridge/send";
  import type { OnboardingState } from "../../protocol/OnboardingState";
  import type { ShortcutStatus } from "../../protocol/ShortcutStatus";
  import type { WakeSource } from "../../protocol/WakeSource";
  import type { Since } from "../../stores/hud";
  import Journey from "../Journey.svelte";

  let {
    journey,
    send,
    level = 0,
    woke = null,
    shortcuts = null,
  }: {
    journey: OnboardingState;
    send?: Send;
    level?: number;
    woke?: Since<WakeSource> | null;
    shortcuts?: ShortcutStatus[] | null;
  } = $props();
  // The prop is the state to start from; `show` moves it, as the core would.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shown = $state(journey);
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownLevel = $state(level);
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  let shownWoke = $state(woke);

  /** Shows the next state the core published. */
  export function show(next: OnboardingState): void {
    shown = next;
  }

  /** Moves the microphone level, as `voice.level` would. */
  export function setLevel(next: number): void {
    shownLevel = next;
  }

  /** Sends the next `listen.woke`. */
  export function wake(next: Since<WakeSource>): void {
    shownWoke = next;
  }
</script>

<Journey journey={shown} send={send} level={shownLevel} woke={shownWoke} {shortcuts} />
