<script lang="ts">
  // The microphone on the main screen: its icon cuts it, pressed while cut,
  // and opens it again in the mode it had (`voice.mute`). The button follows
  // the core's state: a click changes nothing until the core took it, and
  // only then a short sound says which way it went. With no microphone or a
  // failed voice it says so, and a press does nothing.
  import type { Send } from "../../bridge/send";
  import type { VoiceHealth } from "../../protocol/VoiceHealth";
  import type { VoiceMode } from "../../protocol/VoiceMode";
  import { texts } from "../../texts";
  import IconButton from "../../ui/IconButton.svelte";
  import Message from "../../ui/Message.svelte";
  import { playTone as playHudTone, type PlayTone } from "./tones";

  let {
    mode,
    voice,
    send,
    playTone = playHudTone,
  }: {
    /** The core's mode. */
    mode: VoiceMode;
    /** The voice chain's health; `null` until the core reported it. */
    voice: VoiceHealth | null;
    send: Send;
    playTone?: PlayTone;
  } = $props();

  // What the core accepted shows at once, so a second quick click asks for
  // the opposite even before `voice.mode` came. The mode the microphone
  // opens in is the core's to say.
  let muted = $derived(mode === "muted");
  let sending = $state(false);
  let error: string | null = $state(null);
  const id = $props.id();

  /** Why there is no microphone to cut. */
  const broken = $derived.by<string | null>(() => {
    if (voice?.state === "no_device") return texts.microphone.noDevice;
    if (voice?.state === "failed") return texts.microphone.unavailable;
    return null;
  });
  const off = $derived(muted || broken !== null);

  async function toggle(): Promise<void> {
    if (sending || broken !== null) return;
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
</script>

<div class="microphone">
  <!-- A pointer leaves the focus where it was: Space goes on talking, and a
       text being typed keeps its field. -->
  <!-- The refusal takes the tooltip's place. -->
  <IconButton
    class="toggle"
    label={broken ?? texts.microphone.cut}
    tipText={broken ?? (muted ? texts.microphone.open : texts.microphone.cut)}
    icon={off ? "micoff" : "mic"}
    tip={error === null ? "above" : undefined}
    pressed={muted}
    warning={off}
    aria-disabled={sending || broken !== null ? true : undefined}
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
  }

  :global(.microphone-error) {
    position: absolute;
    bottom: 100%;
    right: 0;
    margin: 0 0 var(--space-4);
    white-space: nowrap;
  }
</style>
