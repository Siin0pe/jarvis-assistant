<script lang="ts">
  // The journey's microphone step (ADR-0072): the microphones of the
  // system with the default preselected and the choice recorded by the core
  // (`audio.devices`, `settings.update`), the level in real time while the
  // step is shown (`voice.level`, §6.7: the core measures it only while the
  // HUD is visible, from the moment a microphone is chosen), and one
  // « Jarvis » said: the step waits for a `listen.woke`, which comes from the
  // name found in the recognizer's transcript (ADR-0080), and says
  // « entendu »; after 8 s it offers to retry or pass. Before the listening
  // models are installed (`models.state`) nothing can hear the name: the
  // step shows the level, asks for no « Jarvis » and can be passed; the
  // frame says under its download bar when it will. Under the level, the
  // recognition model (`RecognitionRow`, ADR-0100). Each field has its label
  // above it, at one width. A microphone whose noise suppressor reshapes the
  // voice gets, under the list, the line that offers the direct one
  // (`ProcessedMicrophone`). It decides no choice of its own: the settings
  // carry the microphone and the model, and the core records what it is
  // sent.
  import { onDestroy, onMount, untrack } from "svelte";
  import type { Send } from "../../bridge/send";
  import type { AudioDevice } from "../../protocol/AudioDevice";
  import type { CoreSettings } from "../../protocol/CoreSettings";
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import type { RecognitionModel } from "../../protocol/RecognitionModel";
  import type { WakeSource } from "../../protocol/WakeSource";
  import ProcessedMicrophone from "../../settings/ProcessedMicrophone.svelte";
  import RecognitionRow from "../../settings/RecognitionRow.svelte";
  import { inputDevice, microphoneOptions, refusalText } from "../../settings/voice";
  import { stillMotion } from "../../still";
  import type { Since } from "../../stores/hud";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Select from "../../ui/Select.svelte";
  import { chosenMicrophone, hearsName, isNewWakeWord, levelPercent, WAKE_WAIT_MS } from "../microphone";

  let {
    send,
    level = 0,
    woke = null,
    install = null,
    heard = $bindable(false),
    waitMs = WAKE_WAIT_MS,
    reducedMotion = false,
    recommended = null,
  }: {
    /** Sends the step's commands to the core. */
    send: Send;
    /** The microphone level, 0 to 100 (`voice.level`'s input). */
    level?: number;
    /** The last wake (`listen.woke`); a new one is what the step waits for. */
    woke?: Since<WakeSource> | null;
    /** The models' installation (`models.state`): the name is heard once the listening models are in. */
    install?: ModelInstall | null;
    /**
     * The wake word was heard. Bound: the frame names its primary button
     * from it (« Passer » until then, ADR-0072 point 2).
     */
    heard?: boolean;
    /** How long to wait for « Jarvis »; 8 s (`WAKE_WAIT_MS`). */
    waitMs?: number;
    /** The core's `reducedMotion` setting; the system's is read too. */
    reducedMotion?: boolean;
    /** The recognition model recommended for the processor (`MachineState`, ADR-0114). */
    recommended?: RecognitionModel | null;
  } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: CoreSettings };

  let loaded = $state<Loaded>({ kind: "loading" });
  /** `audio.devices`'s answer, or why it could not be read. */
  let devices = $state<AudioDevice[] | "loading" | "failed">("loading");
  /** The wait elapsed with no wake: the step offers to retry or pass. */
  let expired = $state(false);
  /** Why the microphone choice did not reach the core, for the user. */
  let problem = $state<Sentence | null>(null);
  /** Each retry, and each change of microphone, starts the wait again. */
  let attempt = $state(0);
  let timer: ReturnType<typeof setTimeout> | null = null;
  /** The step's column: « Réessayer » removes itself, so the focus goes here. */
  let column: HTMLDivElement | undefined;
  /** The last wake the step already accounted for: an older one is no proof. */
  let seen = $state<Since<WakeSource> | null>(untrack(() => woke));

  const still = $derived(stillMotion(reducedMotion));
  const listed = $derived(Array.isArray(devices) ? devices : null);
  const settings = $derived(loaded.kind === "ready" ? loaded.settings : null);
  const microphones = $derived(microphoneOptions(listed, settings?.inputDevice ?? null));
  const shownDevice = $derived(chosenMicrophone(listed, settings?.inputDevice ?? null));
  const percent = $derived(levelPercent(level));
  /** The microphone's level shows while the system lists a microphone. */
  const hasMicrophone = $derived(listed !== null && listed.length > 0);
  /** The name can be heard: the listening models are installed. */
  const nameReady = $derived(hearsName(install));
  /** A wake can be tested only with a microphone and the listening models. */
  const canWake = $derived(hasMicrophone && nameReady);
  const trouble = $derived(
    devices === "failed"
      ? texts.journey.microphone.devicesFailed
      : listed !== null && listed.length === 0
        ? texts.journey.microphone.noMicrophone
        : loaded.kind === "failed"
          ? texts.journey.microphone.settingsFailed
          : null,
  );

  function stopTimer(): void {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  // The wait runs while the step can test a wake: from the list's answer, and
  // again on each retry or microphone change. Without a microphone there is
  // nothing to hear, so the step only says what to do.
  $effect(() => {
    const wait = canWake;
    const generation = attempt;
    stopTimer();
    expired = false;
    if (!wait || heard) return;
    timer = setTimeout(() => {
      timer = null;
      if (!heard && generation === attempt) expired = true;
    }, waitMs);
    return stopTimer;
  });

  // A new wake word, after the step opened, is what « entendu » means.
  $effect(() => {
    if (!isNewWakeWord(woke, seen)) return;
    seen = woke;
    heard = true;
    expired = false;
    stopTimer();
  });

  onMount(() => {
    void load();
  });
  onDestroy(stopTimer);

  /** The microphones, or why they could not be read. */
  async function loadDevices(): Promise<void> {
    devices = "loading";
    try {
      const read = await send({ type: "audio.devices" });
      devices = read.status === "audio_devices" ? read.devices : "failed";
    } catch {
      devices = "failed";
    }
  }

  /** The settings again, where the chosen microphone is kept. */
  async function loadSettings(): Promise<void> {
    if (loaded.kind !== "ready") loaded = { kind: "loading" };
    try {
      const read = await send({ type: "settings.get" });
      if (read.status === "settings") loaded = { kind: "ready", settings: read.settings };
      else if (loaded.kind !== "ready") loaded = { kind: "failed" };
    } catch {
      if (loaded.kind !== "ready") loaded = { kind: "failed" };
    }
  }

  async function load(): Promise<void> {
    void loadDevices();
    await loadSettings();
  }

  /** Reads the list and the settings again, and starts the wait over. */
  function retry(): void {
    problem = null;
    attempt += 1;
    column?.focus();
    void load();
  }

  /** Waits for « Jarvis » again; the button that asked is gone, so the focus stays in the step. */
  function waitAgain(): void {
    attempt += 1;
    column?.focus();
  }

  async function change(value: string): Promise<void> {
    const current = settings;
    if (current === null) return;
    problem = null;
    try {
      const outcome = await send({
        type: "settings.update",
        settings: { ...current, inputDevice: inputDevice(value) },
      });
      if (outcome.status === "rejected") {
        problem = () => refusalText(outcome.error);
        if (outcome.error.code === "conflict") void loadSettings();
        return;
      }
      await loadSettings();
      // A wake heard on the old microphone proves nothing about the new one.
      heard = false;
      seen = untrack(() => woke);
      attempt += 1;
    } catch {
      problem = () => texts.journey.unreachable;
    }
  }

  const valueOf = (event: Event) => (event.currentTarget as HTMLSelectElement).value;
</script>

<div class="step" tabindex="-1" bind:this={column}>
  {#if loaded.kind === "loading" && devices === "loading"}
    <p class="note" role="status">{texts.journey.microphone.loading}</p>
  {:else}
    <div class="field">
      <label class="label" for="journey-microphone">{texts.journey.microphone.choose}</label>
      <div class="choice">
        <Select
          id="journey-microphone"
          options={microphones}
          value={shownDevice}
          disabled={settings === null || listed === null || listed.length === 0}
          onchange={(event) => void change(valueOf(event))}
        />
      </div>
      <ProcessedMicrophone devices={listed} chosen={settings?.inputDevice ?? null} choose={(id) => void change(id)} />
    </div>

    {#if trouble !== null}
      <p class="note problem" role="alert">{trouble}</p>
      <div class="retry">
        <Button size="compact" onclick={retry}>{texts.journey.microphone.retry}</Button>
      </div>
    {/if}

    {#if hasMicrophone}
      <div class="field">
        <p class="label" id="journey-level">{texts.journey.microphone.level}</p>
        <div
          class="track"
          role="meter"
          aria-labelledby="journey-level"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
        >
          <div class="fill" class:still style:width={`${percent}%`}></div>
        </div>
      </div>
    {/if}

    <div class="field">
      <RecognitionRow {settings} models={install} {send} changed={() => void loadSettings()} stacked {recommended} />
    </div>

    {#if canWake}
      <p class="wake" class:heard aria-live="polite">
        {#if heard}
          {texts.journey.microphone.heard}
        {:else if expired}
          {texts.journey.microphone.timeout}
        {:else}
          {texts.journey.microphone.waiting}
        {/if}
      </p>

      {#if expired && !heard}
        <div class="retry">
          <Button size="compact" onclick={waitAgain}>{texts.journey.microphone.retry}</Button>
        </div>
      {/if}
    {/if}

    {#if problem !== null}
      <p class="note problem" role="alert">{problem()}</p>
    {/if}
  {/if}
</div>

<style>
  /* One column inside the frame's plane: the label and the list, the level's
     bar, the wake's line. No card, no decoration, the frame's four widths. */
  .step {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    width: 100%;
    max-width: 420px;
    margin-top: var(--space-32);
  }

  /* Each setting: its label above, at the column's width. */
  .field {
    display: flex;
    flex-direction: column;
    width: 100%;
  }

  .field + .field,
  .retry + .field {
    margin-top: var(--space-24);
  }

  /* Focused by the code only, after a button of the step went away. */
  .step:focus {
    outline: none;
  }

  .label {
    margin: 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .choice {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-8);
  }

  .track {
    height: 6px;
    margin-top: var(--space-8);
    overflow: hidden;
    border-radius: var(--radius);
    background: var(--color-line-faint);
  }

  .fill {
    height: 100%;
    border-radius: var(--radius);
    background: var(--color-accent);
    transition: width var(--duration-fade) var(--ease-out);
  }

  /* The core asked for less motion; the system's own preference is
     the tokens'. The bar then steps to its value. */
  .fill.still {
    transition: none;
  }

  .wake {
    margin: var(--space-24) 0 0;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .wake.heard {
    color: var(--color-success);
  }

  .note {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }

  .retry {
    margin-top: var(--space-12);
  }
</style>
