<script lang="ts">
  // The first step of the journey (ADR-0129): where the heavy models go,
  // before any download. It shows the folder in use, its disk, the free space
  // of that disk and the space the proposed model needs; « Changer de dossier »
  // asks the system for another folder and sends it to the core, which checks
  // it and records it before restarting Jarvis. The step decides no rule.
  import { send as coreSend, type Send } from "../../bridge/send";
  import type { ModelsFolderProblem } from "../../protocol/ModelsFolderProblem";
  import type { OnboardingState } from "../../protocol/OnboardingState";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import { pickFolder, type PickFolder } from "../pick";
  import { volumeText } from "../volume";

  let {
    journey,
    send = coreSend,
    pick = pickFolder,
  }: {
    /** Where the journey stands, with the models folder the core read. */
    journey: OnboardingState;
    /** Sends the step's commands. */
    send?: Send;
    /** The system's folder picker; the demo and the tests give a fake. */
    pick?: PickFolder;
  } = $props();

  const report = $derived(journey.modelsFolder);
  /** A folder choice is on its way; one at a time. */
  let busy = $state(false);
  /** Why the last choice did not work, for the user. */
  let problem = $state<Sentence | null>(null);

  function refusalText(problem: ModelsFolderProblem): Sentence {
    return () => texts.journey.folderStep.refused[problem];
  }

  async function change(): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    try {
      const folder = await pick();
      if (folder === null) return;
      const outcome = await send({ type: "onboarding.models_folder", folder });
      if (outcome.status === "rejected") {
        if (outcome.error.code === "models_folder_refused") {
          problem = refusalText(outcome.error.reason);
        } else if (outcome.error.code === "onboarding_refused") {
          problem = () => texts.journey.folderStep.locked;
        } else {
          problem = () => texts.journey.folderStep.refused.unavailable;
        }
      }
    } catch {
      problem = () => texts.journey.unreachable;
    } finally {
      busy = false;
    }
  }
</script>

{#if report === null}
  <p class="reading">{texts.journey.folderStep.reading}</p>
{:else}
  <dl class="parts">
    <div class="part">
      <dt class="label">{texts.journey.folderStep.disk}</dt>
      <dd class="value">{report.disk}</dd>
    </div>
    <div class="part">
      <dt class="label">{texts.journey.folderStep.folder}</dt>
      <dd class="value path">{report.folder}</dd>
    </div>
    <div class="part">
      <dt class="label">{texts.journey.folderStep.free}</dt>
      <dd class="value">
        {report.freeBytes === null ? texts.journey.folderStep.unknown : volumeText(report.freeBytes)}
      </dd>
    </div>
    {#if report.neededBytes !== null}
      <div class="part">
        <dt class="label">{texts.journey.folderStep.needed}</dt>
        <dd class="value">
          {report.neededBytes === 0 ? texts.journey.folderStep.nothing : volumeText(report.neededBytes)}
        </dd>
      </div>
    {/if}
  </dl>

  {#if report.lighterModel}
    <p class="lighter" role="status">{texts.journey.folderStep.lighter}</p>
  {/if}

  {#if report.changeable}
    <div class="actions">
      <Button onclick={() => void change()} aria-disabled={busy}>{texts.journey.folderStep.change}</Button>
      <p class="note">{texts.journey.folderStep.note}</p>
    </div>
  {/if}
{/if}

{#if problem !== null}
  <p class="problem" role="alert">{problem()}</p>
{/if}

<style>
  .parts {
    max-width: 560px;
    margin: var(--space-24) 0 0;
  }

  .part {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: var(--space-24);
    align-items: baseline;
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .part:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .label {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .value {
    margin: 0;
    font-size: var(--text-heading);
    font-weight: var(--weight-medium);
    line-height: var(--leading-list);
    color: var(--color-text);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .path {
    font-size: var(--text-body);
    font-weight: var(--weight-regular);
    color: var(--color-text-soft);
  }

  .actions {
    max-width: 560px;
    margin-top: var(--space-24);
  }

  .note {
    margin: var(--space-8) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .lighter {
    max-width: 560px;
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-warning);
  }

  .reading {
    max-width: 560px;
    margin: var(--space-24) 0 0;
    font-size: var(--text-body);
    color: var(--color-text-muted);
  }

  .problem {
    max-width: 560px;
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
