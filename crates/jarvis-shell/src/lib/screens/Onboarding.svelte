<script lang="ts">
  // The first launch (JAR-158): « Jarvis s'installe », the core's models
  // downloading one part at a time, the time the core estimates, and
  // « Continuer » once every model is ready. It shows what `models.state`
  // carries and moves nothing: the rows and the words are `./onboarding.ts`,
  // the two commands it sends are `profile.select` (the light profile) and
  // `models.download` (resume or retry).
  import { send as coreSend, type Send } from "../bridge/send";
  import { focusOnMount } from "../nav/focus";
  import MiniCore from "../popups/MiniCore.svelte";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import { refusalText } from "../settings/model";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import { canContinue, installRows, progressText, progressValue, remainingText } from "./onboarding";

  let {
    install = null,
    send = coreSend,
    oncontinue = () => {},
  }: {
    /** The installation last published (`models.state`), `null` before the core reports. */
    install?: ModelInstall | null;
    /** Sends the screen's two commands. */
    send?: Send;
    /** Leaves the first launch for the full screen. */
    oncontinue?: () => void;
  } = $props();

  const rows = $derived(installRows(install));
  const share = $derived(progressValue(install));
  const size = $derived(progressText(install));
  const left = $derived(remainingText(install));
  const ready = $derived(canContinue(install));
  /** The models could not be listed: nothing is being read any more. */
  const unread = $derived(install?.phase === "failed" && size === null);

  /** What the screen is asking the core; one command at a time. */
  let pending = $state<"light" | "models" | null>(null);
  /** Why the last command did not work, for the user. */
  let problem = $state<string | null>(null);

  async function chooseLight(): Promise<void> {
    if (pending !== null) return;
    pending = "light";
    problem = null;
    try {
      const outcome = await send({ type: "profile.select", profile: "light" });
      if (outcome.status === "rejected") problem = refusalText(outcome.error);
    } catch {
      problem = texts.onboarding.unreachable;
    } finally {
      pending = null;
    }
  }

  async function retry(): Promise<void> {
    if (pending !== null) return;
    pending = "models";
    problem = null;
    try {
      const outcome = await send({ type: "models.download" });
      if (outcome.status === "rejected") problem = texts.onboarding.retryRefused(outcome.error.code);
    } catch {
      problem = texts.onboarding.unreachable;
    } finally {
      pending = null;
    }
  }
</script>

<main class="onboarding">
  <section class="card" aria-labelledby="onboarding-title">
    <MiniCore size={48} />
    <h1 id="onboarding-title" class="text-display" tabindex="-1" use:focusOnMount>{texts.onboarding.title}</h1>
    <p class="lead">{texts.onboarding.lead}</p>

    {#if !unread}
      <div class="progress">
        <p class="figures">
          <span class="num">{size ?? texts.onboarding.checking}</span>
          {#if left !== null}<span class="left num">{left}</span>{/if}
        </p>
        <div class="bar">
          <ProgressBar label={texts.onboarding.download} value={share} valueText={size ?? undefined} />
        </div>
      </div>
    {/if}

    {#if install?.error != null}
      <p class="problem" role="alert">{texts.onboarding.installFailed(install.error)}</p>
    {/if}

    <ul class="items">
      {#each rows as row (row.key)}
        <li>
          <div class="row">
            <span>{row.label}</span>
            <StatusBadge state={row.state} />
          </div>
          {#if row.reason !== null}
            <p class="reason" role="alert">{texts.onboarding.itemFailed(row.reason)}</p>
          {/if}
        </li>
      {/each}
    </ul>

    {#if install?.phase === "paused"}
      <p class="state-line">
        {texts.onboarding.paused}
        <Button size="compact" disabled={pending !== null} onclick={retry}>{texts.onboarding.resume}</Button>
      </p>
    {:else if install?.phase === "failed"}
      <p class="state-line">
        {texts.onboarding.stopped}
        <Button size="compact" disabled={pending !== null} onclick={retry}>{texts.onboarding.retry}</Button>
      </p>
    {/if}

    {#if problem !== null}
      <p class="problem" role="alert">{problem}</p>
    {/if}

    <footer>
      <button type="button" class="light" onclick={chooseLight}>{texts.onboarding.light}</button>
      <Button variant="primary" disabled={!ready} onclick={oncontinue}>{texts.onboarding.continue}</Button>
    </footer>
  </section>
</main>

<style>
  .onboarding {
    min-height: 100%;
    display: grid;
    place-items: center;
    padding: var(--space-40);
    box-sizing: border-box;
    background: var(--color-bg);
  }

  /* The mockup's card: 840 px wide, 64 px of padding, its height from its rows. */
  .card {
    width: min(840px, 100%);
    padding: var(--space-64) var(--space-72);
    box-sizing: border-box;
    background: var(--color-surface);
    border-radius: var(--radius);
  }

  h1 {
    margin: var(--space-40) 0 0;
  }

  .lead {
    max-width: 600px;
    margin: var(--space-12) 0 0;
    font-size: var(--text-lead);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .progress {
    margin-top: var(--space-44);
  }

  .figures {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-16);
    margin: 0;
    font-size: var(--text-body);
  }

  .left {
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .bar {
    margin-top: var(--space-10);
  }

  .items {
    margin: var(--space-40) 0 0;
    padding: 0;
    list-style: none;
  }

  .items li {
    padding: 15px 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .items li:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .row {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: var(--space-16);
    line-height: 22px;
  }

  .reason {
    margin: var(--space-6) 0 0;
    font-size: var(--text-caption);
    color: var(--color-danger);
  }

  .problem {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .state-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-12);
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-16);
    margin-top: var(--space-24);
  }

  /* « Installer plutôt le modèle léger », the mockup's underlined link. */
  .light {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: var(--text-body);
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .light:hover {
    color: var(--color-text);
  }
</style>
