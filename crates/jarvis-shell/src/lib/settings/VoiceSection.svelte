<script lang="ts">
  // The voice section (mockup `Reglages`, right column): waking on
  // the name and push to talk (`settings.update`), the spoken answers on
  // or off (`voice.output`, EF-14), the microphone (`audio.devices`). The
  // screen follows the core: a change shows at once, then the next
  // `settings.changed` decides; a refusal puts back what the core holds, and
  // an accepted change reads the settings again so the next one is sent at
  // the revision the core now holds.
  // The spoken answers' switch is also changed by voice (« coupe ta voix »): it moves only when the core's value does.
  // The voice of the settings' language is chosen among `voice.list`'s,
  // sent as `settings.update`'s `voices`, and « Tester la voix »
  // sends `voice.test`: the core says a sentence with it. A voice whose model
  // is not downloaded plays the sample the HUD ships instead.
  import type { Send } from "../bridge/send";
  import type { AudioDevice } from "../protocol/AudioDevice";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { HudState } from "../stores/hud";
  import type { VoiceInfo } from "../protocol/VoiceInfo";
  import { type Sentence, texts } from "../texts";
  import ProcessedMicrophone from "./ProcessedMicrophone.svelte";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import Select from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Switch from "../ui/Switch.svelte";
  import { newest } from "./revision";
  import { playSample as playShippedSample, type PlaySample } from "./voice-sample";
  import {
    inputDevice,
    microphoneOptions,
    processedMicrophone,
    refusalText,
    SYSTEM_MICROPHONE,
    runVoiceTest,
    testLine,
    voiceInUse,
    voiceOptions,
    withVoice,
    type VoiceChange,
    type VoiceTest,
  } from "./voice";

  let {
    hud,
    send,
    playSample = playShippedSample,
  }: {
    hud: HudState;
    send: Send;
    /** Plays a voice's sample while its model is not downloaded. */
    playSample?: PlaySample;
  } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: CoreSettings };

  let loaded = $state<Loaded>({ kind: "loading" });
  /** `audio.devices`'s answer, or why it could not be read. */
  let devices = $state<AudioDevice[] | "loading" | "failed">("loading");
  /** `voice.list`'s answer, once it came. */
  let voices = $state<VoiceInfo[] | "loading" | "failed">("loading");
  /** A change sent and accepted, shown until the core reports a newer revision. */
  let asked = $state<{ change: VoiceChange; revision: number } | null>(null);
  let refusal: Sentence | null = $state(null);
  /** Bumped to draw the controls again from the core's values after a refusal. */
  let resets = $state(0);

  const core = $derived(newest(loaded.kind === "ready" ? loaded.settings : null, hud.settings));
  const shown = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? { ...core, ...asked.change } : core;
  });
  const voiceOutput = $derived(hud.voiceOutput ?? shown?.voiceOutput ?? true);
  /** The switch's drawn position: a move is put back and only asked for. */
  let outputShown = $derived(voiceOutput);
  const listedDevices = $derived(Array.isArray(devices) ? devices : null);
  const microphones = $derived(microphoneOptions(listedDevices, shown?.inputDevice ?? null));
  const microphoneHelp = $derived(
    devices === "failed"
      ? texts.voice.devicesFailed
      : listedDevices !== null && listedDevices.length === 0
        ? texts.voice.noMicrophone
        : undefined,
  );
  /** A processed microphone in use, under the microphone's row. */
  const processed = $derived(processedMicrophone(listedDevices, shown?.inputDevice ?? null) !== null);
  const listed = $derived(Array.isArray(voices) ? voices : null);
  // Until the list comes, the voice the settings name, as is.
  const voice = $derived(
    shown === null ? null : listed === null ? (shown.voices[shown.language] ?? null) : voiceInUse(listed, shown),
  );
  const testLang = $derived(shown?.language);
  /** How the last « Tester la voix » went; a change of voice or language forgets it. */
  let tested = $derived.by<VoiceTest | null>(() => {
    void voice;
    void testLang;
    return null;
  });
  const testSaid = $derived(testLine(tested, voice, testLang));
  let presses = 0;
  const voiceChoices = $derived(shown === null ? [] : voiceOptions(listed, shown.language, voice));
  const voiceHelp = $derived(
    voices === "failed"
      ? texts.voice.voicesFailed
      : listed !== null && voiceChoices.length === 0
        ? texts.voice.noVoice
        : undefined,
  );

  const wakeWordHelp = $derived(
    shown?.pushToTalk ? texts.voice.wakeWordPushToTalk : shown?.wakeWord ? undefined : texts.voice.wakeWordOff,
  );

  async function loadVoices(): Promise<void> {
    voices = "loading";
    try {
      const answer = await send({ type: "voice.list" });
      voices = answer.status === "voices" ? answer.voices : "failed";
    } catch {
      voices = "failed";
    }
  }

  async function testVoice(): Promise<void> {
    if (shown === null || voice === null) return;
    const press = ++presses;
    tested = null;
    const chosen = listed?.find((one) => one.id === voice);
    const said = await runVoiceTest(
      { kind: "started", voice, lang: shown.language },
      chosen !== undefined && !chosen.installed ? () => texts.voice.testNotDownloaded : null,
      send,
      playSample,
    );
    // A later press owns the line: an older answer may come after its.
    if (press === presses) tested = said;
  }

  async function load(): Promise<void> {
    loaded = { kind: "loading" };
    void loadVoices();
    void loadDevices();
    await loadSettings();
  }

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

  /** Reads the settings again; one already shown stays until the answer. */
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

  async function change(change: VoiceChange): Promise<void> {
    const base = shown;
    if (base === null) return;
    refusal = null;
    let text: Sentence | null;
    try {
      const outcome = await send({ type: "settings.update", settings: { ...base, ...change } });
      text = outcome.status === "rejected" ? () => refusalText(outcome.error) : null;
      if (outcome.status === "rejected" && outcome.error.code === "conflict") void loadSettings();
    } catch {
      text = () => texts.voice.refused.unreachable;
    }
    if (text === null) {
      asked = { change: { ...asked?.change, ...change }, revision: base.revision };
      // The core's revision went up: read it again, so the next change is sent
      // at that revision even without its event.
      void loadSettings();
      return;
    }
    asked = null;
    refusal = text;
    resets += 1;
  }

  async function setVoiceOutput(enabled: boolean): Promise<void> {
    refusal = null;
    try {
      const outcome = await send({ type: "voice.output", enabled });
      if (outcome.status === "rejected") refusal = () => refusalText(outcome.error);
      // `voice.output` raises the revision too.
      else void loadSettings();
    } catch {
      refusal = () => texts.voice.refused.unreachable;
    }
  }

  function moveOutput(): void {
    const enabled = outputShown;
    outputShown = voiceOutput;
    void setVoiceOutput(enabled);
  }

  const checked = (event: Event) => (event.currentTarget as HTMLInputElement).checked;
  const valueOf = (event: Event) => (event.currentTarget as HTMLInputElement | HTMLSelectElement).value;

  void load();
</script>

<section aria-labelledby="voice-title">
  <h2 id="voice-title" class="text-title">{texts.voice.title}</h2>

  {#if loaded.kind === "loading" && shown === null}
    <p class="note" role="status">{texts.voice.loading}</p>
  {:else if shown === null}
    <p class="note problem" role="alert">{texts.voice.loadFailed}</p>
    <Button onclick={() => void load()}>{texts.voice.retry}</Button>
  {:else}
    {#key resets}
      <div class="rows">
        <SettingRow label={texts.voice.wakeWord} help={wakeWordHelp}>
          {#snippet control(id, helpId)}
            <Checkbox
              {id}
              checked={shown.wakeWord}
              aria-describedby={helpId}
              onchange={(event) => void change({ wakeWord: checked(event) })}
            />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.pushToTalk} help={texts.voice.pushToTalkHelp}>
          {#snippet control(id, helpId)}
            <Checkbox
              {id}
              checked={shown.pushToTalk}
              aria-describedby={helpId}
              onchange={(event) => void change({ pushToTalk: checked(event) })}
            />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.voiceOutput}>
          {#snippet control(id)}
            <Switch {id} bind:checked={outputShown} onchange={moveOutput} />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.voice} help={voiceHelp}>
          {#snippet control(id, helpId)}
            <Select
              {id}
              options={voiceChoices}
              value={voice ?? ""}
              disabled={listed === null || voiceChoices.length === 0}
              aria-describedby={helpId}
              onchange={(event) => void change({ voices: withVoice(shown, valueOf(event)) })}
            />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.microphone} help={microphoneHelp}>
          {#snippet control(id, helpId)}
            <div class="devices">
              <Select
                {id}
                options={microphones}
                value={shown.inputDevice ?? SYSTEM_MICROPHONE}
                disabled={listedDevices === null}
                aria-describedby={helpId}
                onchange={(event) => void change({ inputDevice: inputDevice(valueOf(event)) })}
              />
              {#if devices === "failed"}
                <Button size="compact" onclick={() => void loadDevices()}>{texts.voice.retry}</Button>
              {/if}
            </div>
          {/snippet}
        </SettingRow>
        {#if processed}
          <div class="warning">
            <ProcessedMicrophone
              devices={listedDevices}
              chosen={shown.inputDevice}
              choose={(id) => void change({ inputDevice: id })}
            />
          </div>
        {/if}
      </div>
    {/key}
    <div class="test">
      <Button disabled={voice === null} onclick={() => void testVoice()}>{texts.voice.test}</Button>
    </div>
  {/if}

  <div class="live" role="status">
    {#if refusal !== null}
      <p class="note problem">{refusal()}</p>
    {/if}
    {#if testSaid !== null}
      <p class="note" class:problem={testSaid.failed}>{testSaid.text}</p>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-24);
  }

  .test {
    margin-top: var(--space-16);
  }

  .devices {
    display: flex;
    align-items: center;
    gap: var(--space-8);
    min-width: 0;
  }

  /* A long microphone name is cut in the list rather than widening the page. */
  .devices :global(select) {
    min-width: 0;
    max-width: 100%;
  }

  .warning {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .warning :global(.processed) {
    max-width: 100%;
    align-items: center;
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
