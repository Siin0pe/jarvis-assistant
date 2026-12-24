<script lang="ts">
  // The « Langue et voix » step (ADR-0072): the language of the voice
  // and of the answers (`settings.update`'s `language`), the voice of that
  // language among `models.lock`'s (`settings.update`'s `voices`), and
  // « Écouter un essai » (`voice.test`). The choices are buttons, native and
  // pressed with Enter, Space or a click: an arrow key never sends a change.
  // Only a voice the user can choose is shown, and the voice in use while
  // its model downloads; the test button then plays that voice's sample,
  // shipped in the HUD, instead of asking the core for a voice it cannot
  // speak yet. The step decides no rule: it sends the existing commands and
  // draws what the core answers (ADR-0005).
  import { untrack } from "svelte";
  import { send as coreSend, type Send } from "../../bridge/send";
  import type { CoreSettings } from "../../protocol/CoreSettings";
  import type { Lang } from "../../protocol/Lang";
  import type { ModelInstall } from "../../protocol/ModelInstall";
  import type { VoiceInfo } from "../../protocol/VoiceInfo";
  import { refusalText, testLine, testRefusalText, type VoiceTest } from "../../settings/voice";
  import { playSample as playShippedSample, type PlaySample } from "../../settings/voice-sample";
  import { newest } from "../../settings/revision";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import {
    chosenVoice,
    LANGUAGES,
    mayChoose,
    settingsForLanguage,
    settingsForVoice,
    voiceChoices,
  } from "../journey-voice";

  let {
    settings,
    install = null,
    send = coreSend,
    playSample = playShippedSample,
  }: {
    /** The settings as the core last published them; `null` until the HUD has them. */
    settings: CoreSettings | null;
    /** The models' installation (`models.state`): a voice that finishes downloading is read again. */
    install?: ModelInstall | null;
    /** Sends the step's commands. */
    send?: Send;
    /** Plays a voice's sample while its model is not downloaded. */
    playSample?: PlaySample;
  } = $props();

  /** The settings this step shows: the core's, and a change it accepted. */
  let shown = $state<CoreSettings | null>(untrack(() => settings));
  /** `voice.list`'s answer, once it came. */
  let voices = $state<VoiceInfo[] | "loading" | "failed">("loading");
  /** A `settings.update` is in flight: one change at a time. */
  let putting = $state(false);
  /** Why the last change did not work, for the user. */
  let problem = $state<string | null>(null);

  // The `settings.changed` that follows an accepted change may come after the
  // answer; the newer of the two is shown (as the settings screen does).
  const current = $derived(newest(shown, settings));
  const listed = $derived(Array.isArray(voices) ? voices : null);
  const rows = $derived(current === null || listed === null ? [] : voiceChoices(listed, current));
  const chosen = $derived(current === null || listed === null ? null : chosenVoice(listed, current));
  const testVoiceId = $derived(chosen?.id ?? null);
  const testLang = $derived(current?.language);
  /** How the last test listen went; a change of voice or language forgets it. */
  let tested = $derived.by<VoiceTest | null>(() => {
    void testVoiceId;
    void testLang;
    return null;
  });
  const testSaid = $derived(testLine(tested, testVoiceId, testLang));
  const hint = $derived(
    chosen === null
      ? null
      : chosen.installed
        ? null
        : texts.journey.voiceStep.notDownloaded(chosen.name),
  );
  const canTest = $derived(current !== null && listed !== null && rows.length > 0);
  /**
   * Where each voice of `models.state` stands. A voice that finishes
   * downloading makes the list change, so `voice.list` is read again.
   */
  const voiceStates = $derived(
    (install?.items ?? [])
      .filter((item) => item.part === "voice")
      .map((item) => `${item.modelId}:${item.status.state}`)
      .join("|"),
  );

  /**
   * Reads the voices. A list already on screen stays while it is read again,
   * and stays if the second read fails: the rows (and the focus on one) do
   * not vanish because a voice finished downloading.
   */
  async function loadVoices(): Promise<void> {
    const shownList = Array.isArray(voices);
    if (!shownList) voices = "loading";
    try {
      const answer = await send({ type: "voice.list" });
      if (answer.status === "voices") voices = answer.voices;
      else if (!shownList) voices = "failed";
    } catch {
      if (!shownList) voices = "failed";
    }
  }

  /** Reads the settings again, so the next change goes at the core's revision. */
  async function reread(): Promise<void> {
    try {
      const read = await send({ type: "settings.get" });
      if (read.status === "settings") shown = read.settings;
    } catch {
      // The change was accepted; its `settings.changed` carries the new revision.
    }
  }

  /** Sends `next`, shows it at once when the core takes it, and says why not otherwise. */
  async function apply(next: CoreSettings): Promise<void> {
    if (current === null || putting) return;
    putting = true;
    problem = null;
    tested = null;
    const asked = { ...next, revision: current.revision };
    try {
      const outcome = await send({ type: "settings.update", settings: asked });
      if (outcome.status === "rejected") {
        problem = refusalText(outcome.error);
        if (outcome.error.code === "conflict") await reread();
        return;
      }
      shown = asked;
      await reread();
    } catch {
      problem = texts.voice.refused.unreachable;
    } finally {
      putting = false;
    }
  }

  async function chooseLanguage(lang: Lang): Promise<void> {
    if (current === null || current.language === lang) return;
    await apply(settingsForLanguage(current, lang));
  }

  async function chooseVoice(id: string): Promise<void> {
    if (current === null || chosen?.id === id) return;
    const row = rows.find((one) => one.id === id);
    if (row === undefined || !mayChoose(row)) return;
    await apply(settingsForVoice(current, id));
  }

  /**
   * Says a sentence with the voice chosen for the language (`voice.test`).
   * A voice whose model is not downloaded is never asked of the core: it
   * plays its sample instead, and the button says it is not downloaded when
   * the HUD has none.
   */
  async function listen(): Promise<void> {
    if (current === null || putting || !canTest) return;
    tested = null;
    if (chosen === null) {
      tested = { kind: "failed", text: texts.journey.voiceStep.noVoice };
      return;
    }
    const started: VoiceTest = { kind: "started", voice: chosen.id, lang: current.language };
    if (!chosen.installed) {
      const played = await playSample(chosen.id);
      tested = played ? started : { kind: "failed", text: texts.journey.voiceStep.notDownloaded(chosen.name) };
      return;
    }
    try {
      const outcome = await send({ type: "voice.test", lang: started.lang });
      tested = outcome.status === "rejected" ? { kind: "failed", text: testRefusalText(outcome.error) } : started;
    } catch {
      tested = { kind: "failed", text: texts.voice.testUnreachable };
    }
  }

  // The core publishes the settings with the journey's state; a HUD without
  // them shows the step waiting rather than asking a core that said nothing.
  // The voices are read once the settings come, then again whenever a voice
  // of `models.state` changes state: a voice that finishes downloading
  // becomes choosable and testable without leaving the step.
  let voicesRead = false;
  let seenVoiceStates = "";
  $effect(() => {
    const states = voiceStates;
    if (settings === null) return;
    if (!voicesRead) {
      voicesRead = true;
      seenVoiceStates = states;
      void loadVoices();
      return;
    }
    if (states === seenVoiceStates) return;
    seenVoiceStates = states;
    void loadVoices();
  });
</script>

{#if current !== null}
  <div class="step">
    <fieldset class="group">
      <legend>{texts.journey.voiceStep.language}</legend>
      <div class="languages">
        {#each LANGUAGES as language (language)}
          <button
            type="button"
            class="language"
            aria-pressed={current.language === language}
            aria-disabled={putting}
            onclick={() => void chooseLanguage(language)}
          >
            {texts.journey.voiceStep.languages[language]}
          </button>
        {/each}
      </div>
    </fieldset>

    <fieldset class="group">
      <legend>{texts.journey.voiceStep.voice}</legend>
      <div class="voices-status" role="status">
        {#if voices === "loading"}
          <p class="note">{texts.journey.voiceStep.loading}</p>
        {:else if voices === "failed"}
          <p class="note">{texts.journey.voiceStep.failed}</p>
        {/if}
      </div>
      {#if voices === "failed"}
        <Button size="compact" onclick={() => void loadVoices()}>
          {texts.journey.voiceStep.retry}
        </Button>
      {:else if listed !== null && rows.length === 0}
        <p class="note">{texts.journey.voiceStep.noVoice}</p>
      {:else if listed !== null}
        <div class="voices">
          {#each rows as voice (voice.id)}
            <button
              type="button"
              class="voice"
              aria-pressed={chosen?.id === voice.id}
              aria-disabled={putting || !mayChoose(voice)}
              disabled={!mayChoose(voice)}
              onclick={() => void chooseVoice(voice.id)}
            >
              <span class="mark" aria-hidden="true"></span>
              <span class="name">{voice.name}</span>
              {#if !voice.installed}
                <span class="state">{texts.journey.voiceStep.downloading}</span>
              {/if}
            </button>
          {/each}
        </div>
      {/if}
    </fieldset>

    <div class="listen">
      <Button aria-disabled={!canTest} onclick={() => void listen()}>
        {texts.journey.voiceStep.test}
      </Button>
      {#if hint !== null}
        <p class="hint">{hint}</p>
      {/if}
    </div>
  </div>
{/if}

<div class="live" role="status">
  {#if current === null}
    <p class="note">{texts.voice.loading}</p>
  {:else if testSaid !== null}
    <p class="note">{testSaid.text}</p>
  {/if}
</div>
{#if problem !== null}
  <p class="problem" role="alert">{problem}</p>
{/if}

<style>
  /* The groups sit under the frame's title and lead, on the same plane: a
     legend and a list of rows, no card. Four text sizes in all: the frame's
     title and lead, the names and legends, the rows' state, its hint. */
  .step {
    max-width: 560px;
    margin-top: var(--space-32);
  }

  .group {
    margin: 0;
    padding: 0;
    border: 0;
  }

  .group + .group {
    margin-top: var(--space-28);
  }

  legend {
    padding: 0;
    margin-bottom: var(--space-10);
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
    color: var(--color-text);
  }

  .languages {
    display: flex;
    gap: var(--space-8);
  }

  .language {
    min-height: var(--target-min);
    padding: 0 var(--space-20);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: transparent;
    color: var(--color-text-soft);
    font: inherit;
    font-size: var(--text-body);
    cursor: pointer;
  }

  .language:hover:not(:disabled) {
    border-color: var(--color-line-strong);
    color: var(--color-text);
  }

  .language[aria-pressed="true"] {
    border-color: var(--color-accent);
    color: var(--color-text);
  }

  .language[aria-disabled="true"],
  .voice[aria-disabled="true"] {
    cursor: not-allowed;
  }

  .voices {
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .voice {
    display: flex;
    align-items: center;
    gap: var(--space-12);
    width: 100%;
    min-height: var(--target-min);
    padding: 0;
    border: 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    background: none;
    color: var(--color-text-soft);
    font: inherit;
    font-size: var(--text-body);
    text-align: left;
    cursor: pointer;
  }

  .voice:hover:not(:disabled) {
    color: var(--color-text);
  }

  .voice[aria-pressed="true"] {
    color: var(--color-text);
  }

  .voice:disabled {
    color: var(--color-text-muted);
  }

  /* The chosen voice, in the rail's language: a filled accent dot. */
  .mark {
    flex: none;
    width: 7px;
    height: 7px;
    box-sizing: border-box;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    border-radius: 50%;
  }

  .voice[aria-pressed="true"] .mark {
    border-color: var(--color-accent);
    background: var(--color-accent);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state {
    margin-left: auto;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .listen {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-16);
    margin-top: var(--space-32);
  }

  .hint,
  .note {
    margin: var(--space-12) 0 0;
    font-size: var(--text-caption);
    line-height: var(--leading-list);
    color: var(--color-text-muted);
  }

  .listen .hint {
    flex: 1 1 260px;
    margin: 0;
  }

  .live {
    max-width: 560px;
  }

  .problem {
    max-width: 560px;
    margin: var(--space-12) 0 0;
    font-size: var(--text-caption);
    color: var(--color-danger);
  }
</style>
