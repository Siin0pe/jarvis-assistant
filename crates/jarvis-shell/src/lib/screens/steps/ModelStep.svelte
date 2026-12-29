<script lang="ts">
  // « Le modèle » (ADR-0072): the card's proposed model first, on its own,
  // with what it brings in one line; the rest of the catalogue folded under
  // « Autres modèles », a model larger than the card shown there with the
  // reason it does not fit, and « Utiliser ton propre modèle » for a GGUF
  // file on the user's disk. The step decides no rule:
  // the core judged what fits and checks the file; the choice is view state
  // until the frame sends `profile.select` when the step is left (ADR-0072 point 3).
  import { send as coreSend, type Send } from "../../bridge/send";
  import type { ModelProfile } from "../../protocol/ModelProfile";
  import type { ModelProfileId } from "../../protocol/ModelProfileId";
  import type { OnboardingState } from "../../protocol/OnboardingState";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import {
    addRefusal,
    customProfiles,
    initialModelChoice,
    modelRows,
    otherRows,
    recommendedRow,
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
  let problem = $state<Sentence | null>(null);
  /** Non-blocking warning about the model just brought (e.g. exceeds card memory). */
  let warning = $state<Sentence | null>(null);

  const rows = $derived(modelRows(journey, listed ?? []));
  const recommended = $derived(recommendedRow(rows));
  const others = $derived(otherRows(rows, recommended));
  // The step shows the frame's selection; until the frame has one, the one
  // ADR-0072 prescribes: the recorded choice, else the card's proposal.
  const selected = $derived(choice ?? initialModelChoice(journey, active));
  /** The fold is open: view state, opened at once when the selection is
   * one of the folded rows, so the choice is never hidden. */
  let othersOpen = $state(false);
  $effect(() => {
    if (recommended !== null && selected !== null && selected !== recommended.profile) {
      othersOpen = true;
    }
  });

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
    warning = null;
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
    warning = null;
    try {
      const path = await pick();
      if (path === null) return;
      const outcome = await send({ type: "profile.add", path });
      if (outcome.status === "profile_added") {
        listed = outcome.profiles;
        active = outcome.active;
        warning = outcome.exceedsCard ? () => texts.journey.modelStep.exceedsCard : null;
        const added = customProfiles(outcome.profiles)[0];
        if (added !== undefined) onchoose(added.name);
      } else if (outcome.status === "rejected") {
        problem = () => addRefusal(outcome.error);
      } else {
        problem = () => texts.journey.modelStep.unreadable;
      }
    } catch {
      problem = () => texts.journey.unreachable;
    } finally {
      busy = false;
    }
  }

  // The profiles are read once, when the step mounts, so a model brought at
  // an earlier launch is shown beside the catalogue.
  void load();
</script>

{#snippet modelRow(row: ModelRow)}
  <label class="row" class:disabled={row.reason !== null}>
    <input
      type="radio"
      name="journey-model"
      value={row.profile}
      checked={selected === row.profile}
      disabled={row.reason !== null}
      aria-disabled={busy || undefined}
      onclick={(event) => {
        if (busy) event.preventDefault();
      }}
      onchange={() => choose(row)}
    />
    <span class="text">
      <span class="name">{row.title}</span>
      {#if row.strength !== null}
        <span class="strength">{row.strength}</span>
      {/if}
      {#if row.download !== null}
        <span class="facts">
          {row.memory !== null
            ? texts.journey.modelStep.detail(row.memory, row.download)
            : texts.journey.modelStep.download(row.download)}
        </span>
      {/if}
      {#if row.reason !== null}
        <span class="reason">{row.reason}</span>
      {/if}
    </span>
  </label>
{/snippet}

{#snippet bringButton()}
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
  <p class="hint" id="journey-model-hint">{texts.journey.modelStep.bringHint}</p>
{/snippet}

<div class="step">
  <fieldset class="list">
    <legend class="visually-hidden">{texts.journey.modelStep.list}</legend>
    {#if recommended !== null}
      <label class="recommended" data-model-recommended="true">
        <input
          type="radio"
          name="journey-model"
          value={recommended.profile}
          checked={selected === recommended.profile}
          aria-disabled={busy || undefined}
          onclick={(event) => {
            if (busy) event.preventDefault();
          }}
          onchange={() => choose(recommended)}
        />
        <span class="text">
          <span class="mark">{texts.journey.modelStep.proposed}</span>
          <span class="title">{recommended.title}</span>
          {#if recommended.strength !== null}
            <span class="gain">{recommended.strength}</span>
          {/if}
          {#if recommended.download !== null}
            <span class="facts">
              {recommended.memory !== null
                ? texts.journey.modelStep.detail(recommended.memory, recommended.download)
                : texts.journey.modelStep.download(recommended.download)}
            </span>
          {/if}
        </span>
      </label>

      <details class="others" bind:open={othersOpen}>
        <summary>{texts.journey.modelStep.others}</summary>
        <div class="rows">
          {#each others as row (row.profile)}
            {@render modelRow(row)}
          {/each}
        </div>
        {@render bringButton()}
      </details>
    {:else}
      <div class="rows">
        {#each rows as row (row.profile)}
          {@render modelRow(row)}
        {/each}
      </div>
      {@render bringButton()}
    {/if}
  </fieldset>

  {#if unreadable}
    <p class="note" role="status">{texts.journey.modelStep.failed}</p>
    <Button size="compact" onclick={() => void load()}>{texts.journey.modelStep.retry}</Button>
  {/if}

  <!-- Mounted before the warning comes: a screen reader misses a live
       region inserted with its text already in it. -->
  <div role="status">
    {#if warning !== null}
      <p class="warning">{warning()}</p>
    {/if}
  </div>

  {#if problem !== null}
    <p class="problem" role="alert">{problem()}</p>
  {/if}
</div>

<style>
  /* The frame's title and lead, then the recommended model on its own: its
     mark, its plain name, what it brings and its download. The other models
     fold below it, as rows on one plane separated by hairlines. */
  .step {
    max-width: 600px;
    margin-top: var(--space-24);
  }

  .list {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .recommended {
    display: flex;
    gap: var(--space-12);
    padding: var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line);
    border-radius: var(--radius);
    cursor: pointer;
  }

  .recommended:has(input:checked) {
    border-color: var(--color-accent);
  }

  .mark {
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .title {
    font-size: var(--text-heading);
    line-height: var(--leading-title);
    color: var(--color-text);
  }

  .gain {
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .others {
    margin-top: var(--space-16);
  }

  summary {
    min-height: var(--target-min);
    display: flex;
    list-style: none;
    align-items: center;
    font-size: var(--text-small);
    color: var(--color-text-soft);
    cursor: pointer;
  }

  summary::-webkit-details-marker {
    display: none;
  }

  summary::before {
    content: "";
    width: 6px;
    height: 6px;
    margin: 0 var(--space-8) 0 2px;
    border-right: var(--stroke-hairline) solid currentcolor;
    border-bottom: var(--stroke-hairline) solid currentcolor;
    transform: rotate(-45deg);
  }

  .others[open] summary::before {
    transform: rotate(45deg);
  }

  summary:hover {
    color: var(--color-text);
  }

  .rows {
    margin-top: var(--space-8);
  }

  .row {
    display: flex;
    gap: var(--space-12);
    padding: var(--space-8) 0;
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

  input[aria-disabled="true"] {
    cursor: not-allowed;
    opacity: var(--opacity-disabled);
  }

  .row:has(input[aria-disabled="true"]),
  .recommended:has(input[aria-disabled="true"]) {
    cursor: not-allowed;
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-width: 0;
  }

  .name {
    font-size: var(--text-body);
    color: var(--color-text);
  }

  /* Every model reads the same, whether it fits or not: its name, then what
     it brings and its download in one colour. A model the card cannot hold
     adds its reason, in the warning colour; its radio is what is off. */
  .facts,
  .strength {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-soft);
  }

  .reason {
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-warning);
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
    color: var(--color-text-soft);
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .warning {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-warning);
  }

  .problem {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
