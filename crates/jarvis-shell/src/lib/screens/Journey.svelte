<script lang="ts">
  // The first-launch journey's frame (ADR-0072): the app's logo and name above
  // the rail of the steps the core sends, the current step's title and what it
  // settles, « Précédent », « Suivant » and « Terminer », and the download
  // bar under the steps while models download (`journey/DownloadBar.svelte`),
  // with, on the microphone step, when Jarvis will hear his name. It decides
  // no rule: it sends `onboarding.go`, `profile.select` for
  // the model the step holds when the model step is left (the card's proposal
  // until a choice is recorded, ADR-0072 point 2) and, from the last step,
  // `onboarding.finish`, then draws the `onboarding.state` that follows
  // (ADR-0005). Each step's own controls live in its file: « Le dossier » in
  // `steps/FolderStep.svelte`, the welcome and machine steps in
  // `journey/Welcome.svelte` and `journey/Machine.svelte`, the model step in
  // `steps/ModelStep.svelte`, « Langue et voix » in
  // `steps/VoiceStep.svelte`, the microphone step in
  // `steps/MicrophoneStep.svelte`, the download in `steps/DownloadStep.svelte`
  // and the ready step in `steps/ReadyStep.svelte`.
  import { send as coreSend, type Send } from "../bridge/send";
  import type { Command } from "../protocol/Command";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import type { ModelProfileId } from "../protocol/ModelProfileId";
  import type { OnboardingState } from "../protocol/OnboardingState";
  import type { OnboardingStep } from "../protocol/OnboardingStep";
  import type { ShortcutStatus } from "../protocol/ShortcutStatus";
  import type { WakeSource } from "../protocol/WakeSource";
  import type { Since } from "../stores/hud";
  import { stillMotion } from "../still";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ListItem from "../ui/ListItem.svelte";
  import logo from "../../../src-tauri/icons/icon.svg";
  import { mayFinish, mayGoNext, nextStep, previousStep, stepPosition } from "./journey";
  import DownloadBar from "./journey/DownloadBar.svelte";
  import LanguageChoice from "./journey/LanguageChoice.svelte";
  import Machine from "./journey/Machine.svelte";
  import { hearsName } from "./microphone";
  import Welcome from "./journey/Welcome.svelte";
  import DownloadStep from "./steps/DownloadStep.svelte";
  import { initialModelChoice } from "./model-step";
  import { type PickFile, type PickFolder, pickFolder as pickSystemFolder } from "./pick";
  import FolderStep from "./steps/FolderStep.svelte";
  import MicrophoneStep from "./steps/MicrophoneStep.svelte";
  import ModelStep from "./steps/ModelStep.svelte";
  import ReadyStep from "./steps/ReadyStep.svelte";
  import VoiceStep from "./steps/VoiceStep.svelte";
  import Message from "../ui/Message.svelte";

  let {
    journey,
    install = null,
    profile = null,
    level = 0,
    woke = null,
    shortcuts = null,
    waitMs,
    settings = null,
    send = coreSend,
    pick = undefined,
    pickFolder = pickSystemFolder,
    reducedMotion = false,
  }: {
    /** Where the journey stands, as the core last published it. */
    journey: OnboardingState;
    /** The models' installation (`models.state`), for the download bar. */
    install?: ModelInstall | null;
    /**
     * The profile the core has active (`status.profile`), when the card was
     * not read: the step then preselects it. `null` when the caller has no
     * core, as a test.
     */
    profile?: string | null;
    /** The microphone level, 0 to 100 (`voice.level`), for the microphone step. */
    level?: number;
    /** The last wake (`listen.woke`), for the microphone step. */
    woke?: Since<WakeSource> | null;
    /**
     * Each global shortcut and its keys (`shortcuts.state`), for the ready
     * step: the user's own, never written in the HUD.
     */
    shortcuts?: ShortcutStatus[] | null;
    /** How long the microphone step waits for « Jarvis »; 8 s by default. */
    waitMs?: number;
    /** The settings as the core last published them, for the steps that edit them. */
    settings?: CoreSettings | null;
    /** Sends the frame's commands. */
    send?: Send;
    /** The model step's file picker; the demo and the tests give a fake. */
    pick?: PickFile;
    /** The folder step's folder picker; the demo and the tests give a fake. */
    pickFolder?: PickFolder;
    /** The core's `reducedMotion` setting; the system's is read too. */
    reducedMotion?: boolean;
  } = $props();

  const at = $derived(stepPosition(journey));
  const before = $derived(previousStep(journey));
  const after = $derived(nextStep(journey));
  const canNext = $derived(mayGoNext(journey, install));
  const canFinish = $derived(mayFinish(journey, install));
  /** On the microphone step, before Jarvis can hear his name: when he will. */
  const wakeNote = $derived(
    journey.step === "microphone" && !hearsName(install) ? texts.journey.download.wakeLater : null,
  );
  const still = $derived(stillMotion(reducedMotion));
  const title = $derived(texts.journey.steps[journey.step]);
  const announcement = $derived(texts.journey.announce(at + 1, journey.steps.length, title));
  /** The first screen and the welcome step offer the language, before the voice step. */
  const asksLanguage = $derived(journey.step === journey.steps[0] || journey.step === "welcome");

  /** The title of the current step, focused at each arrival. */
  let heading = $state<HTMLHeadingElement | null>(null);
  /** The step whose title already took the focus. */
  let focused: OnboardingStep | null = null;
  /** The move asked for and not answered yet; one at a time. */
  let pending = $state<OnboardingStep | "finish" | null>(null);
  /** Why the last move did not work, for the user. */
  let problem = $state<Sentence | null>(null);
  /** The model the user picked in the model step, before it is sent. */
  let modelChoice = $state<ModelProfileId | null>(null);
  /** The microphone step heard one « Jarvis ». */
  let heard = $state(false);
  /** The microphone step was opened in this mount. */
  let visitedMicrophone = $state(false);
  /**
   * The microphone step was opened and left without one « Jarvis »: the
   * ready step says the wake word was not tried (ADR-0072 point 2). A
   * journey reopened at a later step claims nothing.
   */
  const wakeSkipped = $derived(visitedMicrophone && !heard);
  /** The microphone step may be passed until it heard a « Jarvis ». */
  const nextLabel = $derived(journey.step === "microphone" && !heard ? texts.journey.pass : texts.journey.next);

  $effect(() => {
    const step = journey.step;
    if (step === "microphone") visitedMicrophone = true;
    if (step === focused || heading === null) return;
    focused = step;
    heading.focus({ preventScroll: true });
  });

  /** Sends one of the journey's commands; answers why it was refused, if so. */
  async function submit(command: Command, step: OnboardingStep): Promise<Sentence | null> {
    const outcome = await send(command);
    if (outcome.status !== "rejected") return null;
    if (outcome.error.code === "onboarding_refused") {
      return () => texts.journey.refused(texts.journey.steps[step]);
    }
    // The disk has no room for the downloads (ADR-0129).
    if (outcome.error.code === "models_folder_refused") {
      const { reason } = outcome.error;
      if (reason !== "disk_full") {
        return () => texts.journey.folderStep.refused[reason];
      }
      return journey.step === "model"
        ? () => texts.journey.modelStep.chosenNoRoom
        : () => texts.journey.folderStep.noRoom;
    }
    return command.type === "profile.select"
      ? () => texts.journey.profileRefused
      : () => texts.journey.unreachable;
  }

  async function go(step: OnboardingStep): Promise<void> {
    if (pending !== null) return;
    pending = step;
    problem = null;
    try {
      problem = await submit({ type: "onboarding.go", step }, step);
    } catch {
      problem = () => texts.journey.unreachable;
    } finally {
      pending = null;
    }
  }

  function previous(): void {
    if (before !== null) void go(before);
  }

  async function next(): Promise<void> {
    const target = after;
    if (target === null || !canNext || pending !== null) return;
    pending = target;
    problem = null;
    try {
      let refusal: Sentence | null = null;
      // Leaving the model step writes the choice: the one the user picked,
      // or the profile the core's card proposes (ADR-0072 point 2), never
      // the first start's seeded default.
      if (journey.step === "model") {
        const chosen = modelChoice ?? initialModelChoice(journey, profile);
        if (chosen !== null && chosen !== "") {
          refusal = await submit({ type: "profile.select", profile: chosen }, journey.step);
        }
      }
      if (refusal === null) {
        refusal = await submit({ type: "onboarding.go", step: target }, target);
      }
      problem = refusal;
    } catch {
      problem = () => texts.journey.unreachable;
    } finally {
      pending = null;
    }
  }

  async function finish(): Promise<void> {
    if (pending !== null || !canFinish) return;
    pending = "finish";
    problem = null;
    try {
      problem = await submit({ type: "onboarding.finish" }, journey.step);
    } catch {
      problem = () => texts.journey.unreachable;
    } finally {
      pending = null;
    }
  }
</script>

<main class="journey">
  <aside class="rail">
    <p class="brand text-body weight-semibold">
      <img class="logo" src={logo} alt="" width="32" height="32" />{texts.brand.name}
    </p>

    <nav aria-label={texts.journey.rail}>
      <ol class="steps">
        {#each journey.steps as step, index (step)}
          <li>
            {#if index < at}
              <ListItem class="step done" aria-disabled={pending !== null} onclick={() => void go(step)}>
                <span class="mark" aria-hidden="true"></span>{texts.journey.steps[step]}
              </ListItem>
            {:else}
              <span
                class="step"
                class:current={index === at}
                aria-current={index === at ? "step" : undefined}
              >
                <span class="mark" aria-hidden="true"></span>{texts.journey.steps[step]}
              </span>
            {/if}
          </li>
        {/each}
      </ol>
    </nav>

    <!-- The download step draws the same progress, row by row. -->
    {#if journey.step !== "download"}
      <DownloadBar {install} {still} note={wakeNote} />
    {/if}
  </aside>

  <section class="content" aria-labelledby="journey-title">
    <div class="column">
      <h1 id="journey-title" class="text-title" tabindex="-1" bind:this={heading}>{title}</h1>
      {#if texts.journey.leads[journey.step] !== null}
        <p class="lead text-body">{texts.journey.leads[journey.step]}</p>
      {/if}
      {#if asksLanguage}
        <LanguageChoice {settings} {send} />
      {/if}
      {#if journey.step === "folder"}
        <FolderStep {journey} {send} pick={pickFolder} />
      {:else if journey.step === "welcome"}
        <Welcome />
      {:else if journey.step === "machine"}
        <Machine machine={journey.machine} />
      {:else if journey.step === "model"}
        <ModelStep
          {journey}
          choice={modelChoice}
          onchoose={(profile) => (modelChoice = profile)}
          {send}
          {pick}
        />
      {:else if journey.step === "voice"}
        <VoiceStep {settings} {install} {send} />
      {:else if journey.step === "microphone"}
        <MicrophoneStep
          {send}
          {level}
          {woke}
          {install}
          {reducedMotion}
          {waitMs}
          recommended={journey.machine?.recommendedRecognition ?? null}
          bind:heard
        />
      {:else if journey.step === "download"}
        <DownloadStep {install} {send} {reducedMotion} />
      {:else if journey.step === "ready"}
        <ReadyStep {shortcuts} {wakeSkipped} />
      {/if}
    </div>
  </section>

  <footer class="foot">
    <p class="visually-hidden" role="status">{announcement}</p>
    {#if problem !== null}
      <Message tone="error" class="journey-problem" role="alert">{problem()}</Message>
    {/if}
    <div class="actions">
      <Button onclick={previous} disabled={before === null} aria-disabled={pending !== null}>
        {texts.journey.previous}
      </Button>
      {#if canFinish && after !== null}
        <!-- A relaunched journey ends from any step (ADR-0072 point 6). -->
        <Button onclick={finish} aria-disabled={pending !== null}>
          {texts.journey.finish}
        </Button>
      {/if}
      {#if after === null}
        <Button
          variant="primary"
          onclick={finish}
          disabled={!canFinish}
          aria-disabled={pending !== null}
        >
          {texts.journey.finish}
        </Button>
      {:else}
        <Button
          variant="primary"
          onclick={next}
          disabled={!canNext}
          aria-disabled={pending !== null}
        >
          {nextLabel}
        </Button>
      {/if}
    </div>
  </footer>
</main>

<style>
  /* One content plane: the window itself, split by a rail and a rule, with
     no card and no decoration beyond the app's logo. Four text sizes: the
     title, the lead and the app's name, the steps and buttons, the
     download's caption. Every button of the journey, the steps' own
     included, takes the text's face. */
  .journey {
    --button-font: var(--font-sans);
    --button-tracking: normal;
    height: 100%;
    display: grid;
    grid-template-columns: var(--width-nav) minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    box-sizing: border-box;
    background: var(--color-bg);
  }

  @media (max-width: 1199px) {
    .journey {
      grid-template-columns: var(--width-nav-narrow) minmax(0, 1fr);
    }
  }

  .rail {
    grid-row: 1 / -1;
    /* Scrolls when notices above the journey leave it less than its steps. */
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--space-32);
    padding: var(--space-32) var(--space-32) var(--space-48);
    box-sizing: border-box;
    border-right: var(--stroke-hairline) solid var(--color-line-faint);
  }

  /* The narrow column leaves its room to the steps' words, which break
     between words only, and to the download under them. */
  @media (max-width: 1199px) {
    .rail {
      gap: var(--space-24);
      padding: var(--space-24) var(--space-12);
    }
  }

  .brand {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    margin: 0;
    color: var(--color-text);
  }

  .logo {
    flex: none;
    display: block;
  }

  .steps {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
  }

  /* A step done is a `ListItem`; the others are words in the same place. */
  .steps :global(.step) {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    box-sizing: border-box;
    width: 100%;
    padding: var(--space-8) var(--space-12);
    color: var(--color-text-muted);
    text-align: left;
  }

  .steps .step.current {
    color: var(--color-text);
  }

  .mark {
    flex: none;
    width: var(--size-mark);
    height: var(--size-mark);
    box-sizing: border-box;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    border-radius: 50%;
  }

  .step.current .mark {
    border-color: var(--color-accent);
    background: var(--color-accent);
  }

  .steps :global(.step.done .mark) {
    border-color: var(--color-accent);
  }

  /* The step's one scroll area spans the whole column right of the rail, so
     its bar runs along the window's edge; it scrolls vertically only. The
     column inside is centred, and at least as tall as the area so a short
     step sits in its middle; a long one grows it, and its bottom padding
     keeps the last line above the footer. */
  .content {
    min-width: 0;
    overflow: hidden auto;
  }

  .column {
    display: flex;
    flex-direction: column;
    justify-content: center;
    width: 100%;
    max-width: calc(var(--width-prose) + 2 * var(--space-48));
    min-height: 100%;
    margin: 0 auto;
    padding: var(--space-48);
    box-sizing: border-box;
  }

  h1 {
    margin: 0;
  }

  .lead {
    max-width: var(--width-prose);
    margin: var(--space-16) 0 0;
    color: var(--color-text-soft);
  }

  .foot {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    min-height: calc(var(--target-min) + 2 * var(--space-16));
    padding: var(--space-16) var(--space-48);
    box-sizing: border-box;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  :global(.journey-problem) {
    margin: 0 auto 0 0;
  }

  .actions {
    display: flex;
    gap: var(--space-12);
    margin-left: auto;
  }
</style>
