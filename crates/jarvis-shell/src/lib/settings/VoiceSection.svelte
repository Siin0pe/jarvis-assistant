<script lang="ts">
  // The voice section (JAR-151, mockup `Reglages`, right column): waking on
  // the name and its sensitivity (`settings.update`), the voice on or off
  // (`voice.output`, EF-14), the microphone (`audio.devices`). The screen
  // follows the core: a change shows at once, then the next
  // `settings.changed` decides; a refusal puts back what the core holds.
  // The voices and their test wait for the core (JAR-171): shown disabled.
  import type { Send } from "../bridge/send";
  import type { AudioDevice } from "../protocol/AudioDevice";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import Select from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Slider from "../ui/Slider.svelte";
  import { inputDevice, microphoneOptions, newest, refusalText, SYSTEM_MICROPHONE, type VoiceChange } from "./voice";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: CoreSettings };

  let loaded = $state<Loaded>({ kind: "loading" });
  let devices = $state<AudioDevice[]>([]);
  /** A change sent and accepted, shown until the core reports a newer revision. */
  let asked = $state<{ change: VoiceChange; revision: number } | null>(null);
  /** `voice.output` sent, shown until the core reports it. */
  let askedOutput = $state<boolean | null>(null);
  let refusal: string | null = $state(null);
  /** Bumped to draw the controls again from the core's values after a refusal. */
  let resets = $state(0);

  const core = $derived(newest(loaded.kind === "ready" ? loaded.settings : null, hud.settings));
  const shown = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? { ...core, ...asked.change } : core;
  });
  const voiceOutput = $derived(askedOutput ?? hud.voiceOutput ?? shown?.voiceOutput ?? true);
  const microphones = $derived(microphoneOptions(devices, shown?.inputDevice ?? null));

  $effect(() => {
    if (askedOutput !== null && hud.voiceOutput === askedOutput) askedOutput = null;
  });

  async function load(): Promise<void> {
    loaded = { kind: "loading" };
    try {
      const [read, listed] = await Promise.all([send({ type: "settings.get" }), send({ type: "audio.devices" })]);
      if (read.status !== "settings") {
        loaded = { kind: "failed" };
        return;
      }
      loaded = { kind: "ready", settings: read.settings };
      // No microphone listed: the voice has not started, or cannot list them.
      devices = listed.status === "audio_devices" ? listed.devices : [];
    } catch {
      loaded = { kind: "failed" };
    }
  }

  async function change(change: VoiceChange): Promise<void> {
    const base = shown;
    if (base === null) return;
    refusal = null;
    let text: string | null;
    try {
      const outcome = await send({ type: "settings.update", settings: { ...base, ...change } });
      text = outcome.status === "rejected" ? refusalText(outcome.error) : null;
      if (outcome.status === "rejected" && outcome.error.code === "conflict") void load();
    } catch {
      text = texts.voice.refused.unreachable;
    }
    if (text === null) {
      asked = { change: { ...asked?.change, ...change }, revision: base.revision };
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
      if (outcome.status === "rejected") {
        refusal = refusalText(outcome.error);
        resets += 1;
        return;
      }
      askedOutput = enabled;
    } catch {
      refusal = texts.voice.refused.unreachable;
      resets += 1;
    }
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
        <SettingRow label={texts.voice.wakeWord}>
          {#snippet control(id)}
            <Checkbox {id} checked={shown.wakeWord} onchange={(event) => void change({ wakeWord: checked(event) })} />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.voiceOutput}>
          {#snippet control(id)}
            <Checkbox {id} checked={voiceOutput} onchange={(event) => void setVoiceOutput(checked(event))} />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.sensitivity} help={shown.wakeWord ? undefined : texts.voice.sensitivityOff}>
          {#snippet control(id, helpId)}
            <Slider
              {id}
              value={shown.wakeThreshold}
              valueText={texts.voice.sensitivityValue(shown.wakeThreshold)}
              disabled={!shown.wakeWord}
              aria-describedby={helpId}
              onchange={(event) => void change({ wakeThreshold: Number(valueOf(event)) })}
            />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.voice}>
          {#snippet control(id)}
            <Select {id} options={[{ value: "", label: texts.voice.voiceInUse }]} value="" disabled aria-describedby="voice-missing" />
          {/snippet}
        </SettingRow>
        <SettingRow label={texts.voice.microphone} help={devices.length === 0 ? texts.voice.noMicrophone : undefined}>
          {#snippet control(id, helpId)}
            <Select
              {id}
              options={microphones}
              value={shown.inputDevice ?? SYSTEM_MICROPHONE}
              aria-describedby={helpId}
              onchange={(event) => void change({ inputDevice: inputDevice(valueOf(event)) })}
            />
          {/snippet}
        </SettingRow>
      </div>
    {/key}
    <div class="test">
      <Button disabled aria-describedby="voice-missing">{texts.voice.test}</Button>
      <p id="voice-missing" class="note">{texts.voice.voiceMissing}</p>
    </div>
  {/if}

  <div class="live" role="status">
    {#if refusal !== null}
      <p class="note problem">{refusal}</p>
    {/if}
  </div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-24);
  }

  .test {
    margin-top: var(--space-20);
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
