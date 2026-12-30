<script lang="ts">
  // Jarvis's voice, cut and restored in one click from the footer: the same
  // `voice.output` as the settings' « Réponses à voix haute » (EF-14). Cut,
  // Jarvis answers in writing, and an answer being read goes silent. The
  // button says what a click does, and changes only when the core's value
  // does, whoever changed it (here, the settings, the orb's menu or a voice
  // command).
  // The icons are the `volume-2` and `volume-x` paths of Feather Icons (MIT,
  // © Cole Bemis).
  import type { Send } from "../../bridge/send";
  import { texts } from "../../texts";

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
  <button
    type="button"
    class:cut={!on}
    aria-disabled={sending ? true : undefined}
    aria-describedby={error !== null ? `${id}-error` : undefined}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => void toggle()}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      <path d="M11 5L6 9H2v6h4l5 4V5z"></path>
      {#if on}
        <path d="M15.54 8.46a5 5 0 0 1 0 7.07M19.07 4.93a10 10 0 0 1 0 14.14"></path>
      {:else}
        <path d="M23 9l-6 6M17 9l6 6"></path>
      {/if}
    </svg>
    {on ? texts.voiceOutput.cut : texts.voiceOutput.restore}
  </button>
  {#if error !== null}
    <p id="{id}-error" class="error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .voice-output {
    position: relative;
    justify-self: start;
  }

  /* « Écrire »'s look (`Composer`): discreet, at 4.5:1 at rest too. */
  button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    min-height: var(--target-min);
    padding: 0 var(--space-12);
    border: 0;
    background: none;
    color: var(--color-text-muted);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-button);
    white-space: nowrap;
    cursor: pointer;
  }

  button:hover {
    color: var(--color-text);
  }

  /* Cut, it stays lit: Jarvis says nothing aloud until it is pressed. */
  button.cut {
    color: var(--color-warning);
  }

  button[aria-disabled="true"] {
    cursor: default;
  }

  button:focus-visible {
    outline: var(--focus-ring);
  }

  svg {
    width: var(--icon);
    height: var(--icon);
    fill: none;
    stroke: currentColor;
    stroke-width: var(--stroke-icon);
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .error {
    position: absolute;
    bottom: 100%;
    /* Wider than the button: it grows over the entry, never past the
       window's edge. */
    right: 0;
    margin: 0 0 var(--space-4);
    white-space: nowrap;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
