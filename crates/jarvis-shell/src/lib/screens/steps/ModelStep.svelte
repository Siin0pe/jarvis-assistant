<script lang="ts">
  // « Le modèle » (ADR-0072): the catalogue as one clear list, the
  // card's proposed model preselected and marked, a model larger than the
  // card shown with the reason it does not fit, and « Utiliser ton propre
  // modèle » for a GGUF file on the user's disk. The step decides no rule:
  // the core judged what fits and checks the file; the choice is view state
  // until the frame sends `profile.select` when the step is left (ADR-0072 point 3).
  import { send as coreSend, type Send } from "../../bridge/send";
  import type { ModelProfile } from "../../protocol/ModelProfile";
  import type { ModelProfileId } from "../../protocol/ModelProfileId";
  import type { OnboardingState } from "../../protocol/OnboardingState";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import {
    addRefusal,
    bringHint,
    customProfiles,
    initialModelChoice,
    modelRows,
    type ModelRow,
  } from "../model-step";
  import { pickGguf, type PickFile } from "../pick";

  let {
    journey,
    choice,
    onchoose,
    send = coreSend,
    pick = pickGguf,
  }: {
    /** Where the journey stands: the catalogue and the card, from the core. */
    journey: OnboardingState;
    /** The profile selected in this step, before it is sent. */
    choice: ModelProfileId | null;
    /** Reports the selection to the frame, which sends it when leaving. */
    onchoose: (profile: ModelProfileId) => void;
    /** Sends the step's commands. */
    send?: Send;
    /** The system's file picker; a test or the demo gives a fake. */
    pick?: PickFile;
  } = $props();

  /** `profile.list`'s answer: the brought models and the active one. */
  let listed = $state<ModelProfile[] | null>(null);
  /** The profile the core reports as active, `null` while it is unread. */
  let active = $state<ModelProfileId | null>(null);
  /** `profile.list` could not be read. */
  let unreadable = $state(false);
  /** A command of the step is in flight: one at a time. */
  let busy = $state(false);
  /** Why the last command did not work, for the user. */
  let problem = $state<string | null>(null);

  const rows = $derived(modelRows(journey, listed ?? []));
  const hint = $derived(bringHint(journey));
  // The step shows the frame's selection; until the frame has one, the one
  // ADR-0072 prescribes: the recorded choice, else the card's proposal.
  const selected = $derived(choice ?? initialModelChoice(journey, active));

  /** Reads the profiles once, so a model brought at an earlier launch is
   * shown beside the catalogue. */
  async function load(): Promise<void> {
    unreadable = false;
    try {
      const outcome = await send({ type: "profile.list" });
      if (outcome.status === "profiles") {
        listed = outcome.profiles;
        active = outcome.active;
      } else {
        unreadable = true;
      }
    } catch {
      unreadable = true;
    }
  }

  /** Chooses a row: view state only, sent by the frame on « Suivant ». */
  function choose(row: ModelRow): void {
    if (row.reason !== null || busy) return;
    onchoose(row.profile);
  }

  /**
   * Asks the system for one GGUF file, then the core to check it and record
   * the profile. The file is never read by the page: a path is all that
   * leaves. The brought model is selected, and sent with the others when the
   * step is left.
   */
  async function bring(): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    try {
      const path = await pick();
      if (path === null) return;
      const outcome = await send({ type: "profile.add", path });
      if (outcome.status === "profiles") {
        listed = outcome.profiles;
        active = outcome.active;
        const added = customProfiles(outcome.profiles)[0];
        if (added !== undefined) onchoose(added.name);
      } else if (outcome.status === "rejected") {
        problem = addRefusal(outcome.error);
      } else {
        problem = texts.journey.modelStep.unreadable;
      }
    } catch {
      problem = texts.journey.unreachable;
    } finally {
      busy = false;
    }
  }

  // The profiles are read once, when the step mounts, so a model brought at
  // an earlier launch is shown beside the catalogue.
  void load();
</script>

<div class="step">
  <fieldset class="list">
    <legend class="visually-hidden">{texts.journey.modelStep.list}</legend>
    {#each rows as row (row.profile)}
      <label class="row" class:disabled={row.reason !== null}>
        <input
          type="radio"
          name="journey-model"
          value={row.profile}
          checked={selected === row.profile}
          disabled={busy || row.reason !== null}
          onchange={() => choose(row)}
        />
        <span class="text">
          <span class="head">
            <span class="name">{row.name}</span>
            {#if row.proposed}
              <span class="proposed">{texts.journey.modelStep.proposed}</span>
            {/if}
          </span>
          {#if row.download !== null}
            <span class="facts">{texts.journey.modelStep.download(row.download)}</span>
          {/if}
          {#if row.strength !== null}
            <span class="strength">{row.strength}</span>
          {/if}
          {#if row.reason !== null}
            <span class="reason">{row.reason}</span>
          {/if}
        </span>
      </label>
    {/each}
  </fieldset>

  {#if unreadable}
    <p class="note" role="status">{texts.journey.modelStep.failed}</p>
    <Button size="compact" onclick={() => void load()}>{texts.journey.modelStep.retry}</Button>
  {/if}

  <div class="bring">
    <Button
      aria-disabled={busy}
      aria-describedby="journey-model-hint"
      onclick={() => void bring()}
      data-model-bring="true"
    >
      {texts.journey.modelStep.bring}
    </Button>
    <div class="live" role="status">
      {#if busy}<p class="note">{texts.journey.modelStep.checking}</p>{/if}
    </div>
  </div>
  <p class="hint" id="journey-model-hint">{hint}</p>

  {#if problem !== null}
    <p class="problem" role="alert">{problem}</p>
  {/if}
</div>

<style>
  /* The frame's title and lead, then two sizes: the model's name and the
     facts below it. Rows on one plane, separated by hairlines, no cards. */
  .step {
    max-width: 600px;
    margin-top: var(--space-24);
  }

  .list {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .row {
    display: flex;
    gap: var(--space-14);
    padding: var(--space-10) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    cursor: pointer;
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row.disabled {
    cursor: not-allowed;
  }

  input {
    flex: none;
    width: 18px;
    height: 18px;
    margin: 2px 0 0;
    accent-color: var(--color-accent);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-12);
  }

  .name {
    font-size: var(--text-body);
    color: var(--color-text);
  }

  .proposed {
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .facts,
  .strength {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-soft);
  }

  .strength {
    color: var(--color-text-muted);
  }

  .row.disabled .name,
  .row.disabled .facts,
  .row.disabled .strength {
    color: var(--color-text-muted);
  }

  .reason {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .bring {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-16);
    margin-top: var(--space-16);
  }

  .live {
    min-height: var(--target-min);
  }

  .hint {
    margin: var(--space-4) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .problem {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
