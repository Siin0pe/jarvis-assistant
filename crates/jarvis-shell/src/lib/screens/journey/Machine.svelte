<script lang="ts">
  // The machine step (ADR-0072): read from `OnboardingState.machine` and
  // never guessed. A missing card, a memory below the smallest model and an
  // old driver each get a sentence saying what follows or what the user can
  // do; a machine that is enough shows nothing. None blocks the journey,
  // which the core alone decides.
  import type { MachineState } from "../../protocol/MachineState";
  import { texts } from "../../texts";
  import { machineAdvice } from "./machine";

  let { machine }: { machine: MachineState | null } = $props();

  const advice = $derived(machineAdvice(machine));
</script>

{#if advice === null}
  <p class="reading">{texts.journey.machine.reading}</p>
{:else}
  {#each advice as line, index (index)}
    <p class="advice">{line}</p>
  {/each}
{/if}

<style>
  .advice {
    max-width: 560px;
    margin: var(--space-20) 0 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-warning);
  }

  .reading {
    max-width: 560px;
    margin: var(--space-28) 0 0;
    font-size: var(--text-body);
    color: var(--color-text-muted);
  }
</style>
