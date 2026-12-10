<script lang="ts">
  // The first launch (JAR-158): « Jarvis s'installe », the core's models
  // downloading one part at a time, the time the core estimates, and
  // « Continuer » once every model is ready. The progress itself is the
  // shared `ModelProgress` block, which the journey's « Le téléchargement »
  // step also draws (JAR-268). The two commands this screen adds are
  // `profile.select` (the light profile) and « Continuer ».
  import { send as coreSend, type Send } from "../bridge/send";
  import { focusOnMount } from "../nav/focus";
  import MiniCore from "../popups/MiniCore.svelte";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import { refusalText } from "../settings/model";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ModelProgress from "./ModelProgress.svelte";
  import { canContinue } from "./onboarding";

  let {
    install = null,
    send = coreSend,
    oncontinue = () => {},
  }: {
    /** The installation last published (`models.state`), `null` before the core reports. */
    install?: ModelInstall | null;
    /** Sends the screen's commands. */
    send?: Send;
    /** Leaves the first launch for the full screen. */
    oncontinue?: () => void;
  } = $props();

  const ready = $derived(canContinue(install));
  /** What the screen is asking the core; one command at a time. */
  let pending = $state<"light" | null>(null);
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
</script>

<main class="onboarding">
  <section class="card" aria-labelledby="onboarding-title">
    <MiniCore size={48} />
    <h1 id="onboarding-title" class="text-display" tabindex="-1" use:focusOnMount>{texts.onboarding.title}</h1>
    <p class="lead">{texts.onboarding.lead}</p>

    <ModelProgress {install} {send} />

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

  .problem {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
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
