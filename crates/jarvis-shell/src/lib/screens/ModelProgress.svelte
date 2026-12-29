<script lang="ts">
  // The models' progress, shared by « Réglages, Modèle » and the
  // journey's « Le téléchargement » step: the whole's bytes and the
  // core's time left, one row per part with its own bytes and state, a pause,
  // a resume, and « Réessayer » under the row that failed. It shows what
  // `models.state` carries and sends `models.pause` / `models.download`; it
  // decides nothing (ADR-0005).
  import type { Send } from "../bridge/send";
  import type { Command } from "../protocol/Command";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import { stillMotion } from "../still";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import { installRows, progressText, progressValue, remainingText, rowSize } from "./onboarding";

  let {
    install = null,
    send,
    reducedMotion = false,
    compact = false,
  }: {
    /** The installation last published (`models.state`), `null` before the core reports. */
    install?: ModelInstall | null;
    /** Sends `models.pause` and `models.download`. */
    send: Send;
    /** The core's `reducedMotion` setting; the system's is read too. */
    reducedMotion?: boolean;
    /** Under a settings card: tighter spacing, and the share done beside the bytes. */
    compact?: boolean;
  } = $props();

  const rows = $derived(installRows(install));
  const share = $derived(progressValue(install));
  const size = $derived(progressText(install));
  const percent = $derived(
    compact && share !== undefined
      ? texts.journey.download.percent(Math.floor(Math.min(1, Math.max(0, share)) * 100))
      : null,
  );
  const left = $derived(remainingText(install));
  /**
   * The bar sweeps only while one of the models shown downloads (no glow on a
   * paused, failed or queued one); the core's `reducedMotion` and the system's
   * stop it altogether.
   */
  const still = $derived(
    stillMotion(reducedMotion) ||
      install?.phase !== "running" ||
      !install.items.some((item) => item.status.state === "downloading"),
  );
  /** The models could not be listed: nothing is being read any more. */
  const unread = $derived(install?.phase === "failed" && size === null);
  const running = $derived(install?.phase === "running");
  const paused = $derived(install?.phase === "paused");
  /** A failed row gets the block's retry below the list; a run that died without one gets the line's. */
  const failedRows = $derived(rows.some((row) => row.state === "error"));

  /** What the block is asking the core; one command at a time. */
  let pending = $state(false);
  /** Why the last command did not work, for the user. */
  let problem = $state<Sentence | null>(null);
  /** The block: the button pressed goes away, so the focus comes here. */
  let block = $state<HTMLDivElement | null>(null);

  async function ask(command: Command): Promise<void> {
    if (pending) return;
    pending = true;
    problem = null;
    try {
      const outcome = await send(command);
      if (outcome.status === "rejected") {
        problem = () => texts.onboarding.commandRefused;
      } else {
        block?.focus();
      }
    } catch {
      problem = () => texts.onboarding.unreachable;
    } finally {
      pending = false;
    }
  }

  function pause(): void {
    void ask({ type: "models.pause" });
  }

  function download(): void {
    void ask({ type: "models.download" });
  }
</script>

<div class="progress" class:compact bind:this={block} tabindex="-1">
  {#if !unread}
    <div class="figures">
      <span class="summary">
        <span class="num">{size ?? texts.onboarding.checking}</span>
        {#if percent !== null}<span class="percent num">{percent}</span>{/if}
      </span>
      {#if left !== null}<span class="left num">{left}</span>{/if}
    </div>
    <div class="bar">
      <ProgressBar
        label={texts.onboarding.download}
        value={share}
        valueText={size ?? undefined}
        {still}
      />
    </div>
  {/if}

  {#if install?.error != null}
    <p class="problem" role="alert">{texts.onboarding.failures[install.error]}</p>
  {/if}

  <ul class="items">
    {#each rows as row (row.key)}
      <li>
        <div class="row">
          <span class="name">{row.label}</span>
          <span class="bytes num">{rowSize(row)}</span>
          <StatusBadge badge={row.state} still={true} />
        </div>
        {#if row.reason !== null}
          <p class="reason" role="alert">{row.reason}</p>
        {/if}
      </li>
    {/each}
  </ul>

  <!-- One retry for the block: `models.download` resumes every model not
       installed, so a button under one row would promise less than it does.
       None while a run goes on: the core ignores the command until it ends. -->
  {#if failedRows && !running}
    <div class="retry">
      <Button
        size="compact"
        aria-disabled={pending}
        aria-label={texts.onboarding.retryAll}
        onclick={download}
      >
        {texts.onboarding.retry}
      </Button>
    </div>
  {/if}

  {#if running}
    <div class="state-line">
      <Button size="compact" aria-disabled={pending} onclick={pause}>{texts.onboarding.pause}</Button>
    </div>
  {:else if paused}
    <p class="state-line">
      {texts.onboarding.paused}
      <Button size="compact" aria-disabled={pending} onclick={download}>{texts.onboarding.resume}</Button>
    </p>
  {:else if install?.phase === "failed" && !failedRows}
    <p class="state-line">
      {texts.onboarding.stopped}
      <Button size="compact" aria-disabled={pending} onclick={download}>{texts.onboarding.retry}</Button>
    </p>
  {/if}

  {#if problem !== null}
    <p class="problem" role="alert">{problem()}</p>
  {/if}
</div>

<style>
  /* One block inside the screen's plane: the whole's figures and bar, the
     rows of each part, then the download's action. No card of its own. */
  .progress {
    margin-top: var(--space-32);
  }

  /* Focused by the code only, when the button pressed went away. */
  .progress:focus {
    outline: none;
  }

  .figures {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-16);
    margin: 0;
    font-size: var(--text-body);
  }

  .summary {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-8);
  }

  .percent {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .compact {
    margin-top: 0;
  }

  .compact .figures {
    font-size: var(--text-small);
  }

  .compact .items {
    margin-top: var(--space-12);
  }

  .compact .items li {
    padding: var(--space-8) 0;
  }

  .compact .state-line,
  .compact .problem {
    margin-top: var(--space-12);
    font-size: var(--text-small);
  }

  .left {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .bar {
    margin-top: var(--space-8);
  }

  .items {
    margin: var(--space-32) 0 0;
    padding: 0;
    list-style: none;
  }

  .items li {
    padding: var(--space-16) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .items li:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: baseline;
    gap: var(--space-16);
    line-height: 22px;
  }

  .bytes {
    font-size: var(--text-small);
    color: var(--color-text-muted);
    white-space: nowrap;
  }

  .reason {
    margin: var(--space-4) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .retry {
    margin-top: var(--space-12);
  }

  .problem {
    margin: var(--space-16) 0 0;
    font-size: var(--text-body);
    color: var(--color-danger);
  }

  .state-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-12);
    margin: var(--space-16) 0 0;
    font-size: var(--text-body);
    color: var(--color-text-muted);
  }
</style>
