<script lang="ts">
  // The card every onboarding mockup shares (JAR-255): the brand and the
  // mockup tag, the rail of the seven steps, the step's heading and lead,
  // its content, and the two ways out. The error cases are listed under the
  // card so a reviewer opens each one without an address. Dev only: a page
  // of `?demo=onboarding_mockup`, never part of the application.
  import type { Snippet } from "svelte";
  import Button from "../../ui/Button.svelte";
  import Corners from "../../ui/Corners.svelte";
  import {
    ERRORS,
    STEPS,
    isError,
    nextLabel,
    previousLabel,
    stepNumber,
    stepOf,
    type StepKey,
    type ThemeName,
  } from "./data";

  let {
    step,
    theme,
    children,
    onstep,
    onnext,
    onprevious,
    ontheme,
  }: {
    step: StepKey;
    theme: ThemeName;
    children: Snippet;
    onstep: (step: StepKey) => void;
    onnext: () => void;
    onprevious: () => void;
    ontheme: () => void;
  } = $props();

  const page = $derived(stepOf(step));
  /** The heading takes the focus when the step changes, so the keyboard follows. */
  let heading: HTMLElement | undefined = $state();

  $effect(() => {
    void step;
    heading?.focus();
  });
</script>

<div class="page" data-theme={theme}>
  <div class="frame">
    <header class="top">
      <p class="text-brand">JARVIS</p>
      <p class="tag">Maquette · données d'exemple, aucun réglage n'est enregistré</p>
      <button type="button" class="theme" onclick={ontheme}>
        {theme === "dark" ? "Thème clair" : "Thème sombre"}
      </button>
    </header>

    <ol class="rail" aria-label="Étapes de l'accueil">
      {#each STEPS as entry, index (entry.key)}
        <li
          class:current={stepNumber(step) === index + 1}
          class:error={isError(step) && stepNumber(step) === index + 1}
          aria-current={stepNumber(step) === index + 1 ? "step" : undefined}
        >
          <span class="number">{index + 1}</span>
          <span>{entry.label}</span>
        </li>
      {/each}
    </ol>

    <section class="card" aria-labelledby="step-title">
      <Corners count="four" />
      <p class="kicker">{isError(step) ? "Cas d'erreur" : `Étape ${stepNumber(step)} sur 7`}</p>
      <h1 id="step-title" class="text-display" tabindex="-1" bind:this={heading}>{page.title}</h1>
      <p class="lead">{page.lead}</p>

      {@render children()}

      <footer class="actions">
        <Button variant="secondary" disabled={step === "bienvenue"} onclick={onprevious}>
          {previousLabel(step)}
        </Button>
        <Button variant="primary" onclick={onnext}>{nextLabel(step)}</Button>
      </footer>
    </section>

    <nav class="errors" aria-label="Cas d'erreur de la maquette">
      <span class="text-caption">Cas d'erreur :</span>
      {#each ERRORS as entry (entry.key)}
        <button
          type="button"
          class="error-link"
          class:shown={entry.key === step}
          aria-pressed={entry.key === step}
          onclick={() => onstep(entry.key)}
        >
          {entry.label}
        </button>
      {/each}
    </nav>
  </div>
</div>

<style>
  .page {
    box-sizing: border-box;
    height: 100%;
    overflow: auto;
    padding: var(--space-24) var(--space-40) var(--space-20);
    background: radial-gradient(
      circle at 50% 0%,
      var(--color-bg-glow-center) 0%,
      var(--color-bg-glow-mid) 38%,
      var(--color-bg) 75%
    );
    color: var(--color-text);
  }

  .frame {
    width: min(920px, 100%);
    margin: 0 auto;
    display: flex;
    flex-direction: column;
  }

  .top {
    display: flex;
    align-items: center;
    gap: var(--space-16);
  }

  .tag {
    margin: 0;
    font-size: var(--text-caption);
    color: var(--color-warning);
  }

  .theme {
    margin-left: auto;
    padding: var(--space-4) 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: var(--text-small);
    color: var(--color-accent);
    text-decoration: underline;
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .theme:hover {
    color: var(--color-text);
  }

  .rail {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-18);
    margin: var(--space-14) 0 0;
    padding: var(--space-10) 0 var(--space-8);
    list-style: none;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .rail li {
    display: flex;
    align-items: baseline;
    gap: var(--space-6);
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .rail .number {
    font-family: var(--font-condensed);
    font-variant-numeric: tabular-nums;
  }

  .rail .current {
    color: var(--color-accent);
    font-weight: var(--weight-semibold);
  }

  .rail .error {
    color: var(--color-danger);
  }

  .card {
    position: relative;
    margin-top: var(--space-18);
    padding: var(--space-28) var(--space-40);
    background: var(--color-surface);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    box-shadow: var(--shadow-card);
  }

  .kicker {
    margin: 0;
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    font-weight: var(--weight-semibold);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-accent);
  }

  h1 {
    margin: var(--space-10) 0 0;
  }

  h1:focus {
    outline: none;
  }

  .lead {
    max-width: 640px;
    margin: var(--space-10) 0 0;
    font-size: var(--text-lead);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-16);
    margin-top: var(--space-28);
    padding-top: var(--space-20);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .errors {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-8) var(--space-14);
    margin-top: var(--space-16);
  }

  .error-link {
    padding: 0;
    border: 0;
    background: none;
    font: inherit;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
    text-decoration: underline;
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .error-link:hover,
  .error-link.shown {
    color: var(--color-danger);
  }
</style>
