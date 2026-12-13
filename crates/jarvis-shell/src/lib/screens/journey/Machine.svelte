<script lang="ts">
  // The machine step (ADR-0072): the card, its video memory and the driver,
  // read from `OnboardingState.machine` and never guessed. A missing card, a
  // memory it could not read, a memory below the smallest model and an old
  // driver each get a sentence saying what follows or what the user can do.
  // None blocks the journey, which the core alone decides.
  import type { MachineState } from "../../protocol/MachineState";
  import { texts } from "../../texts";
  import { machineView } from "./machine";

  let { machine }: { machine: MachineState | null } = $props();

  const view = $derived(machineView(machine));
</script>

{#if view === null}
  <p class="reading">{texts.journey.machine.reading}</p>
{:else}
  {#if view.facts.length > 0}
    <dl class="facts">
      {#each view.facts as fact (fact.key)}
        <div class="fact">
          <dt>{fact.label}</dt>
          <dd>{fact.value}</dd>
        </div>
      {/each}
    </dl>
  {/if}
  {#each view.advice as line, index (index)}
    <p class="advice">{line}</p>
  {/each}
{/if}

<style>
  /* The facts read as one list, divided by hairlines; no card, no box. */
  .facts {
    max-width: 560px;
    margin: var(--space-28) 0 0;
    padding: 0;
  }

  .fact {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-24);
    padding: var(--space-10) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
    line-height: var(--leading-list);
  }

  .fact:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  dt {
    color: var(--color-text-muted);
  }

  dd {
    margin: 0;
    color: var(--color-text);
    text-align: right;
  }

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
