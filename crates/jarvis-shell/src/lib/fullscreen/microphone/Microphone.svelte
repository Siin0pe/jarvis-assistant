<script lang="ts">
  // The microphone on the main screen: its icon cuts it, name included,
  // and opens it again in the mode it had (`voice.mute`); beside it, a
  // permanent « Parler » button opens listening (and silences Jarvis when
  // he speaks) with `listen.wake`, disabled with its reason whenever nobody
  // would hear. In push to talk, the held button takes its place. The
  // buttons follow the core's state: a mute click changes nothing until the
  // core took it, and only then a short sound says which way it went.
  // The icons are the `mic` and `mic-off` paths of Feather Icons (MIT,
  // © Cole Bemis).
  import type { Send } from "../../bridge/send";
  import type { VoiceHealth } from "../../protocol/VoiceHealth";
  import type { VoiceMode } from "../../protocol/VoiceMode";
  import { coreTexts, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import type { CoreMode } from "../core/mode";
  import type { Hold } from "./hold";
  import HoldButton from "./HoldButton.svelte";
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

  const label = $derived(muted ? texts.microphone.open : texts.microphone.cut);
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
  <!-- A pointer leaves the focus where it was: Space goes on talking, and a
       text being typed keeps its field. -->
  <button
    type="button"
    class="toggle"
    class:muted
    aria-label={label}
    aria-disabled={sending ? true : undefined}
    aria-describedby={error !== null ? `${id}-error` : undefined}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => void toggle()}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
      {#if muted}
        <path d="M1 1l22 22"></path>
        <path d="M9 9v3a3 3 0 0 0 5.12 2.12M15 9.34V4a3 3 0 0 0-5.94-.6"></path>
        <path d="M17 16.95A7 7 0 0 1 5 12v-2m14 0v2a7 7 0 0 1-.11 1.23"></path>
      {:else}
        <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"></path>
        <path d="M19 10v2a7 7 0 0 1-14 0v-2"></path>
      {/if}
      <path d="M12 19v4M8 23h8"></path>
    </svg>
    <!-- The refusal takes its place. -->
    {#if error === null}
      <span class="tooltip" aria-hidden="true">{label}</span>
    {/if}
  </button>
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
  {#if error !== null}
    <p id="{id}-error" class="error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .microphone {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--space-4);
  }

  /* The corner actions' look (`CornerActions`): dimmed at rest, lit on hover
     or focus. */
  .toggle {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--target-min);
    height: var(--target-min);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--color-accent-rest);
    cursor: pointer;
    transition: color var(--duration-switch) var(--ease-fade);
  }

  .toggle:hover,
  .toggle:focus-visible {
    color: var(--color-accent);
  }

  /* Cut, it stays lit: Jarvis hears nothing until it is pressed. */
  .toggle.muted {
    color: var(--color-warning);
  }

  .toggle[aria-disabled="true"] {
    cursor: default;
  }

  .toggle:focus-visible {
    outline-offset: calc(-1 * var(--focus-offset));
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

  .tooltip {
    position: absolute;
    /* Against the button: the pointer can move onto it (WCAG 1.4.13). */
    bottom: 100%;
    left: 50%;
    z-index: var(--layer-raised);
    transform: translateX(-50%);
    padding: var(--space-4) var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    white-space: nowrap;
    opacity: 0;
    visibility: hidden;
    transition:
      opacity var(--duration-switch) var(--ease-fade),
      visibility var(--duration-switch);
  }

  .toggle:hover .tooltip,
  .toggle:focus-visible .tooltip {
    opacity: 1;
    visibility: visible;
  }

  .talk.listening :global(.button) {
    --button-edge: var(--color-accent);
  }

  .talk.listening :global(.button::before) {
    background: var(--color-accent-fill);
  }

  .error {
    position: absolute;
    bottom: 100%;
    left: 0;
    margin: 0 0 var(--space-4);
    white-space: nowrap;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
