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
  import { machineView } from "./machine";

  let { machine }: { machine: MachineState | null } = $props();

  const view = $derived(machineView(machine));
</script>

{#if view === null}
  <p class="reading">{texts.journey.machine.reading}</p>
{:else}
  {#if view.parts.length > 0}
    <ul class="parts">
      {#each view.parts as part (part.key)}
        <li class="part {part.key}">
          <div class="what">
            <span class="label">{part.label}</span>
            {#if part.name !== null}<span class="name">{part.name}</span>{/if}
            {#if part.detail !== null}<span class="detail">{part.detail}</span>{/if}
          </div>
          {#if part.figures.length > 0}
            <p class="figures">
              {#each part.figures as figure (figure.unit)}<span class="figure"><span class="value">{figure.value}</span> <span class="unit">{figure.unit}</span></span>{/each}
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  {#each view.advice as line, index (index)}
    <p class="advice">{line}</p>
  {/each}
{/if}

<style>
  /* The parts read as one list, divided by hairlines; no card, no box. */
  .parts {
    max-width: 560px;
    margin: var(--space-28) 0 0;
    padding: 0;
    list-style: none;
  }

  .part {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-24);
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .part:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .what {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .label {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .name {
    font-size: var(--text-heading);
    font-weight: var(--weight-medium);
    line-height: var(--leading-list);
    color: var(--color-text);
  }

  .detail {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .figures {
    display: flex;
    gap: var(--space-20);
    margin: 0;
    white-space: nowrap;
  }

  .figure {
    display: flex;
    align-items: baseline;
    gap: var(--space-6);
  }

  .value {
    font-size: var(--text-title);
    font-weight: var(--weight-light);
    line-height: 1;
    font-variant-numeric: tabular-nums;
    color: var(--color-accent);
  }

  .unit {
    font-size: var(--text-small);
    color: var(--color-text-muted);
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
