<script lang="ts">
  // The journey with a state the test moves, as the core's `onboarding.state`
  // would: `show` gives the next state, and the frame follows it.
  import type { Send } from "../../bridge/send";
  import type { OnboardingState } from "../../protocol/OnboardingState";
  import Journey from "../Journey.svelte";

  let { journey, send }: { journey: OnboardingState; send?: Send } = $props();
  // The prop is the state to start from; `show` moves it, as the core would.
  // svelte-ignore state_referenced_locally
  let shown = $state(journey);

  /** Shows the next state the core published. */
  export function show(next: OnboardingState): void {
    shown = next;
  }
</script>

<Journey journey={shown} {send} />
