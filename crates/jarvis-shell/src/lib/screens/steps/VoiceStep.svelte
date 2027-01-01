<script lang="ts">
  // The « Langue et voix » step (ADR-0072): the language of the voice
  // and of the answers (`settings.update`'s `language`), the voice of that
  // language among `models.lock`'s (`settings.update`'s `voices`), and
  // « Écouter un essai » (`voice.test`). The language is a group of buttons
  // and the voice a list, each on its row.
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
  import { refusalText, runVoiceTest, testLine, type VoiceTest } from "../../settings/voice";
  import { playSample as playShippedSample, type PlaySample } from "../../settings/voice-sample";
  import { newest } from "../../settings/revision";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import Row from "../../ui/Row.svelte";
  import Select from "../../ui/Select.svelte";
  import LanguageButtons from "../LanguageButtons.svelte";
  import Message from "../../ui/Message.svelte";
  import {
    chosenVoice,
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
  let problem = $state<Sentence | null>(null);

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
  let presses = 0;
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

  /** The list's own value: the voice in use, or the one just picked. */
  let picked = $derived(chosen?.id);
  const options = $derived(
    rows.map((voice) => ({
      value: voice.id,
      label: voice.installed ? voice.name : `${voice.name} · ${texts.journey.voiceStep.downloading}`,
      disabled: !mayChoose(voice),
    })),
  );
  /** What stands for the list while there is none to show. */
  const voicesStatus = $derived(
    voices === "loading"
      ? texts.journey.voiceStep.loading
      : voices === "failed"
        ? texts.journey.voiceStep.failed
        : rows.length === 0
          ? texts.journey.voiceStep.noVoice
          : "",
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
    const asked = { ...next, revision: current.revision };
    try {
      const outcome = await send({ type: "settings.update", settings: asked });
      if (outcome.status === "rejected") {
        problem = () => refusalText(outcome.error);
        if (outcome.error.code === "conflict") await reread();
        return;
      }
      shown = asked;
      await reread();
    } catch {
      problem = () => texts.voice.refused.unreachable;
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
   * Puts the list back on the voice the core holds, after a pick it did not
   * take. The element is written too: set back before it was drawn, `picked`
   * alone would not have changed and the list would keep the pick.
   */
  function putBack(list: HTMLSelectElement): void {
    picked = chosen?.id;
    list.value = chosen?.id ?? "";
  }

  /**
   * Says a sentence with the voice chosen for the language (`voice.test`).
   * A voice whose model is not downloaded is never asked of the core: it
   * plays its sample instead, and the button says it is not downloaded when
   * the HUD has none.
   */
  async function listen(): Promise<void> {
    if (current === null || putting || !canTest) return;
    const press = ++presses;
    tested = null;
    if (chosen === null) {
      tested = { kind: "failed", text: () => texts.journey.voiceStep.noVoice };
      return;
    }
    const said = await runVoiceTest(
      { kind: "started", voice: chosen.id, lang: current.language },
      chosen.installed ? null : () => texts.journey.voiceStep.notDownloaded(chosen.name),
      send,
      playSample,
    );
    // A later press owns the line: an older answer may come after its.
    if (press === presses) tested = said;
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

{#snippet voiceList(id: string, helpId: string | undefined)}
  <Select
    {id}
    aria-describedby={helpId}
    {options}
    bind:value={picked}
    aria-disabled={putting || undefined}
    onchange={(event) => {
      const list = event.currentTarget;
      if (putting) putBack(list);
      else void chooseVoice(list.value).then(() => putBack(list));
    }}
  />
{/snippet}

{#if current !== null}
  <div class="step">
    <LanguageButtons
      current={current.language}
      disabled={putting}
      onchoose={(language) => void chooseLanguage(language)}
    />

    <Row
      title={texts.journey.voiceStep.voice}
      status={voicesStatus}
      control={rows.length === 0 ? undefined : voiceList}
    />
    {#if voices === "failed"}
      <div>
        <Button size="compact" onclick={() => void loadVoices()}>
          {texts.journey.voiceStep.retry}
        </Button>
      </div>
    {/if}

    <div class="listen">
      <Button aria-disabled={!canTest} onclick={() => void listen()}>
        {texts.journey.voiceStep.test}
      </Button>
      {#if hint !== null}
        <p class="hint text-caption">{hint}</p>
      {/if}
    </div>
  </div>
{/if}

<div class="live" role="status">
  {#if current === null}
    <p class="note text-caption">{texts.voice.loading}</p>
  {:else if testSaid !== null}
    <p class="note text-caption">{testSaid.text}</p>
  {/if}
</div>
{#if problem !== null}
  <Message tone="error" class="voice-problem" role="alert">{problem()}</Message>
{/if}

<style>
  .step {
    display: grid;
    gap: var(--space-12);
  }

  .listen {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--space-16);
  }

  .hint {
    flex: 1 1 var(--size-hint);
    margin: 0;
    color: var(--color-text-muted);
  }

  .note {
    margin: 0;
    color: var(--color-text-muted);
  }

  /* Mounted to be read out, and no line of the column while it says nothing. */
  .live:empty {
    position: absolute;
  }

  :global(.voice-problem) {
    margin: 0;
  }
</style>
