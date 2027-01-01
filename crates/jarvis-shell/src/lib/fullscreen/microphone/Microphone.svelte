<script lang="ts">
  // The microphone on the main screen: its icon cuts it, pressed while cut,
  // and opens it again in the mode it had (`voice.mute`); before it, a
  // permanent « Parler » button opens listening (and silences Jarvis when
  // he speaks) with `listen.wake`, disabled with its reason whenever nobody
  // would hear. In push to talk, the held button takes its place. The
  // buttons follow the core's state: a mute click changes nothing until the
  // core took it, and only then a short sound says which way it went.
  import type { Send } from "../../bridge/send";
  import type { VoiceHealth } from "../../protocol/VoiceHealth";
  import type { VoiceMode } from "../../protocol/VoiceMode";
  import { coreTexts, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import IconButton from "../../ui/IconButton.svelte";
  import type { CoreMode } from "../core/mode";
  import type { Hold } from "./hold";
  import HoldButton from "./HoldButton.svelte";
  import Message from "../../ui/Message.svelte";
  import { playTone as playHudTone, type PlayTone } from "./tones";

  let {
    mode,
    coreMode,
    voice,
    send,
    hold,
    playTone = playHudTone,
  }: {
    /** The core's mode. */
    mode: VoiceMode;
    /** The core's displayed state (`coreMode`). */
    coreMode: CoreMode;
    /** The voice chain's health; `null` until the core reported it. */
    voice: VoiceHealth | null;
    send: Send;
    /** Push to talk, shared with the window's Space. */
    hold: Hold;
    playTone?: PlayTone;
  } = $props();

  // What the core accepted shows at once, so a second quick click asks for
  // the opposite even before `voice.mode` came. The mode the microphone
  // opens in is the core's to say.
  let muted = $derived(mode === "muted");
  let sending = $state(false);
  let waking = $state(false);
  let error: string | null = $state(null);
  const id = $props.id();

  const nextPress = $derived(muted ? texts.microphone.open : texts.microphone.cut);
  const listening = $derived(coreMode === "listening");
  const unavailable = $derived.by<string | null>(() => {
    if (muted) return texts.microphone.muted;
    if (voice === null) return texts.microphone.starting;
    if (voice.state === "no_device") return texts.microphone.noDevice;
    if (voice.state === "failed") return texts.microphone.unavailable;
    return null;
  });
  const talkLabel = $derived(
    unavailable ?? (listening ? coreTexts.listening.title : texts.microphone.talk),
  );

  async function toggle(): Promise<void> {
    if (sending) return;
    const asked = !muted;
    sending = true;
    error = null;
    try {
      const outcome = await send({ type: "voice.mute", muted: asked });
      if (outcome.status === "rejected") {
        error = texts.microphone.refused;
        return;
      }
      muted = asked;
      playTone(asked ? "cut" : "open");
    } catch {
      error = texts.microphone.unreachable;
    } finally {
      sending = false;
    }
  }

  async function talk(): Promise<void> {
    if (unavailable !== null || waking) return;
    waking = true;
    error = null;
    try {
      const outcome = await send({ type: "listen.wake" });
      if (outcome.status === "rejected") {
        error = texts.microphone.wakeRefused;
      }
    } catch {
      error = texts.microphone.wakeUnreachable;
    } finally {
      waking = false;
    }
  }
</script>

<div class="microphone">
  {#if unavailable === null && mode === "ptt"}
    <HoldButton {hold} label={listening ? coreTexts.listening.title : texts.microphone.hold} />
  {:else}
    <span class="talk" class:listening={unavailable === null && listening}>
      <Button
        size="compact"
        aria-disabled={unavailable !== null || waking ? true : undefined}
        aria-describedby={error !== null ? `${id}-error` : undefined}
        onmousedown={(event) => event.preventDefault()}
        onclick={() => void talk()}
      >
        {talkLabel}
      </Button>
    </span>
  {/if}
  <!-- A pointer leaves the focus where it was: Space goes on talking, and a
       text being typed keeps its field. -->
  <!-- The refusal takes the tooltip's place. -->
  <IconButton
    class="toggle"
    label={texts.microphone.cut}
    tipText={nextPress}
    icon={muted ? "micoff" : "mic"}
    tip={error === null ? "above" : undefined}
    pressed={muted}
    warning={muted}
    aria-disabled={sending ? true : undefined}
    aria-describedby={error !== null ? `${id}-error` : undefined}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => void toggle()}
  />
  {#if error !== null}
    <Message id="{id}-error" tone="error" class="microphone-error" role="alert">{error}</Message>
  {/if}
</div>

<style>
  .microphone {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  .talk.listening :global(.button) {
    --button-edge: var(--color-accent);
  }

  .talk.listening :global(.button::before) {
    background: var(--color-accent-fill);
  }

  :global(.microphone-error) {
    position: absolute;
    bottom: 100%;
    right: 0;
    margin: 0 0 var(--space-4);
    white-space: nowrap;
  }
</style>
