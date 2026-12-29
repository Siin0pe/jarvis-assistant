<script lang="ts">
  // One listening command (mockup `EcouteMemoire`): what saying it
  // does, its keys, and « Modifier », which records the next keys pressed.
  // The card holds no rule: it hands the keys to `onkeys` and shows what
  // the core answered.
  import { keyLabels } from "../keys";
  import { currentKeySystem } from "../platform";
  import type { ShortcutAction } from "../protocol/ShortcutAction";
  import type { ShortcutStatus } from "../protocol/ShortcutStatus";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Kbd from "../ui/Kbd.svelte";
  import { recorded, stateNote } from "./listening";

  interface Props {
    action: ShortcutAction;
    /** The shortcut as the core holds it; `null` while it is unknown. */
    shortcut: ShortcutStatus | null;
    /** Sends keys pressed; resolves with the refusal to show, `null` once accepted. */
    onkeys: (keys: string) => Promise<Sentence | null>;
  }

  let { action, shortcut, onkeys }: Props = $props();

  const system = currentKeySystem();
  const command = $derived(texts.listening.commands[action]);
  const labels = $derived(shortcut === null ? [] : keyLabels(shortcut.keys, system));
  const note = $derived(shortcut === null ? null : stateNote(shortcut.state));

  let recording = $state(false);
  let sending = $state(false);
  /** The modifiers held while recording. */
  let holding = $state("");
  let refusal: Sentence | null = $state(null);

  /**
   * Starts recording on `button`, focused here: the keys are read from its
   * presses, and WebKit (macOS) does not focus a button on a click.
   */
  function start(button: HTMLElement): void {
    button.focus();
    refusal = null;
    holding = "";
    recording = true;
  }

  function stop(): void {
    recording = false;
    holding = "";
  }

  /**
   * While recording, every press is the user's keys, never a command of
   * the page: Escape does not leave the settings, Space and Enter do not
   * press the button, even while keys are being sent or a key repeats. Tab
   * alone still moves the focus, which ends the recording.
   */
  async function onkeydown(event: KeyboardEvent): Promise<void> {
    if (!recording) return;
    if (event.key === "Tab" && !event.ctrlKey && !event.altKey && !event.metaKey) return;
    event.preventDefault();
    event.stopPropagation();
    if (sending || event.repeat) return;
    const read = recorded(event);
    if (read.kind === "cancel") return stop();
    if (read.kind === "holding") {
      holding = read.keys;
      return;
    }
    const target = event.currentTarget as HTMLElement;
    holding = read.keys;
    sending = true;
    try {
      refusal = await onkeys(read.keys);
    } finally {
      sending = false;
    }
    // Refused: the card keeps recording, for other keys at once, unless the
    // focus left it meanwhile.
    if (refusal === null || document.activeElement !== target) stop();
    else holding = "";
  }

  function onkeyup(event: KeyboardEvent): void {
    if (!recording || sending) return;
    const read = recorded(event);
    if (read.kind === "holding") holding = read.keys;
  }

  function onblur(): void {
    if (!sending) stop();
  }
</script>

<div class="command" class:recording>
  <div class="head">
    <span class="say">{command.say}</span>
    <span class="keys">
      {#if recording}
        <span class="waiting" aria-hidden="true">
          {#each keyLabels(holding, system) as key, i (i)}<Kbd>{key}</Kbd>{/each}
          <span class="dots">…</span>
        </span>
      {:else if labels.length > 0}
        <span class="visually-hidden">{texts.listening.keys(labels.join(" + "))}</span>
        <span class="kbds" aria-hidden="true">{#each labels as key, i (i)}<Kbd>{key}</Kbd>{/each}</span>
      {:else if shortcut !== null}
        <span class="none">{texts.listening.noKeys}</span>
      {/if}
      <Button
        size="compact"
        aria-label={recording ? texts.listening.cancel : texts.listening.editLabel(command.say)}
        aria-pressed={recording}
        data-recording-shortcut={recording ? "" : undefined}
        disabled={shortcut === null}
        onclick={(event) => (recording ? stop() : start(event.currentTarget))}
        onkeydown={(event) => void onkeydown(event)}
        {onkeyup}
        {onblur}
      >
        {recording ? texts.listening.cancel : texts.listening.edit}
      </Button>
    </span>
  </div>
  <span class="help">{command.help}</span>
  <div class="live" role="status">
    {#if recording}
      <p class="note">{sending ? texts.listening.sending : texts.listening.recording}</p>
    {/if}
    {#if refusal !== null}
      <p class="note problem">{refusal()}</p>
    {/if}
  </div>
  {#if note !== null}
    <p class="note problem">{note}</p>
  {/if}
</div>

<style>
  /* The mockup's `.cmd` card. */
  .command {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    padding: var(--space-16);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
  }

  .command.recording {
    border-color: var(--color-accent);
  }

  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-12);
  }

  .say {
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .keys,
  .kbds,
  .waiting {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  .keys {
    gap: var(--space-12);
  }

  .dots,
  .none {
    color: var(--color-text-muted);
    font-size: var(--text-small);
  }

  .help {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .live:not(:has(p)) {
    display: none;
  }

  .problem {
    color: var(--color-danger);
  }
</style>
