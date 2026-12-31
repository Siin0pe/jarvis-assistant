<script lang="ts">
  // The machine step (ADR-0072): the graphics card, the processor and the
  // memory, read from `OnboardingState.machine` and never guessed. Each part
  // shows its name and its figures large; a value the system did not give is
  // not drawn. A missing card, a video memory it could not read, a memory
  // below the smallest model and an old driver each get a sentence saying
  // what follows or what the user can do. None blocks the journey, which the
  // core alone decides.
  import type { MachineState } from "../../protocol/MachineState";
  import { texts } from "../../texts";
  import Row from "../../ui/Row.svelte";
  import { machineView } from "./machine";

  let { machine }: { machine: MachineState | null } = $props();

  const view = $derived(machineView(machine));
</script>

{#if view === null}
  <p class="reading text-body">{texts.journey.machine.reading}</p>
{:else}
  {#if view.parts.length > 0}
    <ul class="parts">
      {#each view.parts as part (part.key)}
        <Row as="li" class="part {part.key}" title={part.label} help={part.name}>
          {#if part.detail !== null}<span class="detail text-caption">{part.detail}</span>{/if}
          {#snippet actions()}
            {#if part.figures.length > 0}
              <p class="figures">
                {#each part.figures as figure (figure.unit)}<span class="figure"><span class="value text-figure">{figure.value}</span> <span class="unit text-caption">{figure.unit}</span></span>{/each}
              </p>
            {/if}
          {/snippet}
        </Row>
      {/each}
    </ul>
  {/if}
  {#each view.advice as line, index (index)}
    <p class="advice text-body">{line}</p>
  {/each}
{/if}

<style>
  /* The parts read as one list, divided by hairlines; no card, no box. */
  .parts {
    max-width: var(--width-prose);
    margin: var(--space-24) 0 0;
    padding: 0;
    list-style: none;
  }

  .detail {
    display: block;
    color: var(--color-text-muted);
  }

  .figures {
    display: flex;
    gap: var(--space-16);
    margin: 0;
    white-space: nowrap;
  }

  .figure {
    display: flex;
    align-items: baseline;
    gap: var(--space-4);
  }

  .value {
    font-variant-numeric: tabular-nums;
    color: var(--color-accent);
  }

  .unit {
    color: var(--color-text-muted);
  }

  .advice {
    max-width: var(--width-prose);
    margin: var(--space-16) 0 0;
    color: var(--color-warning);
  }

  .reading {
    max-width: var(--width-prose);
    margin: var(--space-24) 0 0;
    color: var(--color-text-muted);
  }
</style>
