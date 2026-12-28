<script lang="ts">
  // Typing to Jarvis (EF-02). The mockup shows no field, so it
  // stays out of the composition until wanted: a small « Écrire » button,
  // or any character typed in the window, opens it with that character.
  // Enter sends `turn.submit`; Escape closes it (and does not reduce the
  // window). « Arrêter » silences the answer, then pauses listening and
  // keeps the conversation: « Jarvis » resumes it (ADR-0127); with no answer
  // to cut, the same button is named for the pause. While
  // the model cannot answer, the field and its buttons are disabled: the
  // core would refuse the request. The minimal view has no « Écrire » nor
  // « Pause »: typing still opens the field, and « Arrêter » shows while there
  // is an answer to cut.
  import { tick, untrack } from "svelte";
  import type { Send } from "../../bridge/send";
  import type { CommandOutcome } from "../../protocol/CommandOutcome";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import { isTyping, refusal } from "./entry";

  let {
    turn,
    speaking,
    listening,
    send,
    ready,
    draft: initialDraft,
    minimal = false,
    onfocuslost,
  }: {
    turn: TurnView | null;
    /** Whether Jarvis's voice sounds, which can outlast the turn. */
    speaking: boolean;
    /** Whether Jarvis listens (`listen.state` is `active`). */
    listening: boolean;
    send: Send;
    /** Whether the model can answer a request (`canAnswer`). */
    ready: boolean;
    /** Opens the field with this text (the demo's typing). */
    draft?: string;
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** Takes the focus when none of the entry's controls is left to hold it. */
    onfocuslost?: () => void;
  } = $props();

  let open = $state(untrack(() => initialDraft !== undefined));
  let draft = $state(untrack(() => initialDraft ?? ""));
  let error: string | null = $state(null);
  let sending = $state(false);
  let field: HTMLInputElement | undefined = $state();
  let opener: HTMLButtonElement | undefined = $state();
  let suspender: HTMLButtonElement | undefined = $state();

  /** Whether there is an answer to cut; else the button only pauses listening. */
  const answering = $derived(isRunning(turn) || speaking);
  /** Whether that button shows. */
  const stoppable = $derived(answering || (listening && !minimal));
  const id = $props.id();

  $effect(() => {
    if (open) field?.focus();
  });

  async function openWith(text: string): Promise<void> {
    draft = text;
    error = null;
    open = true;
    await tick();
    field?.setSelectionRange(draft.length, draft.length);
  }

  async function close(): Promise<void> {
    open = false;
    draft = "";
    error = null;
    await tick();
    keepFocus(opener);
  }

  function keepFocus(control: HTMLElement | null | undefined): void {
    if (control) control.focus();
    else onfocuslost?.();
  }

  function onwindowkey(event: KeyboardEvent): void {
    if (open || !ready || event.defaultPrevented || !isTyping(event)) return;
    event.preventDefault();
    void openWith(event.key);
  }

  function onfieldkey(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    // Closes the field only: the window's Escape would reduce it.
    event.preventDefault();
    void close();
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const text = draft.trim();
    if (text === "" || sending || !ready) return;
    const outcome = await run({ type: "turn.submit", text });
    if (outcome !== null) await close();
  }

  async function suspend(): Promise<void> {
    if (sending) return;
    await run({ type: "conversation.suspend" });
  }

  // The button goes once Jarvis is silent and paused, or in the minimal view
  // once silent: the focus it held goes to the entry, not to `<body>`.
  $effect.pre(() => {
    if (stoppable || suspender === undefined) return;
    if (document.activeElement !== suspender) return;
    void tick().then(() => keepFocus(field ?? opener));
  });

  /** Sends `command`; the outcome when the core took it, else `null` with the reason shown. */
  async function run(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    sending = true;
    error = null;
    try {
      const outcome = await send(command);
      error = refusal(outcome);
      return error === null ? outcome : null;
    } catch {
      error = texts.entry.unreachable;
      return null;
    } finally {
      sending = false;
    }
  }
</script>

<svelte:window onkeydown={onwindowkey} />

<div class="composer">
  {#if open}
    <form onsubmit={submit}>
      <label class="visually-hidden" for={id}>{texts.entry.label}</label>
      <input
        {id}
        bind:this={field}
        bind:value={draft}
        onkeydown={onfieldkey}
        placeholder={texts.entry.placeholder}
        disabled={!ready}
        autocomplete="off"
        spellcheck="true"
        aria-invalid={error !== null ? true : undefined}
        aria-describedby={error !== null ? `${id}-error` : undefined}
      />
      <Button
        type="submit"
        size="compact"
        variant="primary"
        disabled={!ready || draft.trim() === ""}
        aria-disabled={sending || undefined}
      >
        {texts.entry.send}
      </Button>
    </form>
  {:else if !minimal}
    <button type="button" class="open" bind:this={opener} disabled={!ready} onclick={() => void openWith("")}>
      {texts.entry.open}
    </button>
  {/if}
  {#if stoppable}
    <Button
      size="compact"
      variant={answering ? "danger" : "secondary"}
      bind:ref={suspender}
      onclick={() => void suspend()}
      aria-disabled={sending}
    >
      {answering ? texts.entry.stop : texts.entry.pause}
    </Button>
  {/if}
  {#if error !== null}
    <p id="{id}-error" class="error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .composer {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
  }

  form {
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }

  /* Discreet: a line under the text, as the mockup's hairlines. Its width
     leaves the telemetry on two lines at 1280 px beside the longest button. */
  input {
    box-sizing: border-box;
    width: clamp(220px, 24vw, 420px);
    min-height: var(--target-compact);
    padding: 0 var(--space-4);
    border: 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-strong);
    background: transparent;
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) var(--font-sans);
  }

  input::placeholder {
    color: var(--color-text-muted);
    opacity: 1;
  }

  input:focus-visible {
    outline: none;
    border-bottom-color: var(--color-accent);
  }

  input[aria-invalid="true"] {
    border-bottom-color: var(--color-danger);
  }

  .open {
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    border: 0;
    background: none;
    color: var(--color-text-muted);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-button);
    cursor: pointer;
  }

  .open:disabled {
    cursor: default;
    opacity: var(--opacity-disabled);
  }

  input:disabled {
    opacity: var(--opacity-disabled);
  }

  .open:hover:enabled {
    color: var(--color-text);
  }

  .open:focus-visible {
    outline: var(--focus-ring);
  }

  .error {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    margin: 0 0 var(--space-4);
    white-space: nowrap;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
