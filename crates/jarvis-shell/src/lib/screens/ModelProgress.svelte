<script lang="ts">
  // The models' progress, shared by « Réglages, Modèle » and the
  // journey's « Le téléchargement » step: the whole's bytes and the
  // core's time left, one row per part with its own bytes and state, a pause,
  // a resume, and « Réessayer » under the row that failed. It shows what
  // `models.state` carries and sends `models.pause` / `models.download`; it
  // decides nothing (ADR-0247).
  import type { Send } from "../bridge/send";
  import type { Command } from "../protocol/Command";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import { stillMotion } from "../still";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import Row from "../ui/Row.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import Message from "../ui/Message.svelte";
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
    <div class={["figures", compact ? "text-caption" : "text-body"]}>
      <span class="summary">
        <span class="num">{size ?? texts.onboarding.checking}</span>
        {#if percent !== null}<span class="percent num text-caption">{percent}</span>{/if}
      </span>
      {#if left !== null}<span class="left num text-caption">{left}</span>{/if}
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
    <Message tone="error" class="download-problem {compact ? 'text-caption' : ''}" role="alert">{texts.onboarding.failures[install.error]}</Message>
  {/if}

  <ul class="items">
    {#each rows as row (row.key)}
      <Row as="li" title={row.label}>
        {#if row.reason !== null}
          <Message tone="error" class="row-problem" role="alert">{row.reason}</Message>
        {/if}
        {#snippet actions()}
          <span class="bytes num text-caption">{rowSize(row)}</span>
          <StatusBadge badge={row.state} still={true} />
        {/snippet}
      </Row>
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
    <p class={["state-line", compact ? "text-caption" : "text-body"]}>
      {texts.onboarding.paused}
      <Button size="compact" aria-disabled={pending} onclick={download}>{texts.onboarding.resume}</Button>
    </p>
  {:else if install?.phase === "failed" && !failedRows}
    <p class={["state-line", compact ? "text-caption" : "text-body"]}>
      {texts.onboarding.stopped}
      <Button size="compact" aria-disabled={pending} onclick={download}>{texts.onboarding.retry}</Button>
    </p>
  {/if}

  {#if problem !== null}
    <Message tone="error" class="download-problem {compact ? 'text-caption' : ''}" role="alert">{problem()}</Message>
  {/if}
</div>

<style>
  /* One block inside the screen's plane: the whole's figures and bar, the
     rows of each part, then the download's action. No card of its own. In
     the journey its parts are spaced as the step's other lines are. */
  .progress:not(.compact),
  .progress:not(.compact) .items {
    display: grid;
    gap: var(--space-12);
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
  }

  .summary {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-8);
  }

  .percent {
    color: var(--color-text-muted);
  }

  .compact .bar {
    margin-top: var(--space-8);
  }

  .compact .items {
    margin-top: var(--space-12);
  }

  .compact .state-line,
  .compact :global(.download-problem) {
    margin-top: var(--space-12);
  }

  .left {
    color: var(--color-text-muted);
  }

  .items {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .bytes {
    color: var(--color-text-muted);
    white-space: nowrap;
  }

  :global(.row-problem) {
    margin: var(--space-4) 0 0;
  }

  .compact .retry {
    margin-top: var(--space-12);
  }

  :global(.download-problem) {
    margin: 0;
  }

  .state-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-12);
    margin: 0;
    color: var(--color-text-muted);
  }
</style>
