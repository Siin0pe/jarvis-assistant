<script lang="ts">
  // Jarvis's voice, cut and restored in one click from the footer: the same
  // `voice.output` as the settings' « Réponses à voix haute » (EF-14). Cut,
  // Jarvis answers in writing, and an answer being read goes silent. The
  // button's tooltip says what a click does, its name stays and it is
  // pressed while cut; it changes only when the core's value
  // does, whoever changed it (here, the settings, the orb's menu or a voice
  // command).
  import type { Send } from "../../bridge/send";
  import { texts } from "../../texts";
  import IconButton from "../../ui/IconButton.svelte";
  import Message from "../../ui/Message.svelte";

  let {
    on,
    send,
  }: {
    /** Whether Jarvis answers aloud, as the core says. */
    on: boolean;
    send: Send;
  } = $props();

  let sending = $state(false);
  let error: string | null = $state(null);
  const id = $props.id();

  async function toggle(): Promise<void> {
    if (sending) return;
    sending = true;
    error = null;
    try {
      const outcome = await send({ type: "voice.output", enabled: !on });
      if (outcome.status === "rejected") error = texts.voiceOutput.refused;
    } catch {
      error = texts.voiceOutput.unreachable;
    } finally {
      sending = false;
    }
  }
</script>

<div class="voice-output">
  <!-- A pointer leaves the focus where it was: Space goes on talking, and a
       text being typed keeps its field. -->
  <IconButton
    label={texts.voiceOutput.cut}
    tipText={on ? texts.voiceOutput.cut : texts.voiceOutput.restore}
    icon={on ? "sound" : "soundoff"}
    tip={error === null ? "above-end" : undefined}
    pressed={!on}
    warning={!on}
    aria-disabled={sending ? true : undefined}
    aria-describedby={error !== null ? `${id}-error` : undefined}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => void toggle()}
  />
  {#if error !== null}
    <Message id="{id}-error" tone="error" class="voice-output-error" role="alert">{error}</Message>
  {/if}
</div>

<style>
  .voice-output {
    position: relative;
    justify-self: start;
  }

  :global(.voice-output-error) {
    position: absolute;
    bottom: 100%;
    /* Wider than the button: it grows over the entry, never past the
       window's edge. */
    right: 0;
    margin: 0 0 var(--space-4);
    white-space: nowrap;
  }
</style>
